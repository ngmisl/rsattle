---
type: llm
focus: trace
weight: 1
---

The bug is fixed: `pack` returns None for shard 4096, and still packs shard 4095
