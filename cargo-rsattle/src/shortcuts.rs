//! Finds shortcuts: ways to get a "proven" that means less than the owner's page says.

use proc_macro2::{Delimiter, Ident, TokenStream, TokenTree};
use syn::spanned::Spanned;

/// Prover settings that only steer the search for a proof. Others can switch checks off.
const SEARCH_SETTINGS: [&str; 16] = [
    "accept_recursive_types",
    "allow_complex_invariants",
    "auto_ext_equal",
    "bit_vector",
    "ext_equal",
    "inline",
    "integer_ring",
    "loop_isolation",
    "memoize",
    "nonlinear",
    "opaque",
    "reject_recursive_types",
    "rlimit",
    "spinoff_prover",
    "truncate",
    "type_invariant",
];

pub enum Shortcut {
    /// It makes a proof meaningless.
    Refused(String),
    /// It leaves something unproven, which the owner has to know.
    Gap(String),
}

/// What is wrong with using `word` before the tokens in `next`, if anything.
pub fn check(word: &Ident, next: &[TokenTree], in_attribute: bool) -> Option<Shortcut> {
    let name = word.to_string();
    let refused = |reason: String| Some(Shortcut::Refused(reason));
    match name.as_str() {
        "verus_only" | "verus_keep_ghost" | "verus_keep_ghost_body" | "rsattle_run" => {
            refused(format!("`{name}` can make the proven code differ from the code that ships"))
        }
        "verus_spec" | "verus_verify" => {
            refused(format!("use `#[contract]` instead of `{name}`, so that the owner's page shows it"))
        }
        "verus" if macro_input(next).is_some() => {
            refused("use `spec!`, `lemmas!` and `#[contract]` instead of `verus!`, so that the owner's page shows it".to_owned())
        }
        "include" if macro_input(next).is_some() => refused("`rsattle` cannot see into `include!`".to_owned()),
        "global" if matches!(next.first(), Some(TokenTree::Ident(kind)) if kind == "layout" || kind == "size_of") => {
            refused("nothing checks a `global` size when your own build compiles the code".to_owned())
        }
        "verus" | "verifier" if in_attribute => match path_after(next) {
            Some(setting) if SEARCH_SETTINGS.contains(&setting.as_str()) => None,
            setting => refused(format!(
                "`rsattle` only allows prover settings that steer the search for a proof, and `{name}::{}` is not one",
                setting.unwrap_or_else(|| "..".to_owned())
            )),
        },
        "cfg" | "cfg_attr" | "cfg_select" => configuration(&name, next),
        _ => None,
    }
}

/// Only the build that the prover makes is proven, so code for other builds is a gap.
fn configuration(name: &str, next: &[TokenTree]) -> Option<Shortcut> {
    let condition = match next.first() {
        Some(TokenTree::Group(condition)) => condition.stream(),
        _ => macro_input(next)?,
    };
    let source = condition.span().source_text().unwrap_or_default();
    let source = source.split_whitespace().collect::<Vec<_>>().join(" ");
    if source.contains("\"prove\"") {
        return Some(Shortcut::Refused(
            "the feature `prove` can make the proven code differ from the code that ships. Imports for proofs can go in `lemmas!`".to_owned(),
        ));
    }
    let is_test = source == "test" || condition.is_empty();
    (!is_test).then(|| {
        Shortcut::Gap(format!(
            "other builds of the code that depends on `{name}({source})`"
        ))
    })
}

/// The input of a macro call, if `next` starts with `!( .. )`, `![ .. ]` or `!{ .. }`.
fn macro_input(next: &[TokenTree]) -> Option<TokenStream> {
    match next {
        [TokenTree::Punct(bang), TokenTree::Group(input), ..]
            if bang.as_char() == '!' && input.delimiter() != Delimiter::None =>
        {
            Some(input.stream())
        }
        _ => None,
    }
}

/// The name in `::name`, if `next` starts with it.
fn path_after(next: &[TokenTree]) -> Option<String> {
    match next {
        [
            TokenTree::Punct(a),
            TokenTree::Punct(b),
            TokenTree::Ident(name),
            ..,
        ] if a.as_char() == ':' && b.as_char() == ':' => Some(name.to_string()),
        _ => None,
    }
}

/// Calls `visit` with every word in `tokens`, the tokens after it, and whether an attribute holds it.
pub fn for_each_word(
    tokens: TokenStream,
    in_attribute: bool,
    visit: &mut impl FnMut(&Ident, &[TokenTree], bool),
) {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    for (i, token) in tokens.iter().enumerate() {
        match token {
            TokenTree::Group(group) => {
                let is_attribute = group.delimiter() == Delimiter::Bracket
                    && tokens[..i]
                        .iter()
                        .rev()
                        .find(|t| !is_punct(t, '!'))
                        .is_some_and(|t| is_punct(t, '#'));
                for_each_word(group.stream(), in_attribute || is_attribute, visit);
            }
            TokenTree::Ident(word) => visit(word, &tokens[i + 1..], in_attribute),
            _ => {}
        }
    }
}

fn is_punct(token: &TokenTree, wanted: char) -> bool {
    matches!(token, TokenTree::Punct(p) if p.as_char() == wanted)
}
