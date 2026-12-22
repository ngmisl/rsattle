//! Runs `cargo rsattle` on small crates.
//!
//! The tests that need the prover are ignored by default. With Verus on your PATH, run them too:
//! `cargo test -- --include-ignored`

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const REPOSITORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");

/// A crate that only exists for a test.
struct Crate {
    folder: PathBuf,
}

impl Crate {
    fn new(name: &str, source: &str) -> Self {
        let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(folder.join("src")).unwrap();
        let shelf =
            fs::read_to_string(format!("{REPOSITORY}/cargo-rsattle/tests/shelf/Cargo.toml"))
                .unwrap();
        let manifest = shelf
            .replace("\"shelf\"", &format!("\"{name}\""))
            .replace("../../..", REPOSITORY);
        fs::write(folder.join("Cargo.toml"), manifest).unwrap();
        let this = Self { folder };
        this.write(source);
        this
    }

    fn write(&self, source: &str) {
        let source = format!("#![allow(unused)]\nuse rsattle::prelude::*;\n{source}\n");
        fs::write(self.folder.join("src/lib.rs"), source).unwrap();
    }

    /// Whether the command passes, and everything it says.
    fn rsattle(&self, arguments: &[&str]) -> (bool, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_cargo-rsattle"))
            .arg("rsattle")
            .args(arguments)
            .current_dir(&self.folder)
            // One folder for all tests, so that the prover's library is built only once.
            .env(
                "CARGO_TARGET_DIR",
                concat!(env!("CARGO_TARGET_TMPDIR"), "/target"),
            )
            .output()
            .unwrap();
        let said =
            String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
        (output.status.success(), said.into_owned())
    }

    fn page(&self) -> String {
        fs::read_to_string(self.folder.join("CONTRACTS.md")).unwrap()
    }
}

#[test]
fn refuses_shortcuts() {
    let shortcuts = [
        // Settings that switch checks off
        (
            "trusted",
            "#[verus::trusted] #[contract(r => ensures r == 2)] pub fn f() -> u64 { proof! { assume(false); } 1 }",
            "verus::trusted",
        ),
        (
            "external",
            "#[verifier::external] #[contract(r => ensures r == 2)] pub fn f() -> u64 { 1 }",
            "verifier::external",
        ),
        (
            "external_module",
            "#[verifier::external] pub mod m {}",
            "verifier::external",
        ),
        (
            "external_inside",
            "pub mod m { #![verifier::external] }",
            "verifier::external",
        ),
        (
            "external_body",
            "#[contract(r => ensures r == 2)] #[verifier::external_body] pub fn f() -> u64 { 1 }",
            "verifier::external_body",
        ),
        (
            "old_syntax",
            "#[verifier(external_body)] #[contract(r => ensures r == 2)] pub fn f() -> u64 { 1 }",
            "verifier::..",
        ),
        (
            "forever",
            "#[verifier::exec_allows_no_decreases_clause] #[contract(r => ensures r == 2)] pub fn f() -> u64 { loop {} }",
            "exec_allows",
        ),
        // Code that is proven, but not the code that ships
        (
            "split",
            "pub fn f() -> u64 { #[cfg(verus_only)] return 2; #[cfg(not(verus_only))] return 1; }",
            "verus_only",
        ),
        (
            "split_expression",
            "pub fn f() -> u64 { if cfg!(verus_only) { 2 } else { 1 } }",
            "verus_only",
        ),
        (
            "split_feature",
            "#[cfg(feature = \"prove\")] const N: u64 = 2; #[cfg(not(feature = \"prove\"))] const N: u64 = 1;",
            "`prove`",
        ),
        (
            "size",
            "spec! { global layout usize is size == 8; }",
            "`global`",
        ),
        // Contracts that the owner would not see, or would misread
        (
            "raw_macro",
            "verus! { pub fn f() {} }",
            "instead of `verus!`",
        ),
        (
            "raw_attribute",
            "#[verus_spec(r => ensures r == 1)] pub fn f() -> u64 { 1 }",
            "instead of `verus_spec`",
        ),
        ("included", "include!(\"other.rs\");", "`include!`"),
        (
            "hidden",
            "lemmas! { pub open spec fn ok(n: u64) -> bool { true } }",
            "Move this to `spec!`",
        ),
        (
            "hidden_method",
            "lemmas! { impl Foo { spec fn ok(&self) -> bool { true } } }",
            "Move this to `spec!`",
        ),
        (
            "hidden_word",
            "spec! { pub closed spec fn ok(n: u64) -> bool { secret(n) } } lemmas! { spec fn secret(n: u64) -> bool { true } }",
            "uses `secret`",
        ),
        // Conditions that nobody checks
        (
            "condition",
            "#[contract(r => requires n < 10, ensures r == n + 1)] pub fn f(n: u64) -> u64 { n + 1 }",
            "`f` is public and has a `requires`",
        ),
        (
            "method_condition",
            "pub struct S; #[contract] impl S { #[contract(requires n < 10)] pub fn g(n: u64) {} }",
            "`g` is public and has a `requires`",
        ),
        (
            "half_marked",
            "pub struct S; impl S { #[contract] pub fn g(n: u64) {} }",
            "on the `impl` block too",
        ),
    ];
    for (name, source, reason) in shortcuts {
        let (passed, said) = Crate::new(name, source).rsattle(&["accept"]);
        assert!(
            !passed && said.contains("refused: src/lib.rs:") && said.contains(reason),
            "{name}: {said}"
        );
    }
}

