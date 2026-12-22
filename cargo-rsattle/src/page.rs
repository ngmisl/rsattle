//! Reads a crate's source and writes its contracts page: the one thing an owner has to review.
//!
//! Whatever makes a proof meaningless is refused. Whatever only limits what is proven goes on the
//! page, so that nobody mistakes "passes" for "covers everything".

use crate::{
    Result,
    shortcuts::{self, Shortcut, for_each_word},
};
use proc_macro2::{Delimiter, Span, TokenStream, TokenTree};
use std::{
    fmt::Write as _,
    fs,
    ops::Range,
    path::{Path, PathBuf},
};
use syn::{
    AttrStyle, Attribute, Ident, ImplItem, Item, ItemImpl, ItemMacro, ItemMod, Safety, Signature,
    TraitItem, Type, Visibility, spanned::Spanned,
};

const INTRO: &str = "\
This page is the review: everything the crate promises, without the code or the proofs. \
`cargo rsattle` passes only if every contract here is proven and this page matches the code. \
Comments are not checked; contracts and definitions are.

How to read a contract: `ensures` is what the function promises, and the name before `=>` is its result. \
`x@` is a list as a mathematical sequence. `old(x)` and `final(x)` are before and after the call. \
`P ==> Q` means \"if P, then Q\", and `&&&` is an `&&` that starts a line. `int` and `nat` never overflow. \
`type_invariant` marks a rule that every value of the type keeps.
";

/// What a crate promises, and what stands in the way of trusting it.
#[derive(Default)]
pub struct Page {
    /// Definitions, contracts and signatures, by module and in source order.
    modules: Vec<(String, String)>,
    /// Definitions that the page only shows if it mentions them.
    private: Vec<Private>,
    /// The functions whose contracts are on the page.
    pub functions: Vec<Function>,
    /// What the crate offers without a proof.
    gaps: Vec<String>,
    /// How many of the gaps are public functions.
    unproven_functions: usize,
    /// Shortcuts that would make a proof meaningless.
    pub refused: Vec<String>,
}

/// A function with a contract.
pub struct Function {
    pub module: String,
    /// The type that it is a method of.
    pub owner: Option<String>,
    pub name: String,
}

struct Private {
    module: String,
    name: String,
    place: String,
    /// Nothing for a definition in `lemmas!`, which has to move before the page can show it.
    code: Option<String>,
}

/// One source file, or an inline module in it.
struct Module<'a> {
    name: String,
    path: &'a Path,
    source: &'a str,
    /// Where the files of its child modules are.
    folder: PathBuf,
}

impl<'a> Module<'a> {
    /// The source in `range`, with the spaces before it if nothing else is before it on its line.
    fn text(&self, range: Range<usize>) -> &'a str {
        let line = self.source[..range.start]
            .rfind('\n')
            .map_or(0, |newline| newline + 1);
        let is_indented = self.source[line..range.start].trim().is_empty();
        &self.source[if is_indented { line } else { range.start }..range.end]
    }

    fn place(&self, at: Span) -> String {
        format!("{}:{}", self.path.display(), at.start().line)
    }
}

impl Page {
    /// Reads the library whose root file is `root`.
    pub fn read(root: &Path, crate_name: &str) -> Result<Self> {
        let mut page = Self::default();
        page.file(
            root,
            root.parent().unwrap_or(root).to_owned(),
            crate_name.to_owned(),
        )?;
        page.show_private_definitions();
        Ok(page)
    }

    /// The page as Markdown.
    pub fn markdown(&self, crate_name: &str) -> String {
        let proven = self.functions.len();
        let total = proven + self.unproven_functions;
        let mut out = format!(
            "# Contracts of `{crate_name}`\n\n{INTRO}\n{proven} of {total} public functions have a contract.\n"
        );
        for (module, code) in &self.modules {
            if self.modules.len() > 1 {
                let _ = write!(out, "\n## `{module}`\n");
            }
            let _ = write!(out, "\n```rust\n{code}\n```\n");
        }
        if !self.gaps.is_empty() {
            let _ = write!(out, "\n## Not proven\n\n{}\n", self.gaps.join("\n"));
        }
        out
    }

