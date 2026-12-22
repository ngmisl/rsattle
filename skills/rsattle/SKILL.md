---
name: rsattle
description: Decide whether Rust code needs machine-checked proofs, a lighter tool or just tests, and write the proofs with the `rsattle` crate (`#[contract]`, `cargo rsattle`, `CONTRACTS.md`). Use it when Rust code has to be right for every input - money and balances, limits, parsers of untrusted bytes, encodings, indexes, state machines, "must never panic, overflow or lose a cent" - and whenever someone mentions proofs, formal verification, contracts, invariants, Verus, Kani, Rattle or rsattle, even if they only ask whether it is worth it, because the usual answer is a lighter tool. Also use it before editing a crate that contains `#[contract]` or a `CONTRACTS.md`. Not for glue code (HTTP, CLI, UI, config, database), prototypes or floating-point maths - write ordinary tests there.
license: MIT + NO CLAUDE License (MITNC-1.0), see LICENSE
---

# rsattle

`rsattle` proves that Rust code keeps its promises for every input. `#[contract(…)]` states a promise, `cargo rsattle` proves it (the prover is Verus), and `CONTRACTS.md` lists all promises on one page for the owner to review. An ordinary build ignores all of it.

Proofs are strong and they cost: expect about 2 lines of contract and proof per line of code, and several attempts until the prover agrees. So the first step is to decide.

## 1. Decide before you add anything

Start at the top and stop at the first line that fits.

1. **A type can rule the mistake out.** An enum instead of two flags, a checked newtype, `Option` instead of a magic value. Then no proof is needed.
2. **A wrong result is cheap to notice and fix, or the work is mostly talking to something else**: HTTP, CLI, UI, config, database, async, a prototype. Write ordinary tests, with `proptest` for the tricky function. This is most code.
3. **It has to be right for every input, and every input has a small, fixed size**: bit tricks, integer conversions, one header. Use Kani. It checks the code as it is, for all inputs, and you write a short harness and no proof. If it does not finish within a few minutes, which happens with 64-bit multiplication and division, go on to line 4.
4. **It has to be right for every input, and inputs have any length or a value lives through many calls**: totals over lists, ledgers, parsers, indexes, state machines. Use `rsattle`, if all of these hold too:
   - The core is plain calculation on integers, lists and types you control.
   - You can name the mistake that would be expensive.
   - The promise is simpler to state than the code, and somebody will read it.

Tell the user which line you picked and why, in a sentence or two, before you write code. If they asked for `rsattle` but an earlier line fits, say so and offer the lighter way. If they still want it, do it.

**It is overkill when** the contract would repeat the code (`r == width * height`), the rules change every week, nobody will read `CONTRACTS.md`, or the goal is "better quality" and not a named mistake. For plain bug-catching, tests do as well: on three small cores, LLM-written tests stopped 87 of 87 sampled bugs. What proofs add is *every* input, and an owner who can review promises and not code.

**It cannot help with** floating-point results (convert money to integers first), speed, timing attacks, running out of memory or stack, a guarantee that the code finishes, threads and locks, raw pointers, C libraries, or code that leans on other crates. For unsafe or concurrent code, use Verus directly, Miri or loom.

**Most real code is a mix, so split it.** Move the decision into a function that takes plain values and returns plain values, prove that, and keep everything that talks to the world outside, with ordinary tests. Do not stretch proofs over the outside.

## 2. Write the promise first

Take it from the requirement, not from the code: a contract that is derived from the code also promises its bugs.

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

This belongs in line 4: the list has any length, off-by-one mistakes are easy to make and hard to see, and the promise is simpler than the search.

- **Cover every case**: which result, which error when, and that nothing changed if it failed. A contract that only speaks about `Some` is also kept by a function that always returns `None`.
- **Define words in `spec!`** in the simplest way, not in the way the code works. Numbers in contracts never overflow, so `a * b <= u64::MAX` means what it says.
- **Public functions take any input.** Return `Option` or `Result`, or promise `condition ==> result` as above. The gate refuses `requires` on them, because callers in ordinary Rust are not checked.
- **Say it in plain words too**, in the doc comment. The owner reads both, and the prover does not check comments.
- **Keep a few ordinary tests with known answers** from the outside, such as official test vectors. The code is proven to match your definition, so these tests check the definition.

`cargo rsattle accept` writes `CONTRACTS.md`. If the promise is not obvious, show it to the user now, before you spend time on the proof.

## 3. Write code that the prover can follow

Integers, slices, `Vec`, arrays, `Option`, `Result`, your own structs and enums, `for` and `while`, `checked_*`. Prefer a loop to an iterator chain: the prover does not know what a closure computes. Every function that proven code calls needs a contract too. `#[contract]` alone is enough if you only need "never panics".

A loop needs an invariant: what is true after `i` steps. Inside the loop the prover knows only that, so repeat every earlier fact that you need.

Read `references/writing-proofs.md` before the first loop or the first type with a rule. It has a proven example for each pattern, and what to do for each message of the prover. If the project has no `rsattle` yet, `references/setup.md` has the steps.

## 4. Prove it

Run `cargo rsattle`. If a goal is open, one of three things is wrong:

- **The code.** Try a concrete input against the contract before you touch the proof. This is the case that you are here for.
- **The proof.** The prover needs a step: an `assert`, a lemma, a stronger invariant.
- **The contract.** For some input, no code can keep the promise. Then stop: a new promise is the owner's decision, not yours, and "get it green" is not a yes to one. That also holds for promising the same for fewer inputs, for example by returning `None` more often, because callers rely on it. Leave the code, the contract and `CONTRACTS.md` as they are. Report the input, and one or two new promises to choose from, each as a diff that you tried on a copy. The gate stays red until the owner has chosen, and that is the right result.

If the same goal is still open after about ten serious attempts, stop and report it. An open goal is an honest result.

If it says `contracts: CHANGED` and nobody asked for a new promise, undo the change in the code. Run `accept` for a contract that is new, or for a change that the user has agreed to, never to make the message go away.

## 5. Report

- The last lines of `cargo rsattle` as they are: how many proofs are done and how many are open.
- What is promised, in one or two plain sentences, and what the page lists under "Not proven".
- Every contract that changed, before and after.
- That the owner should read `CONTRACTS.md`: a proof shows that the code keeps the promise, not that it is the right promise. Say "proven to keep its contract", never "bug-free".
