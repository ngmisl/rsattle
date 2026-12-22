"""Compares the machine code of the examples with and without everything from rsattle.

    python3 measure/instructions.py

Names, addresses and the line numbers in panic messages are left out, all other instructions count.
"""

import re
import subprocess

from common import ROOT, WORK, fresh, without_macros

EXAMPLES = ["compactsize", "amounts", "barrett", "ledger"]
SAME = [
    (r"#.*", ""),
    (r"\.Lanon\.\w+\.\d+", "CONSTANT"),
    (r"\b_(?:R|ZN)[\w$.]+", "SYMBOL"),
    (r"\.L\w+", "LABEL"),
]


def functions(assembly):
    found, name = {}, None
    for line in assembly.splitlines():
        label = re.match(r"([A-Za-z_]\w*):", line)
        if label:
            name = label[1]
        elif name and line.startswith("\t") and not line.startswith("\t."):
            for pattern, word in SAME:
                line = re.sub(pattern, word, line)
            found.setdefault(name, []).append(line.strip())
    return sorted(found.values())


def compiled(example, kind, text, level):
    rsattle = f'[dependencies]\nrsattle = {{ path = "{ROOT}" }}\n' if kind == "with" else ""
    # The same crate name twice, so that symbols have the same length
    folder = fresh(
        f"{kind}/{example}",
        f"{rsattle}[profile.release]\ncodegen-units = 1\nopt-level = {level}\noverflow-checks = true\n",
        lib=text,
    )
    manifest = folder / "Cargo.toml"
    manifest.write_text(manifest.read_text().replace(f"{kind}_{example}", example, 1))
    target = WORK / f"{kind}/target-{level}"
    subprocess.run(
        [
            "cargo",
            "rustc",
            "--release",
            "--quiet",
            "--lib",
            "--target-dir",
            str(target),
            "--",
            "--emit",
            "asm",
            "-Awarnings",
        ],
        cwd=folder,
        check=True,
    )
    newest = max((target / "release/deps").glob(f"{example}-*.s"), key=lambda file: file.stat().st_mtime)
    return functions(newest.read_text())


for level, name in [(3, "optimised"), (0, "not optimised")]:
    for example in EXAMPLES:
        text = (ROOT / f"examples/{example}/src/lib.rs").read_text()
        a = compiled(example, "with", text, level)
        b = compiled(example, "without", without_macros(text), level)
        verdict = "the same" if a == b else "DIFFERENT"
        print(f"{example}, {name}: {sum(map(len, a))} instructions in {len(a)} functions, {verdict}")