    fn file(&mut self, path: &Path, folder: PathBuf, name: String) -> Result<()> {
        let source =
            fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let module = Module {
            name,
            path,
            source: &source,
            folder,
        };
        let syntax_error = |e: syn::Error| format!("{}: {e}", module.place(e.span()));
        let file = syn::parse_file(&source).map_err(syntax_error)?;
        let tokens = source
            .parse::<TokenStream>()
            .map_err(|e| format!("{}: {e}", module.place(e.span())))?;
        let mut tests = Vec::new();
        self.items(&file.items, &module, &mut tests)?;
        for_each_word(tokens, false, &mut |word, next, in_attribute| {
            if tests
                .iter()
                .any(|test| test.contains(&word.span().byte_range().start))
            {
                return;
            }
            match shortcuts::check(word, next, in_attribute) {
                Some(Shortcut::Refused(reason)) => self.refuse(&module, word.span(), &reason),
                Some(Shortcut::Gap(what)) => self.gap(&module, &what),
                None => {}
            }
        });
        Ok(())
    }

    fn items(
        &mut self,
        items: &[Item],
        module: &Module,
        tests: &mut Vec<Range<usize>>,
    ) -> Result<()> {
        let mut code = String::new();
        let mut children = Vec::new();
        for item in items {
            let (attrs, vis, name) = parts(item);
            if is_test(attrs) {
                tests.push(item.span().byte_range());
                continue;
            }
            match item {
                Item::Mod(child) => children.push(child),
                Item::Fn(f) if is_public(vis) => add(
                    &mut code,
                    &self.function(
                        module,
                        attrs,
                        item.span(),
                        &f.sig,
                        None,
                        has_contract(attrs),
                    ),
                ),
                Item::Fn(_) => {}
                Item::Impl(block) => add(&mut code, &self.impl_block(module, block)),
                Item::Macro(call) => add(&mut code, &self.macro_call(module, call)),
                Item::Use(_) if is_public(vis) => {
                    add(&mut code, module.text(item.span().byte_range()))
                }
                Item::ForeignMod(_) => self.gap(module, "foreign functions in an `extern` block"),
                Item::Verbatim(_) => self.gap(module, "code that `rsattle` cannot read"),
                Item::Trait(t)
                    if t.items
                        .iter()
                        .any(|i| matches!(i, TraitItem::Fn(f) if f.default.is_some()))
                        && !has_contract(attrs) =>
                {
                    self.gap(
                        module,
                        &format!("the default methods of `trait {}`", t.ident),
                    );
                }
                _ if has_contract(attrs) => {
                    let definition = self.definition(module, attrs, item);
                    if is_public(vis) {
                        add(&mut code, &definition);
                    } else if let Some(name) = name {
                        self.private.push(Private {
                            module: module.name.clone(),
                            name: name.to_string(),
                            place: module.place(name.span()),
                            code: Some(definition),
                        });
                    }
                }
                _ => {}
            }
        }
        if !code.is_empty() {
            self.modules.push((module.name.clone(), code));
        }
        children
            .into_iter()
            .try_for_each(|child| self.child(child, module, tests))
    }

    fn child(
        &mut self,
        child: &ItemMod,
        parent: &Module,
        tests: &mut Vec<Range<usize>>,
    ) -> Result<()> {
        let name = format!("{}::{}", parent.name, child.ident);
        let own_name = child.ident.to_string();
        let folder = parent.folder.join(&own_name);
        if let Some((_, items)) = &child.content {
            return self.items(
                items,
                &Module {
                    name,
                    path: parent.path,
                    source: parent.source,
                    folder,
                },
                tests,
            );
        }
        let place = parent.place(child.ident.span());
        if child.attrs.iter().any(|a| a.path().is_ident("path")) {
            return Err(format!(
                "{place}: `rsattle` does not follow `#[path]`; use the usual file name"
            ));
        }
        let candidates = [parent.folder.join(own_name + ".rs"), folder.join("mod.rs")];
        match candidates.iter().find(|file| file.exists()) {
            Some(file) => self.file(file, folder, name),
            None => Err(format!("{place}: no file for this module")),
        }
    }

