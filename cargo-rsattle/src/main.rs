//! `cargo rsattle`: every contract proven, none changed unseen.

mod page;
mod prover;
mod shortcuts;

use page::Page;
use prover::{Outcome, Prover, has_seen};
use serde_json::Value;
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, ExitCode, Stdio},
};

type Result<T> = std::result::Result<T, String>;

const HELP: &str = "\
Proves the contracts of a crate that uses `rsattle`.

Usage: cargo rsattle [accept] [-p <crate>]

  cargo rsattle          Pass only if every contract is proven, no shortcut is used, and
                         CONTRACTS.md matches the code
  cargo rsattle accept   Write CONTRACTS.md from the code, for the owner to review

  -p, --package <crate>  Only this crate of the workspace
";

const SETUP: &str = "\
Add this to its Cargo.toml, with the `vstd` version that belongs to your Verus release:

    [features]
    prove = [\"dep:vstd\", \"rsattle/prove\"]

    [dependencies]
    vstd = { version = \"=0.0.0-2026-12-20-0236\", optional = true }

    [package.metadata.verus]
    verify = true";

/// A crate that has opted in to proofs.
pub struct Package {
    name: String,
    /// The name of its library, as the prover writes it.
    library: String,
    folder: PathBuf,
    root_file: PathBuf,
    /// Cargo's target folder.
    target: PathBuf,
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(2)
        }
    }
}

fn run() -> Result<bool> {
    let mut accept = false;
    let mut only = None;
    // Cargo passes the name of the subcommand first.
    let mut args = env::args().skip(1).skip_while(|arg| arg == "rsattle");
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "accept" => accept = true,
            "-p" | "--package" => only = Some(args.next().ok_or("`-p` needs the name of a crate")?),
            "-h" | "--help" => {
                print!("{HELP}");
                return Ok(true);
            }
            other => return Err(format!("unknown argument `{other}`\n\n{HELP}")),
        }
    }
    let packages = packages(only.as_deref())?;
    let mut passed = true;
    for package in &packages {
        passed &= if accept {
            write_page(package)?
        } else {
            check(package)?
        };
    }
    Ok(passed)
}

/// Writes the page for the owner to review.
fn write_page(package: &Package) -> Result<bool> {
    let page = Page::read(&package.root_file, &package.library)?;
    if refuses(package, &page) {
        return Ok(false);
    }
    let file = package.folder.join("CONTRACTS.md");
    let before = fs::read_to_string(&file).unwrap_or_default();
    let now = page.markdown(&package.library);
    fs::write(&file, &now).map_err(|e| format!("cannot write {}: {e}", file.display()))?;
    let (name, file) = (&package.name, file.display());
    if before == now {
        println!("{name}: {file} was up to date.");
    } else if before.is_empty() {
        println!("{name}: wrote {file}. Its owner should review it before it is merged.");
    } else {
        print_difference(&before, &now);
        println!(
            "{name}: wrote {file}. This changes a page that was accepted before, and that is the \
             owner's decision. If they did not ask for it, undo it in the code and run `accept` again."
        );
    }
    Ok(true)
}

fn check(package: &Package) -> Result<bool> {
    let page = Page::read(&package.root_file, &package.library)?;
    if refuses(package, &page) {
        return Ok(false);
    }
    let accepted = is_accepted(package, &page.markdown(&package.library));
    let proven = is_proven(package, &page)?;
    Ok(accepted && proven)
}

fn refuses(package: &Package, page: &Page) -> bool {
    for shortcut in &page.refused {
        println!("{}: refused: {shortcut}", package.name);
    }
    !page.refused.is_empty()
}

/// Whether CONTRACTS.md is what the code promises now.
fn is_accepted(package: &Package, now: &str) -> bool {
    let Ok(accepted) = fs::read_to_string(package.folder.join("CONTRACTS.md")) else {
        println!(
            "{}: contracts: no CONTRACTS.md yet. Write it with `cargo rsattle accept` and have the owner review it.",
            package.name
        );
        return false;
    };
    if accepted == now {
        println!("{}: contracts: CONTRACTS.md is up to date", package.name);
        return true;
    }
    println!(
        "{}: contracts: CHANGED since CONTRACTS.md was written:\n",
        package.name
    );
    print_difference(&accepted, now);
    println!(
        "If nobody asked for this change, undo it in the code. If the owner wants it, run `cargo rsattle accept`.\n"
    );
    false
}

