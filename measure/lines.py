"""Counts the lines of each example: code, contracts with their definitions, and proof.

    python3 measure/lines.py

Without comments, blank lines and unit tests. Loop invariants count as proof.
"""

import re

from common import ROOT, cut


def lines(text):
    text = re.sub(r"^\s*//.*$", "", text, flags=re.MULTILINE)
    return sum(bool(line.strip()) for line in text.splitlines())


PROOFS = r"\b(?:lemmas|proof)! ?\{"
LOOP = r"\b(?:invariant|decreases)\b"
CONTRACT = r"(?m)^#\[(?=contract)"
CONTRACT_INSIDE = r"(?m)^ +#\[(?=contract)"


def measure(example):
    code = (ROOT / f"examples/{example}/src/lib.rs").read_text()
    code = re.split(r"^#\[cfg\(test\)\]", code, flags=re.MULTILINE)[0]
    removed = []
    for pattern in [r"\bspec! ?\{", PROOFS, CONTRACT, CONTRACT_INSIDE]:
        code = cut(code, pattern, lambda part: removed.append(part) or "")
    proof = [
        part for part in removed if re.match(PROOFS, part) or part.startswith(("#", " ")) and re.search(LOOP, part)
    ]
    a, c = lines(code), sum(map(lines, proof))
    b = sum(map(lines, removed)) - c
    print(f"{example}: {a} code, {b} contracts, {c} proof, {(b + c) / a:.1f} per line of code")


for example in ["compactsize", "amounts", "barrett", "ledger"]:
    measure(example)