    /// The docs, contract and signature of a function that code outside the crate can call.
    fn function(
        &mut self,
        module: &Module,
        attrs: &[Attribute],
        item: Span,
        sig: &Signature,
        owner: Option<&ItemImpl>,
        is_proven: bool,
    ) -> String {
        let signature =
            module.text(start_without(attrs, item, module.source)..sig.span().byte_range().end);
        if !is_proven {
            self.unproven_functions += 1;
            self.gap(module, &format!("`{}`", one_line(signature)));
            return String::new();
        }
        self.refuse_precondition(module, attrs, sig);
        self.functions.push(Function {
            module: module.name.clone(),
            owner: owner.map(|block| type_name(&block.self_ty)),
            name: sig.ident.to_string(),
        });
        let mut out = kept_attributes(module, attrs);
        if !has_clause(attrs, &["ensures", "returns"]) {
            let indent = &signature[..signature.len() - signature.trim_start().len()];
            let promise = match owner {
                Some(block) if block.trait_.is_some() => {
                    "Keeps the contract that the trait gives it."
                }
                _ => "Promises only that it cannot panic, overflow or go out of bounds.",
            };
            let _ = writeln!(out, "{indent}// {promise}");
        }
        out + signature + ";"
    }

    /// Ordinary Rust can call a public function with anything, and nothing would check the
    /// condition. An `unsafe` function already tells its callers that they have to.
    fn refuse_precondition(&mut self, module: &Module, attrs: &[Attribute], sig: &Signature) {
        if has_clause(attrs, &["requires"]) && !matches!(sig.safety, Safety::Unsafe(_)) {
            let reason = format!(
                "`{}` is public and has a `requires`, which nothing checks when ordinary Rust calls it. \
                 Return an `Option` or `Result`, write `ensures condition ==> ..`, or do not make it public",
                sig.ident
            );
            self.refuse(module, sig.ident.span(), &reason);
        }
    }

    fn impl_block(&mut self, module: &Module, block: &ItemImpl) -> String {
        let header = module.text(
            block.impl_token.span().byte_range().start
                ..block.brace_token.span.open().byte_range().start,
        );
        let indent = &header[..header.len() - header.trim_start().len()];
        let header = format!("{indent}{}", one_line(header));
        let is_trait = block.trait_.is_some();
        let is_proven = has_contract(&block.attrs);
        if is_trait && !is_proven {
            self.gap(module, &format!("`{}`", header.trim()));
            return String::new();
        }
        let mut body = String::new();
        for item in &block.items {
            // The methods of a trait are as public as the trait, and have no `pub` of their own.
            let ImplItem::Fn(f) = item else { continue };
            if has_contract(&f.attrs) && !is_proven {
                self.refuse(module, f.sig.ident.span(), "put `#[contract]` on the `impl` block too, or the prover cannot read this contract");
            }
            if is_trait || is_public(&f.vis) {
                let method = self.function(
                    module,
                    &f.attrs,
                    item.span(),
                    &f.sig,
                    Some(block),
                    is_proven || has_contract(&f.attrs),
                );
                if !method.is_empty() {
                    body = if body.is_empty() {
                        method
                    } else {
                        body + "\n\n" + &method
                    };
                }
            }
        }
        if body.is_empty() {
            body
        } else {
            format!("{header} {{\n{body}\n{indent}}}")
        }
    }

