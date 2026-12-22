"""Changes the three finished programs in one small way at a time, and counts what is noticed.

    git clone https://github.com/ngmisl/rattle-llm-advantage ../rattle-llm-advantage
    python3 measure/mutants.py ../rattle-llm-advantage rsattle
    python3 measure/mutants.py ../rattle-llm-advantage kani

A changed program is wrong if it fails the hidden tests of that experiment, which also brings the
generator of the changes. `rsattle` checks the examples of this repository, `kani` the plain Rust
version of the same task with the harness in `measure/kani`. Writes `measure/results/TOOL.json`.
"""

import json
import os
import re
import shutil
import statistics
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from common import (
    GATE,
    HERE,
    PROOF_BLOCKS,
    PROVABLE,
    ROOT,
    TASKS,
    WORK,
    build_gate,
    cut,
    fresh,
)

SEED, AT_MOST = "20261221", "25"
SETTINGS = """[profile.release]
overflow-checks = true
[lints.rust]
unexpected_cfgs = { level = "allow" }
"""


def measure(clone, tool, task):
    example = TASKS[task]
    run = clone / f"runs/R-{task}-a/src"
    if tool == "rsattle":
        program = (ROOT / f"examples/{example}/src/lib.rs").read_text()
        folder = fresh(f"{tool}-{task}", PROVABLE + SETTINGS, lib=program, main=(run / "main.rs").read_text())
        check = [GATE]
        ending = ""
    else:
        program = (run / "lib.rs").read_text()
        folder = fresh(f"{tool}-{task}", SETTINGS, lib=program, main=(run / "main.rs").read_text())
        shutil.copy(HERE / f"kani/{example}.rs", folder / "src/harness.rs")
        check = ["cargo", "kani", "--lib"]
        ending = "\n#[cfg(kani)]\nmod harness;\n"
    crate = folder.name.replace("-", "_")
    main = folder / "src/main.rs"
    main.write_text(re.sub(rf"\b{task.lower()}::", f"{crate}::", main.read_text()))
    environment = dict(os.environ, CARGO_TARGET_DIR=str(folder / "target"))

    def call(*command):
        return subprocess.run(command, check=False, cwd=folder, env=environment, capture_output=True, text=True)

    def judge(text):
        (folder / "src/lib.rs").write_text(text + ending)
        if call("cargo", "build", "--release", "--quiet").returncode:
            return "does not compile", None, 0.0
        tests = call(
            sys.executable, str(WORK / "oracle/oracle.py"), "--task", task, "--cmd", f"{folder}/target/release/{crate}"
        )
        start = time.time()
        passed = call(*check).returncode == 0
        return "passes" if tests.returncode == 0 else "fails", "accepted" if passed else "stopped", time.time() - start

    if tool == "rsattle":
        (folder / "src/lib.rs").write_text(program)
        call(*check, "accept")
    hidden, stopped, _ = judge(program)
    assert (hidden, stopped) == ("passes", "accepted"), f"{task}: the finished program: {hidden}, {stopped}"

    # Proofs become comments while the generator works, so that it changes only code that runs.
    blocks = []
    code = cut(program, PROOF_BLOCKS, lambda block: blocks.append(block) or f"/*@{len(blocks) - 1}@*/")
    (folder / "code.rs").write_text(code)
    mutants = folder / "mutants"
    shutil.rmtree(mutants, ignore_errors=True)
    generator = str(clone / "oracle/mutate.py")
    made = call(
        sys.executable,
        generator,
        "--lang",
        "rust",
        "--file",
        "code.rs",
        "--out",
        "mutants",
        "--seed",
        SEED,
        "--max",
        AT_MOST,
    )
    assert made.returncode == 0, made.stderr
    rows = []
    for mutant in sorted(mutants.glob("m*")):
        change = json.loads((mutant / "mutant.json").read_text())
        text = re.sub(r"/\*@(\d+)@\*/", lambda found: blocks[int(found[1])], (mutant / "code.rs").read_text())
        hidden, stopped, seconds = judge(text)
        rows.append(
            {
                "example": example,
                "before": change["before"].strip(),
                "after": change["after"].strip(),
                "hidden_tests": hidden,
                tool: stopped,
                "seconds": round(seconds, 2),
            }
        )
    return rows


def main():
    clone, tool = Path(sys.argv[1]).resolve(), sys.argv[2]
    shutil.rmtree(WORK / "oracle", ignore_errors=True)
    shutil.copytree(clone / "oracle", WORK / "oracle")
    subprocess.run([sys.executable, "gen_vectors.py"], cwd=WORK / "oracle", check=True, capture_output=True)
    build_gate()
    # Kani needs a length for every list, so it has no harness for the amounts.
    tasks = [task for task in TASKS if tool == "rsattle" or (HERE / f"kani/{TASKS[task]}.rs").exists()]
    with ThreadPoolExecutor() as pool:
        results = list(pool.map(lambda task: measure(clone, tool, task), tasks))
    for rows in results:
        wrong = [row for row in rows if row["hidden_tests"] == "fails"]
        harmless = [row for row in rows if row["hidden_tests"] == "passes"]
        seconds = [row["seconds"] for row in rows if row[tool]]
        print(
            f"{rows[0]['example']}: {sum(row[tool] == 'stopped' for row in wrong)} of {len(wrong)} wrong programs stopped, "
            f"{sum(row[tool] == 'stopped' for row in harmless)} of {len(harmless)} harmless changes stopped, "
            f"{len(rows) - len(wrong) - len(harmless)} do not compile; "
            f"one check {statistics.median(seconds):.1f} s, at most {max(seconds):.1f} s"
        )
    lines = ",\n".join(json.dumps(row, ensure_ascii=False) for rows in results for row in rows)
    (HERE / f"results/{tool}.json").write_text(f"[\n{lines}\n]\n")


main()
