"""Times the examples against the plain Rust versions of the same three tasks.

    python3 measure/speed.py ../rattle-llm-advantage

Prints nanoseconds per call, three rounds. Run it on an idle machine.
"""

import subprocess
import sys

from common import HERE, ROOT, TASKS, fresh, plain_rust

# All versions are modules of the same crate, so that the compiler can inline each of them.
modules = {"main": (HERE / "speed.rs").read_text()}
for task, example in TASKS.items():
    modules[f"plain_{example}"] = plain_rust(sys.argv[1], task)
    modules[f"proven_{example}"] = (ROOT / f"examples/{example}/src/lib.rs").read_text()
manifest = f'[dependencies]\nrsattle = {{ path = "{ROOT}" }}\n[profile.release]\ncodegen-units = 1\n[lints.rust]\nunexpected_cfgs = {{ level = "allow" }}\n'
subprocess.run(["cargo", "run", "--release", "--quiet"], cwd=fresh("speed", manifest, **modules), check=True)