    /// The docs of a type, constant or trait, then all of it.
    fn definition(&mut self, module: &Module, attrs: &[Attribute], item: &Item) -> String {
        if let Item::Trait(t) = item {
            for method in &t.items {
                if let TraitItem::Fn(f) = method {
                    self.refuse_precondition(module, &f.attrs, &f.sig);
                }
            }
        }
        if !matches!(item, Item::Const(_) | Item::Static(_))
            && attrs
                .iter()
                .any(|a| is_contract(a) && a.meta.require_list().is_ok())
        {
            self.refuse(
                module,
                item.span(),
                "`#[contract]` takes arguments only on functions, loops and constants",
            );
        }
        kept_attributes(module, attrs)
            + module.text(
                start_without(attrs, item.span(), module.source)..item.span().byte_range().end,
            )
    }

    fn macro_call(&mut self, module: &Module, call: &ItemMacro) -> String {
        let name = call
            .mac
            .path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .unwrap_or_default();
        match name.as_str() {
            "spec" => {
                let braces = call.mac.delimiter.span();
                return module.source
                    [braces.open().byte_range().end..braces.close().byte_range().start]
                    .to_owned();
            }
            "lemmas" => self.check_lemmas(module, call),
            "macro_rules" => {}
            _ => self.gap(module, &format!("the code that `{name}!` generates")),
        }
        String::new()
    }

    /// The page leaves `lemmas!` out, so nothing in there may change what a contract means: only
    /// proof functions, imports, and private specification functions that the page never mentions.
    fn check_lemmas(&mut self, module: &Module, call: &ItemMacro) {
        let mut header: Vec<String> = Vec::new();
        for token in call.mac.tokens.clone() {
            let has = |word: &str| header.iter().any(|w| w == word);
            match &token {
                TokenTree::Ident(name) if header.last().is_some_and(|last| last == "fn") => {
                    if has("spec") {
                        self.private.push(Private {
                            module: module.name.clone(),
                            name: name.to_string(),
                            place: module.place(name.span()),
                            code: None,
                        });
                    }
                    header.clear();
                }
                TokenTree::Ident(word) => {
                    if word == "impl"
                        || word == "trait"
                        || (word == "fn" && has("pub") && !has("proof"))
                    {
                        self.refuse(module, word.span(), "`lemmas!` is for proofs, and the owner's page leaves it out. Move this to `spec!`");
                    }
                    header.push(word.to_string());
                }
                // The `(crate)` in `pub(crate)`
                TokenTree::Group(group) if group.delimiter() == Delimiter::Parenthesis => {}
                _ => header.clear(),
            }
        }
    }

    /// The owner has to be able to look up every word on the page.
    fn show_private_definitions(&mut self) {
        while let Some(i) = self
            .private
            .iter()
            .position(|p| self.modules.iter().any(|(_, code)| mentions(code, &p.name)))
        {
            let Private {
                module,
                name,
                place,
                code,
            } = self.private.swap_remove(i);
            let Some(code) = code else {
                self.refused.push(format!("{place}: the owner's page uses `{name}`, so define it in `spec!`, not in `lemmas!`."));
                continue;
            };
            match self.modules.iter_mut().find(|(name, _)| *name == module) {
                Some((_, shown)) => add(shown, &code),
                None => self.modules.push((module, unindented(&code))),
            }
        }
    }

    fn gap(&mut self, module: &Module, what: &str) {
        let line = format!("- {what} in `{}`", module.name);
        if !self.gaps.contains(&line) {
            self.gaps.push(line);
        }
    }

    fn refuse(&mut self, module: &Module, at: Span, reason: &str) {
        self.refused
            .push(format!("{}: {reason}.", module.place(at)));
    }
}

