//! Runs the prover, Verus, and reads its report.

use crate::{Package, Result, page::Function};
use serde_json::Value;
use std::{
    env, fs,
    path::PathBuf,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Prover {
    folder: PathBuf,
}

pub enum Outcome {
    Proven {
        done: u64,
        functions: Vec<String>,
    },
    Open {
        done: u64,
        open: u64,
    },
    /// The code did not compile, or used something that the prover's strict mode refuses.
    NotReached,
}

impl Prover {
    pub fn find() -> Result<Self> {
        let program = format!("cargo-verus{}", env::consts::EXE_SUFFIX);
        env::split_paths(&env::var_os("PATH").unwrap_or_default())
            .find_map(|folder| fs::canonicalize(folder.join(&program)).ok()?.parent().map(PathBuf::from))
            .map(|folder| Self { folder })
            .ok_or_else(|| {
                "the prover is not on your PATH. Download the Verus release that matches your `vstd` version from \
                 https://github.com/verus-lang/verus/releases, unpack it, and add its folder to PATH."
                    .to_owned()
            })
    }

    /// Proves the library of `package` from scratch. Its open goals go to the terminal.
    pub fn prove(&self, package: &Package) -> Result<Outcome> {
        // A new value on every run makes cargo prove the crate again instead of trusting its cache.
        let run = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        let output = Command::new(self.folder.join("cargo-verus"))
            .args([
                "verus",
                "focus",
                "--check-toolchain",
                "--features",
                "prove",
                "-p",
                &package.name,
            ])
            .arg("--manifest-path")
            .arg(package.folder.join("Cargo.toml"))
            .arg("--target-dir")
            .arg(package.target.join("rsattle"))
            .args([
                "--lib",
                "--",
                "--no-cheating",
                "--expand-errors",
                "--output-json",
            ])
            // Stable Rust has no attribute macros on loops yet; the prover's compiler can turn them on.
            .arg("-Zcrate-attr=feature(proc_macro_hygiene)")
            .args(["--cfg", &format!("rsattle_run=\"{run}\"")])
            // The prover sets this while it compiles. Without it here too, cargo thinks that
            // everything has changed and builds the prover's library again on every run.
            .env(
                "VERUS_Z3_PATH",
                self.folder.join(format!("z3{}", env::consts::EXE_SUFFIX)),
            )
            .stderr(Stdio::inherit())
            .output()
            .map_err(|e| format!("cannot run the prover: {e}"))?;
        let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_default();
        let results = &report["verification-results"];
        let done = results["verified"].as_u64().unwrap_or(0);
        let open = results["errors"].as_u64().unwrap_or(0);
        if open > 0 {
            return Ok(Outcome::Open { done, open });
        }
        if !output.status.success()
            || results["success"] != true
            || results["is-verifying-entire-crate"] != true
        {
            return Ok(Outcome::NotReached);
        }
        let functions = report["func-details"]
            .as_object()
            .map(|f| f.keys().cloned().collect())
            .unwrap_or_default();
        Ok(Outcome::Proven { done, functions })
    }
}

/// Whether the prover's report has this function. It leaves out what it never saw, such as code for
/// another platform.
pub fn has_seen(reported: &[String], f: &Function) -> bool {
    reported.iter().any(|path| {
        let Some((place, name)) = path.rsplit_once("::") else {
            return false;
        };
        let is_place = match &f.owner {
            None => place == f.module,
            // `shelf::Shelf::add`, or `shelf::impl&%0::add` when the type is not one of the crate's own
            Some(owner) => place.rsplit_once("::").is_some_and(|(module, last)| {
                last == owner || (last.starts_with("impl&%") && module == f.module)
            }),
        };
        is_place && name == f.name
    })
}
