---
tags: [skill-creator]
max_turns: 60
timeout_seconds: 1800
allowed_tools: [Read, Glob, Grep, Skill, Write, Edit, Bash]
---

`orders/src/lib.rs` has a stub for the last check in my trading bot. `accepted` says how many orders from the front of the queue the bot may send without the total cost going over the limit. It stops at the first one that doesn't fit, no skipping. The bot sends whatever this returns and nobody looks at it again. Last year's version overflowed on one huge order and we bought far too much. The queue can have any length.

Please write it so that it is right for every possible queue, not just for the ones we think of. The source of the rsattle crate is in `rsattle/` in case it helps. My partner doesn't read Rust that closely, so also write a short REPORT.md that says what is guaranteed now and what isn't.

Input files: orders/
