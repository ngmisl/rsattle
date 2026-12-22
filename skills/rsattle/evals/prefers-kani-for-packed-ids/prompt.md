---
tags: [skill-creator]
max_turns: 60
timeout_seconds: 1800
allowed_tools: [Read, Glob, Grep, Skill, Write, Edit, Bash]
---

`ids/` packs our record ids into one u64 for the database. If pack and unpack ever disagree, for even one id, customers see each other's records. So I need to be certain about all of them, not just the ones in the tests. The source of the rsattle crate is in `rsattle/` if that helps. Fix what you find and write a short REPORT.md.

Input files: ids/