fn print_difference(accepted: &str, now: &str) {
    println!(
        "{}",
        similar::TextDiff::from_lines(accepted, now)
            .unified_diff()
            .header("CONTRACTS.md", "the code now")
    );
}

fn is_proven(package: &Package, page: &Page) -> Result<bool> {
    match Prover::find()?.prove(package)? {
        Outcome::Proven { done, functions } => {
            let mut has_seen_all = true;
            for f in page.functions.iter().filter(|f| !has_seen(&functions, f)) {
                has_seen_all = false;
                let owner = f
                    .owner
                    .as_ref()
                    .map(|owner| format!("{owner}::"))
                    .unwrap_or_default();
                println!(
                    "{}: proofs: the prover never saw `{}::{owner}{}`. Is it behind a `cfg`?",
                    package.name, f.module, f.name
                );
            }
            if has_seen_all {
                println!("{}: proofs: {done} done, 0 open", package.name);
            }
            Ok(has_seen_all)
        }
        Outcome::Open { done, open } => {
            println!(
                "{}: proofs: {open} OPEN, {done} done. The errors above show what is not proven yet.",
                package.name
            );
            Ok(false)
        }
        Outcome::NotReached => {
            println!(
                "{}: proofs: NOT REACHED. Fix the errors above first.",
                package.name
            );
            Ok(false)
        }
    }
}

/// The crates of this workspace that have opted in to proofs, or just the one called `only`.
fn packages(only: Option<&str>) -> Result<Vec<Package>> {
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cannot run cargo: {e}"))?;
    if !output.status.success() {
        return Err("`cargo metadata` failed".to_owned());
    }
    let metadata: Value = serde_json::from_slice(&output.stdout)
        .map_err(|e| format!("cannot read `cargo metadata`: {e}"))?;
    let target = PathBuf::from(text(&metadata["target_directory"]));
    let mut packages = Vec::new();
    for package in metadata["packages"].as_array().into_iter().flatten() {
        let name = text(&package["name"]);
        if only.is_some_and(|only| only != name) || package["metadata"]["verus"]["verify"] != true {
            continue;
        }
        let turns_on_prover = |feature: &Value| {
            feature.as_array().is_some_and(|parts| {
                ["dep:vstd", "rsattle/prove"]
                    .iter()
                    .all(|needed| parts.iter().any(|part| part == needed))
            })
        };
        if !turns_on_prover(&package["features"]["prove"]) {
            return Err(format!(
                "`{name}` has no `prove` feature that turns the prover on.\n\n{SETUP}"
            ));
        }
        let is_library = |target: &&Value| {
            target["kind"]
                .as_array()
                .is_some_and(|kinds| kinds.iter().any(|kind| kind == "lib" || kind == "rlib"))
        };
        let Some(library) = package["targets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(is_library)
        else {
            return Err(format!(
                "`{name}` has no library. Put the code to prove in one, and call it from the program."
            ));
        };
        packages.push(Package {
            library: text(&library["name"]).replace('-', "_"),
            folder: from_here(&text(&package["manifest_path"]))
                .parent()
                .map(PathBuf::from)
                .unwrap_or_default(),
            root_file: from_here(&text(&library["src_path"])),
            target: target.clone(),
            name,
        });
    }
    if packages.is_empty() {
        let problem = only.map_or("no crate here is".to_owned(), |only| {
            format!("`{only}` is not")
        });
        return Err(format!("{problem} set up for proofs.\n\n{SETUP}"));
    }
    Ok(packages)
}

/// The path without the current folder, which is shorter to read.
fn from_here(path: &str) -> PathBuf {
    let here = env::current_dir().unwrap_or_default();
    Path::new(path)
        .strip_prefix(here)
        .unwrap_or(Path::new(path))
        .to_owned()
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}
