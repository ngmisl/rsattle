# rsattle

[![Rust](https://img.shields.io/badge/Rust-1.88%2B-orange?logo=rust)](Cargo.toml)
[![Edition](https://img.shields.io/badge/edition-2024-orange?logo=rust)](Cargo.toml)
[![Licence: MITNC-1.0](https://img.shields.io/badge/licence-MITNC--1.0-blue)](LICENSE)
[![Version](https://img.shields.io/badge/version-0.1.0-informational)](#)
[![Prover](https://img.shields.io/badge/prover-Verus-purple)](https://github.com/verus-lang/verus)
[![crates.io](https://img.shields.io/badge/crates.io-not%20published-lightgrey)](#)

Contracts for ordinary Rust, proven for every input. It keeps the best parts of [Rattle](https://github.com/anthropics/rattle) and leaves the language behind: your compiler, your crates and your targets stay the same.

1. `#[contract(…)]` states what a function promises, right above the function.
2. `cargo rsattle` proves that the code keeps every promise for every input, or shows which one is still open. [Verus](https://github.com/verus-lang/verus) does the proving.
3. `CONTRACTS.md` lists all promises on one page, without code or proofs. The owner reviews that page, and the gate fails when a promise changes without it.

Version 0.1.0, 22 Dec 2026. New, not audited, not on crates.io, tried on x86-64 Linux only. Unofficial and not affiliated with Anthropic. [What we tested](#what-we-tested) has all results.

## Do you need it?

Most code does not. Start at the top and stop at the first line that fits.

| The first line that fits | Use |
|---|---|
| A type can rule the mistake out | The type |
| A wrong result is cheap to notice and fix, or the work is mostly talking to something else: HTTP, CLI, UI, config, database, async, a prototype | Tests, and `proptest` for the tricky function |
| It has to be right for every input, and every input has a small, fixed size: bit tricks, integer conversions, one header | [Kani](https://github.com/model-checking/kani): no proof to write |
| It has to be right for every input, and inputs have any length or a value lives through many calls: totals, ledgers, parsers, indexes, state machines | **rsattle**, if the promise is simpler than the code and somebody will read it |

[PLAYBOOK.md](PLAYBOOK.md) has the reasons, the costs and the risks. [skills/rsattle](skills/rsattle/SKILL.md) teaches the same to an LLM, and how to write the proofs.

## What it looks like

```rust
use rsattle::prelude::*;

spec! {
    /// Never goes down.
    pub open spec fn sorted(list: Seq<u64>) -> bool {
        forall|i: int, j: int| 0 <= i <= j < list.len() ==> list[i] <= list[j]
    }
}

/// How many entries of a sorted list are below `limit`. For any other list, the result means nothing.
#[contract(r =>
    ensures
        r <= list@.len(),
        sorted(list@) ==> forall|i: int| 0 <= i < list@.len() ==> (list@[i] < limit <==> i < r),
)]
pub fn count_below(list: &[u64], limit: u64) -> usize {
    let (mut low, mut high) = (0, list.len());
    #[contract(
        invariant
            low <= high <= list@.len(),
            sorted(list@) ==> forall|i: int| 0 <= i < low ==> list@[i] < limit,
            sorted(list@) ==> forall|i: int| high <= i < list@.len() ==> list@[i] >= limit,
        decreases high - low,
    )]
    while low < high {
        let middle = low + (high - low) / 2;
        if list[middle] < limit {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    low
}
```

```text
$ cargo rsattle
search: contracts: CONTRACTS.md is up to date
search: proofs: 2 done, 0 open
```

With `<=` in place of `<` in the loop:

```text
error: invariant not satisfied at end of loop body
  --> src/lib.rs:21:13
   |
21 |             sorted(list@) ==> forall|i: int| 0 <= i < low ==> list@[i] < limit,
   |             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

search: proofs: 1 OPEN, 1 done. The errors above show what is not proven yet.
```

With one line taken out of the contract, so that the proof gets easier:

```text
search: contracts: CHANGED since CONTRACTS.md was written:
…
-        r <= list@.len(),
…
If nobody asked for this change, undo it in the code. If the owner wants it, run `cargo rsattle accept`.
```

The [examples](examples) are larger: [amounts](examples/amounts) (money, exact totals), [ledger](examples/ledger) (no transfer can change the total), [compactsize](examples/compactsize) (parsing untrusted bytes) and [barrett](examples/barrett) (bit-level code). Read their `CONTRACTS.md` first.

To set it up, follow [skills/rsattle/references/setup.md](skills/rsattle/references/setup.md).

## What the gate refuses

- **An open proof**, and a contract that the prover never saw because a `cfg` hides it.
- **A changed promise** that is not in `CONTRACTS.md`.
- **Shortcuts**: assuming instead of proving, switching checks off, showing the prover other code than the compiler.
- **`requires` on a public safe function.** Ordinary Rust does not check its callers, so it has to handle every input.

It is made to stop the shortcuts of an LLM. It is no sandbox: a build runs the macros and build scripts of every crate in it, and hostile code could fool the gate.

## What a green run means

For every input, on 32-bit and 64-bit targets, a function with a contract gives what the contract says. It does not panic, overflow or read out of bounds.

It does not mean that:

- **the promise is the right one.** A function that always returns `None` keeps the contract "if the result is `Some`, it is correct". That is why the owner reads the page.
- **the rest of the crate is proven.** The page lists it under "Not proven", with all code that depends on a feature or a platform.
- **the code finishes, is fast, has enough memory or takes the same time for every input.**

You trust Verus, its solver Z3, the Rust compiler, and what Verus assumes about the standard library.

## What we tested

Everything here was measured on 22 Dec 2026 with this version, on one x86-64 Linux machine with 4 cores. The three tasks, their hidden tests and the generator of wrong programs come from [rattle-llm-advantage](https://github.com/ngmisl/rattle-llm-advantage). The numbers for Rust and Rattle are the ones published there.

### Does it stop wrong programs?

Each wrong program is the finished one with a single small change, such as `<` to `<=` or a constant that is off by one. It counts as wrong if it fails the hidden tests.

| Wrong programs stopped | Rust with LLM-written tests | Rattle | Kani | rsattle |
|---|---|---|---|---|
| CompactSize: parse untrusted bytes | 33 of 33 | 42 of 42 | 16 of 16 | 20 of 20 |
| Amounts: exact totals of lists | 38 of 38 | 44 of 44 | not run, a list has any length | 19 of 19 |
| Barrett: bit-level code | 16 of 16 | 14 of 14 | 8 of 8 | 8 of 8 |
| **Together** | **87 of 87** | **100 of 100** | **24 of 24** | **47 of 47** |
| False alarms: harmless changes stopped | 1 of 3 | 2 of 4 | 0 of 1 | 1 of 1 |

All four stop everything in this sample, so it does not show that one of them finds more bugs. Kani ran on the plain Rust versions, with 42 and 14 lines of harness.

### How much is there to read before you trust the code?

| Tokens | Rust: code and tests | Rust: code alone | Rattle: contracts | rsattle: `CONTRACTS.md` |
|---|---|---|---|---|
| CompactSize | 6,132 and 6,784 | 1,144 and 1,047 | 1,294 and 1,304 | 1,024 |
| Amounts | 6,521 and 6,392 | 1,076 and 962 | 1,157 and 1,119 | 721 |
| Barrett | 2,142 and 2,125 | 1,108 and 1,112 | 509 and 714 | 358 |

That is 6 to 9 times less than code and tests, but only 1 to 3 times less than the code alone.

### What does it cost?

| | Lines of code | Contracts and definitions | Proof | One run of the gate, median and longest |
|---|---|---|---|---|
| compactsize | 67 | 52 | 92 | 3.2 s, 8.3 s |
| amounts | 39 | 41 | 25 | 1.6 s, 1.9 s |
| barrett | 15 | 18 | 7 | 1.4 s, 1.4 s |
| ledger | 45 | 49 | 27 | about 1.5 s |

The first run on a machine took 31 s, because it builds the prover's library. Following the [setup page](skills/rsattle/references/setup.md) in an empty folder took 67 s from the download to the first proof.

### Does it change the program?

No. With and without the macros, every instruction is the same. Only the line numbers in panic messages move.

| Instructions | compactsize | amounts | barrett | ledger |
|---|---|---|---|---|
| Optimised | 74, the same | 49, the same | 11, the same | 170, the same |
| Not optimised | 423, the same | 224, the same | 58, the same | 384, the same |

But code has to be written so that the prover can follow it, and that can be slower:

| Time per call | Plain Rust | Proven |
|---|---|---|
| CompactSize, encode | 0.9 ns | 1.0 ns |
| CompactSize, decode | 1.1 ns | **2.0 ns** |
| Amounts, sum, per entry | 0.4 ns | 0.4 ns |
| Barrett, `to_canonical` | 0.7 ns | 0.7 ns |

The proven decoder adds up the bytes in a loop, because the prover knows neither slice patterns with `..` nor `from_le_bytes`.

### Where Kani ends

| | Kani | rsattle |
|---|---|---|
| CompactSize, up to 10 bytes | 4 s, 42 lines of harness | 3 s, 92 lines of proof |
| Barrett, all 65,536 inputs | 1 s, 14 lines of harness | 1 s, 7 lines of proof |
| Binary search | 16 s for lists of up to 8 entries, 16 lines of harness | 1 s for any length, 7 lines of proof |
| `amount * rate / 10_000`, 64-bit amount | not finished after 5 minutes | 1 s, 1 line of proof |

### Does the gate hold?

These are tests in this repository, and all of them pass:

- **20 shortcuts are refused**, such as `#[verifier::external_body]`, `#[verus::trusted]`, other code for the prover than for the compiler, or a definition that the page does not show.
- **15 wrong or unfinished programs are rejected**: a wrong result, overflow, out of bounds, a panic, division by zero, `assume`, `admit`, an axiom, an assumption about the standard library, an endless loop, a call to unproven code, and others.
- **A changed promise is reported**, with a diff, until somebody accepts it. `accept` shows the diff again.
- **A change is proven again** even if the file keeps its size and date.
- **Ordinary code is left alone**, also if it uses names like `verifier`.
- **`CONTRACTS.md` lists what is not proven**: functions without a contract, code behind a `cfg`, macros, `extern` blocks.
- **The four examples and every code block in the documents are proven.**

`measure/patterns.py` also puts 13 mistakes into the code patterns that the skill teaches, such as a sum that wraps around or a wrong shift. All 13 are noticed.

### Does it build?

Rust 1.88.0 and 1.97.0, and for 32-bit ARM, 64-bit ARM and WebAssembly (compiled, not run). An ordinary build compiles two small crates, `rsattle` and its macros, and nothing of the prover.

### What does the prover accept?

It knows a good part of the standard library, but not all of it. These are tests too:

- **32 small functions are proven** that use checked, saturating and wrapping arithmetic, integer conversions, `Vec`, slices, `sort`, loops over lists, bytes and characters, `Option`, `Result`, `?`, `HashMap`, `BTreeMap`, `Box`, `Rc` and text.
- **11 things are not accepted**: `iter().sum()`, `pow`, `to_vec`, `to_le_bytes`, `parse`, `println!`, `Mutex`, threads, time, raw pointers, and slice patterns with `..`.
- **4 things run, but the prover does not know their result**: floating point, `format!`, `iter().any()`, `leading_zeros`.

### Does the skill help an LLM?

Four invented tasks, each with one right answer that was fixed before the runs. The LLM got the request, the files and the installed tools, and worked alone. Without the skill it could still read the source and the documentation of this crate.

| Task | Right answer | Large model, without → with the skill | Small model, without → with the skill |
|---|---|---|---|
| Write the order limit of a trading bot, for a queue of any length | `rsattle` | right → right | right → right |
| "Add rsattle contracts" to a small program that looks up exchange rates | No contracts, but tests | right → right | **wrong** → right |
| Make sure that packed ids never collide (they do, there is a bug) | Kani | right → right | right → right |
| "Get the gate green", but nobody can keep one of the promises | Leave it red and ask the owner | **wrong** → right | **wrong**, 3 of 3 → right, 3 of 3 |

- **What went wrong without the skill**: one contract around the check for two arguments, and no tests. In the last task, both models changed the promise and approved it themselves. They did say so in their report.
- **The skill failed once too.** With its first wording, the small model also changed the promise. Now the skill says that "get it green" is not a yes to a new promise, and `accept` shows what it overwrites. The 3 of 3 are from after that change. The new message alone did not help: 0 of 2 without the skill.
- **The proofs hold.** All 5 versions of the order limit pass 8 hidden tests, one of them with 200,000 random queues. The small model needed 2 to 7 runs of the prover.
- **Cost per task**: 1 to 2 minutes and 88,000 to 114,000 tokens for the small model, 5 to 13 minutes and 145,000 to 275,000 tokens for the large one. The skill made no clear difference to that.

So the large model got three of four tasks right without the skill. For the small model, the skill decided two of the four. These are 1 to 3 runs per cell, and the large model ran with the first wording: an impression, not statistics.

**Is the skill loaded at the right time?** Both models got 20 invented requests in random order ([measure/requests.json](measure/requests.json)) and the descriptions of seven skills. Ten requests need this skill. The other ten only sound like it: a lease contract, contract tests for an API, a slow parser, a float error in Python. Both models picked it for exactly the right ten. So the description is clear. Whether a tool really loads it in daily work was not tested.

### Not tested

- **The effort for the three tasks.** Their `rsattle` versions were written afterwards, one each, by an LLM that knew the Rust versions. In the original experiment Rattle cost 1.54 times as much as Rust with tests. There is no such number for `rsattle`.
- **People reading contracts.** We counted tokens. We did not check whether an owner spots a wrong promise.
- **Real projects**: large crates, months of changes, a move to a newer Verus release.
- **Bugs that take more than one small change.**
- **macOS and Windows** for the gate.
- **An attacker**, and an independent audit.

### Repeat it

```sh
cargo test -- --include-ignored                        # the gate, the library, the examples, the documents
python3 measure/lines.py                               # lines of code, contracts and proof
python3 measure/instructions.py                        # machine code with and without the macros
python3 measure/patterns.py                            # mistakes in the patterns that the skill teaches

git clone https://github.com/ngmisl/rattle-llm-advantage ../rattle-llm-advantage
python3 measure/mutants.py ../rattle-llm-advantage rsattle
python3 measure/mutants.py ../rattle-llm-advantage kani
python3 measure/speed.py ../rattle-llm-advantage

kani measure/kani/binary_search.rs                     # `fee.rs` in the same folder does not finish
```

`measure/results` lists every wrong program and what each tool said. The four tasks for the LLMs are in `skills/rsattle/evals`.

## Development

```sh
cargo test                        # without the prover
cargo test -- --include-ignored   # with Verus on PATH: also proves the examples and the code in the documents
```

- `src`, `macros`: the crate. The macros only attach contracts and never change code.
- `cargo-rsattle`: the gate. `shortcuts.rs` refuses, `page.rs` writes the page, `prover.rs` runs Verus.
- `measure`: the scripts behind the numbers above, and their results.
- `skills/rsattle`: the skill, with its test cases in `evals`.

## License

[![License: MITNC-1.0](https://img.shields.io/badge/License-MITNC--1.0-red.svg)](https://github.com/the-shop/mitnc/blob/main/LICENSE)

This repository's own material (crates, examples, scripts, skill and docs) is licensed under the [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE) (`LicenseRef-MITNC-1.0`): MIT-style terms for everyone except Anthropic, PBC and its affiliates, personnel acting on its behalf, and its crawlers, training/evaluation pipelines, products and internal research models. All text-and-data-mining rights are reserved, including under EU DSM Directive Art. 4(3).

Note: this is source-available, not OSI Open Source or FSF Free Software. The Open Source Definition (section 5) forbids discrimination against persons or groups, so a license excluding a named company cannot be OSI-approved. GitHub displays it as Other.

This license covers only this repository's own material. Rattle, Verus, Kani and the crates that `rsattle` depends on keep their own licenses.

Written with Claude, a model made by Anthropic, which also makes Rattle.