#[test]
fn leaves_ordinary_code_alone() {
    let source = r#"
        mod verifier { pub(crate) fn check(verus: u8) -> bool { verus > 0 } }
        /// Calls `verifier::external`, which is only a comment.
        #[contract]
        #[verifier::rlimit(50)]
        pub fn f(global: u8) -> bool { let include = verifier::check(global); include }
        #[contract(r => requires f.requires((n,)), ensures r)]
        pub(crate) fn g(f: impl Fn(u8) -> bool, n: u8) -> bool { f(n); true }
        #[cfg(test)]
        mod tests { #[test] fn t() { if cfg!(verus_only) {} } }
    "#;
    let (passed, said) = Crate::new("ordinary", source).rsattle(&["accept"]);
    assert!(passed, "{said}");
}

#[test]
fn writes_the_page() {
    let shelf = Path::new(REPOSITORY).join("cargo-rsattle/tests/shelf");
    let copy = Crate::new("shelf", "");
    for file in ["lib.rs", "label.rs", "limits.rs"] {
        fs::copy(
            shelf.join("src").join(file),
            copy.folder.join("src").join(file),
        )
        .unwrap();
    }
    let (passed, said) = copy.rsattle(&["accept"]);
    assert!(passed, "{said}");
    assert_eq!(
        copy.page(),
        fs::read_to_string(shelf.join("CONTRACTS.md")).unwrap()
    );
}

#[test]
fn shows_what_is_not_proven() {
    let source = r#"
        pub fn no_contract(n: u64) -> u64 { n + 1 }
        #[contract] #[cfg(target_os = "none")] pub fn elsewhere() {}
        thread_local! { static N: u8 = 1; }
        pub trait T { fn f(&self) {} }
        impl T for u8 {}
        unsafe extern "C" { fn abs(n: i32) -> i32; }
    "#;
    let gaps = Crate::new("gaps", source);
    gaps.rsattle(&["accept"]);
    let page = gaps.page();
    assert!(
        page.contains("1 of 2 public functions have a contract."),
        "{page}"
    );
    let not_proven = page.split("## Not proven").nth(1).unwrap();
    for gap in [
        "`pub fn no_contract(n: u64) -> u64`",
        "`cfg(target_os = \"none\")`",
        "`thread_local!`",
        "default methods of `trait T`",
        "`impl T for u8`",
        "`extern` block",
    ] {
        assert!(not_proven.contains(gap), "no {gap} in {not_proven}");
    }
}

#[test]
fn a_changed_contract_needs_the_owner() {
    let first = "#[contract(r => ensures r == n / 2)] pub fn half(n: u64) -> u64 { n / 2 }";
    let half = Crate::new("changed", first);
    let (passed, said) = half.rsattle(&[]);
    assert!(!passed && said.contains("no CONTRACTS.md yet"), "{said}");
    half.rsattle(&["accept"]);
    let (_, said) = half.rsattle(&[]);
    assert!(said.contains("CONTRACTS.md is up to date"), "{said}");
    half.write(&first.replace("r == n / 2", "r <= n"));
    let (passed, said) = half.rsattle(&[]);
    assert!(
        !passed
            && said.contains(
                "-#[contract(r => ensures r == n / 2)]\n+#[contract(r => ensures r <= n)]"
            ),
        "{said}"
    );
    let (_, said) = half.rsattle(&["accept"]);
    assert!(
        said.contains("+#[contract(r => ensures r <= n)]") && said.contains("owner's decision"),
        "{said}"
    );
    let (_, said) = half.rsattle(&["accept"]);
    assert!(said.contains("was up to date"), "{said}");
}

#[test]
fn explains_a_missing_setup() {
    let missing = Crate::new("missing", "");
    let manifest = missing.folder.join("Cargo.toml");
    let complete = fs::read_to_string(&manifest).unwrap();
    for part in ["prove = [\"dep:vstd\", \"rsattle/prove\"]", "verify = true"] {
        fs::write(&manifest, complete.replace(part, "")).unwrap();
        let (passed, said) = missing.rsattle(&[]);
        assert!(
            !passed && said.contains("Add this to its Cargo.toml"),
            "{said}"
        );
    }
}

#[test]
#[ignore = "needs the prover"]
fn proves_the_examples() {
    let output = Command::new(env!("CARGO_BIN_EXE_cargo-rsattle"))
        .current_dir(REPOSITORY)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
}

#[test]
#[ignore = "needs the prover"]
fn proves_the_code_in_the_documents() {
    let documents = [
        ("readme", "README.md"),
        ("crate_docs", "src/lib.rs"),
        ("skill", "skills/rsattle/SKILL.md"),
        ("patterns", "skills/rsattle/references/writing-proofs.md"),
    ];
    for (name, file) in documents {
        let text = fs::read_to_string(format!("{REPOSITORY}/{file}")).unwrap();
        let krate = Crate::new(name, &rust_blocks(&text));
        krate.rsattle(&["accept"]);
        assert!(krate.page().contains("pub fn"), "{file} has no example");
        let (passed, said) = krate.rsattle(&[]);
        assert!(passed, "{file}: {said}");
    }
}

#[test]
#[ignore = "needs the prover"]
fn knows_the_standard_library() {
    let krate = Crate::new("known", include_str!("library/known.rs"));
    krate.rsattle(&["accept"]);
    let (passed, said) = krate.rsattle(&[]);
    assert!(passed, "{said}");
}

/// What the documents say about code that the prover does not accept.
#[test]
#[ignore = "needs the prover"]
fn does_not_know_the_whole_standard_library() {
    let sources = [
        (
            "sum_of",
            "pub fn f(v: &[u64]) -> u64 { v.iter().sum() }",
            "1 OPEN",
        ),
        ("pow", "pub fn f() -> u64 { 10u64.pow(2) }", "`core::num::"),
        (
            "to_vec",
            "pub fn f(v: &[u64]) -> Vec<u64> { v.to_vec() }",
            "to_vec` is not supported",
        ),
        (
            "to_le_bytes",
            "pub fn f(n: u64) -> [u8; 8] { n.to_le_bytes() }",
            "to_le_bytes` is not supported",
        ),
        (
            "parse",
            "pub fn f(s: &str) -> Option<u8> { s.parse().ok() }",
            "is not supported",
        ),
        (
            "println",
            "pub fn f() { println!(\"hi\"); }",
            "is not supported",
        ),
        (
            "mutex",
            "pub fn f(m: &std::sync::Mutex<u8>) -> bool { m.lock().is_ok() }",
            "is not supported",
        ),
        (
            "thread",
            "pub fn f() { std::thread::spawn(|| 1u8); }",
            "is not supported",
        ),
        (
            "time",
            "pub fn f() -> bool { std::time::Instant::now().elapsed().as_secs() > 1 }",
            "is not supported",
        ),
        (
            "raw_pointer",
            "pub fn f(p: &u8) -> u8 { let p: *const u8 = p; unsafe { *p } }",
            "does not currently support",
        ),
        (
            "open_slice_pattern",
            "pub fn f(v: &[u8]) -> u8 { match v { [x, ..] => *x, [] => 0 } }",
            "does not currently support",
        ),
    ];
    for (name, function, reason) in sources {
        let krate = Crate::new(name, &format!("#[contract]\n{function}"));
        krate.rsattle(&["accept"]);
        let (passed, said) = krate.rsattle(&[]);
        assert!(!passed && said.contains(reason), "{name}: {said}");
    }
    let unknown_results = Crate::new(
        "unknown",
        r#"
        #[contract(r => ensures r == 2.0f64)] pub fn float() -> f64 { 1.0 + 1.0 }
        #[contract(r => ensures r@.len() > 0)] pub fn text(n: u8) -> String { format!("{n}") }
        #[contract(r => ensures r == exists|i: int| 0 <= i < v@.len() && v@[i] > 1)]
        pub fn any(v: &[u8]) -> bool { v.iter().any(|&x| x > 1) }
        #[contract(r => ensures r == 31)] pub fn zeros() -> u32 { 1u32.leading_zeros() }
        "#,
    );
    unknown_results.rsattle(&["accept"]);
    let (_, said) = unknown_results.rsattle(&[]);
    assert!(said.contains("4 OPEN, 0 done"), "{said}");
}

/// The Rust code in a Markdown text or in the doc comment of a crate, without hidden lines.
fn rust_blocks(text: &str) -> String {
    let mut is_code = false;
    let mut code = String::new();
    for line in text.lines() {
        let line = line.strip_prefix("//!").unwrap_or(line);
        let line = line
            .strip_prefix(' ')
            .filter(|_| text.starts_with("//!"))
            .unwrap_or(line);
        match line {
            "```rust" | "```" if !is_code => is_code = line == "```rust" || text.starts_with("//!"),
            "```" => is_code = false,
            _ if is_code && !line.starts_with("# ") => {
                code += line;
                code.push('\n');
            }
            _ => {}
        }
    }
    code
}

#[test]
#[ignore = "needs the prover"]
fn proves_what_is_true() {
    let shelf = Path::new(REPOSITORY).join("cargo-rsattle/tests/shelf");
    let (passed, said) = Crate { folder: shelf }.rsattle(&[]);
    assert!(
        passed && said.contains("shelf: proofs: 11 done, 0 open"),
        "{said}"
    );
}

#[test]
#[ignore = "needs the prover"]
fn rejects_what_is_not_proven() {
    let sources = [
        (
            "wrong",
            "#[contract(r => ensures r == 2)] pub fn f() -> u64 { 1 }",
            "1 OPEN",
        ),
        (
            "overflow",
            "#[contract] pub fn f(n: u64) -> u64 { n + 1 }",
            "1 OPEN",
        ),
        (
            "out_of_bounds",
            "#[contract] pub fn f(list: &[u8]) -> u8 { list[0] }",
            "1 OPEN",
        ),
        (
            "panics",
            "#[contract] pub fn f(n: Option<u8>) -> u8 { n.unwrap() }",
            "1 OPEN",
        ),
        (
            "divides_by_zero",
            "#[contract] pub fn f(n: u8) -> u8 { 1 / n }",
            "OPEN",
        ),
        (
            "assumes",
            "#[contract(r => ensures r == 2)] pub fn f() -> u64 { proof! { assume(false); } 1 }",
            "NOT REACHED",
        ),
        (
            "admits",
            "#[contract(r => ensures r == 2)] pub fn f() -> u64 { proof! { admit(); } 1 }",
            "NOT REACHED",
        ),
        (
            "axiom",
            "spec! { pub axiom fn lie() ensures false; } #[contract(r => ensures r == 2)] pub fn f() -> u64 { proof! { lie(); } 1 }",
            "NOT REACHED",
        ),
        (
            "assumes_std",
            "spec! { pub assume_specification[u64::isqrt](n: u64) -> (r: u64) ensures false; }",
            "NOT REACHED",
        ),
        (
            "private_word",
            "spec! { spec fn secret(n: u64) -> bool { true } } #[contract(r => ensures secret(r))] pub fn f() -> u64 { 1 }",
            "NOT REACHED",
        ),
        (
            "private_constant",
            "#[contract] const TWO: u64 = 2; #[contract(r => ensures r == TWO)] pub fn f() -> u64 { 2 }",
            "NOT REACHED",
        ),
        (
            "forever",
            "#[contract(r => ensures r == 2)] pub fn f() -> u64 { loop {} }",
            "NOT REACHED",
        ),
        (
            "calls_unproven",
            "fn g() -> u64 { 1 } #[contract] pub fn f() -> u64 { g() }",
            "NOT REACHED",
        ),
        (
            "elsewhere",
            "#[contract] #[cfg(target_os = \"none\")] pub fn f() {}",
            "the prover never saw `elsewhere::f`",
        ),
        (
            "type_error",
            "#[contract] pub fn f() -> u64 { true }",
            "NOT REACHED",
        ),
    ];
    for (name, source, verdict) in sources {
        let krate = Crate::new(name, source);
        krate.rsattle(&["accept"]);
        let (passed, said) = krate.rsattle(&[]);
        assert!(!passed && said.contains(verdict), "{name}: {said}");
    }
}

/// Cargo must not reuse an old verdict, even for a change that keeps the file's size and date.
#[test]
#[ignore = "needs the prover"]
fn proves_again_after_every_change() {
    let right = "#[contract(r => ensures r == 1)] pub fn f() -> u64 { 1 }";
    let krate = Crate::new("again", right);
    krate.rsattle(&["accept"]);
    let file = krate.folder.join("src/lib.rs");
    let date = fs::metadata(&file).unwrap().modified().unwrap();
    for (body, is_right) in [("{ 1 }", true), ("{ 2 }", false), ("{ 1 }", true)] {
        krate.write(&right.replace("{ 1 }", body));
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(date)
            .unwrap();
        let (passed, said) = krate.rsattle(&[]);
        assert_eq!(passed, is_right, "{body}: {said}");
    }
}