/// `Shelf` in `impl crate::Shelf<T>`, and nothing for a type without a name.
fn type_name(ty: &Type) -> String {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .map(|s| s.ident.to_string())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// The docs, and the contract if it says anything, each on its own line.
fn kept_attributes(module: &Module, attrs: &[Attribute]) -> String {
    let kept = attrs
        .iter()
        .filter(|a| a.path().is_ident("doc") || (is_contract(a) && a.meta.require_list().is_ok()));
    kept.map(|a| module.text(a.span().byte_range()).to_owned() + "\n")
        .collect()
}

/// Where an item starts if you leave out its attributes.
fn start_without(attrs: &[Attribute], item: Span, source: &str) -> usize {
    let Some(last) = attrs.iter().rfind(|a| matches!(a.style, AttrStyle::Outer)) else {
        return item.byte_range().start;
    };
    let after = last.span().byte_range().end;
    after + (source[after..].len() - source[after..].trim_start().len())
}

/// Whether the contract has one of these clauses. In `f.requires(x)` the word is no clause.
fn has_clause(attrs: &[Attribute], names: &[&str]) -> bool {
    attrs
        .iter()
        .filter(|a| is_contract(a))
        .filter_map(|a| a.meta.require_list().ok())
        .any(|contract| {
            let mut after_dot = false;
            contract.tokens.clone().into_iter().any(|token| {
                let found = !after_dot
                    && matches!(&token, TokenTree::Ident(w) if names.iter().any(|name| w == name));
                after_dot = matches!(&token, TokenTree::Punct(p) if p.as_char() == '.');
                found
            })
        })
}

fn add(code: &mut String, part: &str) {
    if !part.trim().is_empty() {
        if !code.is_empty() {
            code.push_str("\n\n");
        }
        code.push_str(&unindented(part));
    }
}

/// `text` without the spaces that all of its lines start with.
fn unindented(text: &str) -> String {
    let lines = || text.lines().filter(|line| !line.trim().is_empty());
    let indent = lines()
        .map(|line| line.len() - line.trim_start().len())
        .min()
        .unwrap_or(0);
    let lines: Vec<&str> = text
        .lines()
        .map(|line| line.get(indent..).unwrap_or(""))
        .collect();
    lines.join("\n").trim().to_owned()
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `code` uses `name`. A comment does not count.
fn mentions(code: &str, name: &str) -> bool {
    let mut found = false;
    for_each_word(
        code.parse().unwrap_or_default(),
        false,
        &mut |word, _, _| found |= word == name,
    );
    found
}

fn is_public(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

fn is_contract(attr: &Attribute) -> bool {
    attr.path()
        .segments
        .last()
        .is_some_and(|s| s.ident == "contract")
}

fn has_contract(attrs: &[Attribute]) -> bool {
    attrs.iter().any(is_contract)
}

/// `#[test]` or `#[cfg(test)]`
fn is_test(attrs: &[Attribute]) -> bool {
    let is_cfg_test = |a: &Attribute| {
        a.path().is_ident("cfg")
            && a.meta
                .require_list()
                .is_ok_and(|list| list.tokens.to_string() == "test")
    };
    attrs
        .iter()
        .any(|a| a.path().is_ident("test") || is_cfg_test(a))
}

fn parts(item: &Item) -> (&[Attribute], &Visibility, Option<&Ident>) {
    match item {
        Item::Const(i) => (&i.attrs, &i.vis, Some(&i.ident)),
        Item::Enum(i) => (&i.attrs, &i.vis, Some(&i.ident)),
        Item::Fn(i) => (&i.attrs, &i.vis, None),
        Item::ForeignMod(i) => (&i.attrs, &Visibility::Inherited, None),
        Item::Impl(i) => (&i.attrs, &Visibility::Inherited, None),
        Item::Macro(i) => (&i.attrs, &Visibility::Inherited, None),
        Item::Mod(i) => (&i.attrs, &i.vis, None),
        Item::Static(i) => (&i.attrs, &i.vis, Some(&i.ident)),
        Item::Struct(i) => (&i.attrs, &i.vis, Some(&i.ident)),
        Item::Trait(i) => (&i.attrs, &i.vis, Some(&i.ident)),
        Item::Type(i) => (&i.attrs, &i.vis, Some(&i.ident)),
        Item::Union(i) => (&i.attrs, &i.vis, Some(&i.ident)),
        Item::Use(i) => (&i.attrs, &i.vis, None),
        _ => (&[], &Visibility::Inherited, None),
    }
}
