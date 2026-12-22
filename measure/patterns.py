"""Breaks the code that the skill teaches in one place at a time. The gate has to notice all of it.

python3 measure/patterns.py
"""

import os
import re
import subprocess
from concurrent.futures import ThreadPoolExecutor

from common import GATE, PROVABLE, ROOT, WORK, build_gate, fresh

MISTAKES = {
    "sum: wraps around": ("sum = sum.checked_add(amount)?;", "sum = sum.wrapping_add(amount);"),
    "sum: starts at 1": ("let mut sum = 0u64;", "let mut sum = 1u64;"),
    "fitting: refuses an exact fit": ("if amount > left {", "if amount >= left {"),
    "fitting: skips instead of stopping": ("            return i;\n", "            continue;\n"),
    "capped: larger instead of smaller": ("amount.min(cap)", "amount.max(cap)"),
    "fee: rounds up": ("u128::from(bps) / 10_000) as u64)", "u128::from(bps) / 10_000) as u64 + 1)"),
    "fee: accepts more than 100%": ("if bps > 10_000 {", "if bps > 10_001 {"),
    "split: wrong shift": ("(n & 7, n >> 3)", "(n & 7, n >> 2)"),
    "percent: accepts 101": ("if n <= 100 { Some", "if n <= 101 { Some"),
    "percent: no rest": ("Self(100 - self.0)", "Self(self.0)"),
    "known answer: 7 instead of 6": ("== 6) by (compute)", "== 7) by (compute)"),
    "count_below: never ends": ("low = middle + 1;", "low = middle;"),
    "count_below: wrong side": ("list[middle] < limit", "list[middle] <= limit"),
}

skill = ROOT / "skills/rsattle"
text = (skill / "SKILL.md").read_text() + (skill / "references/writing-proofs.md").read_text()
use = "use rsattle::prelude::*;\n"
code = use + "\n".join(re.findall(r"^```rust\n(.*?)^```", text, re.MULTILINE | re.DOTALL)).replace(use, "")


def check(number, program):
    folder = fresh(f"pattern-{number}", PROVABLE, lib="#![allow(dead_code)]\n" + program)

    environment = {**os.environ, "CARGO_TARGET_DIR": str(WORK / f"patterns-{number % 3}")}

    def gate(*arguments):
        command = [GATE, *arguments]
        return subprocess.run(command, check=False, cwd=folder, env=environment, capture_output=True, text=True)

    gate("accept")
    result = gate()
    return result.returncode == 0, result.stdout.strip().splitlines()[-1].split("proofs: ")[-1].split(".")[0]


def broken(item):
    number, (name, (right, wrong)) = item
    assert code.count(right) == 1, f"{name}: {code.count(right)} places"
    passed, verdict = check(number, code.replace(right, wrong))
    return passed, f"{'MISSED ' if passed else 'noticed'}  {name}: {verdict}"


build_gate()
passed, verdict = check(0, code)
print(f"as taught: {verdict}")
assert passed
with ThreadPoolExecutor(3) as pool:
    results = list(pool.map(broken, enumerate(MISTAKES.items(), 1)))
print(*(line for _, line in results), sep="\n")
print(f"{sum(not passed for passed, _ in results)} of {len(results)} mistakes noticed")
