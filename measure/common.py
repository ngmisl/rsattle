"""What the measuring scripts share. They work in `target/measure` and change nothing else."""

import re
import shutil
import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
WORK = ROOT / "target/measure"
# The task in rattle-llm-advantage, and the example here that solves it
TASKS = {"T1": "compactsize", "T2": "amounts", "T3": "barrett"}
GATE = str(ROOT / "target/debug/cargo-rsattle")
PROVABLE = f"""[dependencies]
rsattle = {{ path = "{ROOT}" }}
vstd = {{ version = "=0.0.0-2026-12-20-0236", optional = true }}
[features]
prove = ["dep:vstd", "rsattle/prove"]
[package.metadata.verus]
verify = true
"""


def matching(text, start):
    """The place after the bracket that closes the one at `start`."""
    pairs = {"{": "}", "[": "]", "(": ")"}
    depth, i = 0, start
    while True:
        depth += {text[start]: 1, pairs[text[start]]: -1}.get(text[i], 0)
        i += 1
        if depth == 0:
            return i


def cut(text, pattern, put=lambda removed: ""):
    """Replaces everything from `pattern`, which ends in a bracket, up to the closing bracket."""
    out, i = "", 0
    for found in re.finditer(pattern, text):
        if found.start() >= i:
            end = matching(text, found.end() - 1)
            out += text[i : found.start()] + put(text[found.start() : end])
            i = end
    return out + text[i:]


PROOF_BLOCKS = r"\b(?:spec|lemmas|proof)! ?\{"


def without_macros(text):
    """The same program without anything from rsattle."""
    text = cut(cut(text, PROOF_BLOCKS), r"#\[(?=contract)")
    return text.replace("use rsattle::prelude::*;", "")


def plain_rust(clone, task):
    """The plain Rust version from the experiment, without its unit tests."""
    text = (Path(clone) / f"runs/R-{task}-a/src/lib.rs").read_text()
    tests = re.search(r"^#\[cfg\(test\)\]\s*mod ", text, re.MULTILINE)
    return text[: tests.start()] if tests else text


def fresh(name, manifest, **sources):
    """A new crate in `target/measure`. `lib="…"` becomes `src/lib.rs`."""
    folder = WORK / name
    shutil.rmtree(folder / "src", ignore_errors=True)
    (folder / "src").mkdir(parents=True)
    title = re.sub(r"\W", "_", name)
    (folder / "Cargo.toml").write_text(
        f'[package]\nname = "{title}"\nversion = "0.0.0"\nedition = "2024"\n[workspace]\n{manifest}'
    )
    for module, text in sources.items():
        (folder / f"src/{module}.rs").write_text(text)
    return folder


def build_gate():
    subprocess.run(["cargo", "build", "--quiet", "-p", "cargo-rsattle", "--target-dir", "target"], cwd=ROOT, check=True)
