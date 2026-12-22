//! The macros of the `rsattle` crate. Use them through that crate.
//!
//! Every macro here only wraps what it is given in the prover's own macro, behind
//! `cfg(verus_only)`. The prover sets that flag; an ordinary build never does. So the output is
//! the same in both builds, and the compiler's own `cfg` handling decides whether the contracts are
//! there. That is why the code that is proven is the code that ships.

use proc_macro::{Delimiter, Group, Ident, Punct, Spacing, Span, TokenStream, TokenTree};

/// States what a function, a loop or a type promises.
///
/// - On a function: `#[contract(r => ensures ..)]`, where `r` is the result. Without arguments, it
///   promises that the function never panics, overflows or goes out of bounds.
/// - On a loop: `#[contract(it => invariant ..)]` for `for`, where `it` is the iterator, and
///   `#[contract(invariant .., decreases ..)]` for `while`.
/// - On a constant, a type, a trait or an `impl` block: `#[contract]`, so that contracts can use it.
///   A method needs it on its `impl` block too.
///
/// Inside a contract, `x@` is a list as a mathematical sequence, `old(x)` and `final(x)` are a
/// `&mut` argument before and after the call, and integers never overflow.
#[proc_macro_attribute]
pub fn contract(args: TokenStream, item: TokenStream) -> TokenStream {
    let engine = if is_type_or_impl(&item) {
        "verus_verify"
    } else {
        "verus_spec"
    };
    let mut out = engine_attribute(engine, args, Span::call_site());
    out.extend(attach_loop_contracts(item));
    out
}

/// Defines the words that contracts use, as `pub open spec fn`. `CONTRACTS.md` shows them to the owner.
///
/// Ordinary builds leave them out.
#[proc_macro]
pub fn spec(items: TokenStream) -> TokenStream {
    engine_macro("verus", items)
}

/// Holds facts that a proof needs along the way, as `proof fn`. Nobody has to review them, because
/// the prover checks them.
///
/// Ordinary builds leave them out.
#[proc_macro]
pub fn lemmas(items: TokenStream) -> TokenStream {
    engine_macro("verus", items)
}

/// Helps the prover inside a function: `proof! { assert(..); some_lemma(..); }`.
///
/// Ordinary builds leave it out.
#[proc_macro]
pub fn proof(steps: TokenStream) -> TokenStream {
    engine_macro("proof", steps)
}

/// `#[contract]` goes on functions, constants and loops with one prover attribute, and on types,
/// traits and `impl` blocks with another.
fn is_type_or_impl(item: &TokenStream) -> bool {
    item.clone().into_iter().find_map(|token| match token {
        TokenTree::Ident(word) => match word.to_string().as_str() {
            "struct" | "enum" | "union" | "trait" | "impl" | "type" => Some(true),
            "fn" | "const" | "static" => Some(false),
            _ => None,
        },
        _ => None,
    }) == Some(true)
}

/// Rewrites `#[contract(..)]` on the loops inside a function. Stable Rust has no attribute macros
/// on loops, but it does accept `cfg_attr` there.
fn attach_loop_contracts(tokens: TokenStream) -> TokenStream {
    let mut out = TokenStream::new();
    let mut tokens = tokens.into_iter().peekable();
    while let Some(token) = tokens.next() {
        let next_is_contract = match (&token, tokens.peek()) {
            (TokenTree::Punct(hash), Some(TokenTree::Group(brackets))) if hash.as_char() == '#' => {
                loop_contract(brackets)
            }
            _ => None,
        };
        if let Some(args) = next_is_contract {
            out.extend(engine_attribute("verus_spec", args, token.span()));
            tokens.next();
            continue;
        }
        out.extend([match token {
            TokenTree::Group(group) => {
                let mut inner =
                    Group::new(group.delimiter(), attach_loop_contracts(group.stream()));
                inner.set_span(group.span());
                TokenTree::Group(inner)
            }
            other => other,
        }]);
    }
    out
}

/// The arguments, if `brackets` is `[contract]` or `[contract(..)]`.
fn loop_contract(brackets: &Group) -> Option<TokenStream> {
    if brackets.delimiter() != Delimiter::Bracket {
        return None;
    }
    let mut inner = brackets.stream().into_iter();
    match inner.next() {
        Some(TokenTree::Ident(name)) if name.to_string() == "contract" => {}
        _ => return None,
    }
    match inner.next() {
        None => Some(TokenStream::new()),
        Some(TokenTree::Group(args)) if args.delimiter() == Delimiter::Parenthesis => {
            Some(args.stream())
        }
        Some(_) => None,
    }
}

/// `#[cfg_attr(verus_only, ::vstd::prelude::NAME(ARGS))]`
fn engine_attribute(name: &str, args: TokenStream, span: Span) -> TokenStream {
    let mut inner = path(name, span);
    if !args.is_empty() {
        inner.extend([group(Delimiter::Parenthesis, args, span)]);
    }
    let mut condition: TokenStream = [ident("verus_only", span), punct(',', Spacing::Alone, span)]
        .into_iter()
        .collect();
    condition.extend(inner);
    attribute("cfg_attr", condition, span)
}

/// `#[cfg(verus_only)] ::vstd::prelude::NAME! { BODY }`
fn engine_macro(name: &str, body: TokenStream) -> TokenStream {
    let span = Span::call_site();
    let mut out = attribute("cfg", ident("verus_only", span).into(), span);
    out.extend(path(name, span));
    out.extend([
        punct('!', Spacing::Alone, span),
        group(Delimiter::Brace, body, span),
    ]);
    out
}

fn attribute(name: &str, args: TokenStream, span: Span) -> TokenStream {
    let inner = [ident(name, span), group(Delimiter::Parenthesis, args, span)]
        .into_iter()
        .collect();
    [
        punct('#', Spacing::Alone, span),
        group(Delimiter::Bracket, inner, span),
    ]
    .into_iter()
    .collect()
}

/// `::vstd::prelude::NAME`
fn path(name: &str, span: Span) -> TokenStream {
    ["vstd", "prelude", name]
        .into_iter()
        .flat_map(|part| {
            [
                punct(':', Spacing::Joint, span),
                punct(':', Spacing::Alone, span),
                ident(part, span),
            ]
        })
        .collect()
}

fn ident(name: &str, span: Span) -> TokenTree {
    Ident::new(name, span).into()
}

fn punct(symbol: char, spacing: Spacing, span: Span) -> TokenTree {
    let mut punct = Punct::new(symbol, spacing);
    punct.set_span(span);
    punct.into()
}

fn group(delimiter: Delimiter, stream: TokenStream, span: Span) -> TokenTree {
    let mut group = Group::new(delimiter, stream);
    group.set_span(span);
    group.into()
}
