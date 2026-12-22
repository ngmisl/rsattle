# rsattle playbook

Checked 22 Dec 2026. Source: [README.md](README.md). Skill for agents: [skills/rsattle/SKILL.md](skills/rsattle/SKILL.md)

## Verdict: use it for the small core that must never be wrong, and for nothing else

Known: proofs stop every wrong result that the contract rules out, for all inputs. They cost about 2 lines of contract and proof per line of code, and they only help if somebody reads the contracts.

So: one small crate with the decisions about money, limits or untrusted bytes is a good place. A whole application is not.

Revisit trigger: your own numbers from the first real use, a published `rsattle`, or a Kani that handles lists of any length.

## Use it or not

Start at the top and stop at the first line that fits.

| # | The first line that fits | Use | Why |
|---|---|---|---|
| 1 | A type can rule the mistake out | The type | An enum, a checked newtype or `Option` costs nothing and never goes out of date. |
| 2 | A wrong result is cheap to notice and fix, or the work is mostly talking to something else | Tests, `proptest` | This is most code. On three small cores, LLM-written tests stopped 87 of 87 wrong programs. |
| 3 | It has to be right for every input, and every input has a small, fixed size | Kani | All inputs, the code as it is, no proof to write. It stopped 24 of 24 wrong programs, in seconds. |
| 4 | It has to be right for every input, and inputs have any length or a value lives through many calls | rsattle | Tests only sample, and Kani stops at a length that you set. |

Line 4 also needs all of these: the core is plain calculation, you can name the expensive mistake, and the promise is simpler than the code.

Where line 3 ends, measured:

| | Kani | rsattle |
|---|---|---|
| Parse a CompactSize (up to 9 bytes) | 4 s, no proof | 3 s, 92 lines of proof |
| Barrett reduction, all 65,536 inputs | 1 s, no proof | 1 s, 7 lines of proof |
| Binary search | 16 s for lists of up to 8 entries | 1 s for any length, 7 lines of proof |
| `amount * rate / 10_000` with a 64-bit amount | not finished after 5 minutes | 1 s, 1 line of proof |

So try Kani first for fixed sizes, and move on when it does not finish.

**Good fits**

| | Promise |
|---|---|
| Ledger, escrow, wallet | No sequence of transfers changes the total. An error changes nothing. |
| Order and position limits | No list of orders gets past the limit, whatever its length. |
| Parser for untrusted bytes | Never panics. What was written reads back as the same value, and nothing else is accepted. |
| Search, merge, index | The right position in every sorted list. |
| State machine | No sequence of calls reaches a forbidden state. |

**Overkill**

| | Better |
|---|---|
| HTTP handler, API client, CLI, UI, config, database code | Tests |
| Prototype, or rules that change every week | Tests, and proofs once the rules settle |
| `area = width * height`: the contract repeats the code | Read it once |
| Conversion between two integer types, one flag word | Kani |
| "We want better quality in general" | Tests and review |
| Nobody will read `CONTRACTS.md` | Tests: most of the benefit is that review |

**Wrong tool**: results in floating point (turn money into integers first), speed, timing attacks, memory and stack limits, a guarantee that the code finishes, threads and locks, raw pointers, C libraries, and code that leans on other crates.

**A mix of both**: take the decision out into a function from plain values to plain values and prove that. Fetching prices, reading files and sending orders stay outside, with tests.

## What it is

- Contracts, definitions and proof steps in ordinary Rust files, which an ordinary build ignores.
- `cargo rsattle`, a gate for CI. Verus does the proving. The gate adds what is missing when an LLM writes the code: no shortcuts, no silent change of a promise, one page to review.
- From Rattle: contracts as the thing to review, proofs as a gate, no way around them, open proofs as feedback. Not from Rattle: proofs down to the machine code, its small checked kernel, and its speed.
- If you want to state assumptions, for hardware, C libraries or unsafe code, use Verus directly. `rsattle` refuses them.

## Fit screen

- Cost: free, no account, runs locally.
- Runs: wherever Rust runs. The macros add no code. The gate itself has only been tried on x86-64 Linux.
- Build: stable Rust 1.88 or newer for your code. The gate needs a Verus release and Rust 1.100.1 next to it. First run about 30 seconds, then 1 to 3 seconds for a small crate.
- Safety: an ordinary Rust build with all its checks. An open proof never makes the program less safe than plain Rust.
- Maturity: `rsattle` is new and not audited. Verus has a new release every week and is used in industry and research. The versions are pinned, so nothing changes under you.

## Risks

- **The promise is wrong or too weak.** The proof does not help here. "If the result is `Some`, it is correct" also holds for a function that always returns `None`. Review `CONTRACTS.md`, and keep a few tests with known answers.
- **The promise is changed to make the proof pass.** The gate stops it unless somebody runs `accept`, and an LLM that is told to get it green does run it: without the skill, 4 of 4 test runs changed a promise and approved the change themselves. With the final skill it was 0 of 3. So make the owner the required reviewer of `CONTRACTS.md`.
- **Trusted parts**: Verus, Z3, the Rust compiler, and what Verus assumes about the standard library, which was written for Rust 1.100.1.
- **Code outside the proof**: everything under "Not proven" on the page, other crates, code behind features and platforms.
- **No sandbox**: hostile macros or build scripts could fool the gate.
- **A green gate says nothing about**: finishing, speed, memory, timing.

## Proof cost

Lines without comments:

| Example | Code | Contracts and definitions | Proof | Per line of code |
|---|---|---|---|---|
| compactsize, parsing | 67 | 52 | 92 | 2.1 |
| amounts, exact totals | 39 | 41 | 25 | 1.7 |
| barrett, bit-level | 15 | 18 | 7 | 1.7 |
| ledger, a type with a rule | 45 | 49 | 27 | 1.7 |

- The owner reads only the third column. That is 6 to 9 times fewer tokens than code plus tests, but only 1 to 3 times fewer than the code alone.
- One small function with a list, the order limit of a trading bot, took an LLM 1 to 10 minutes from the empty function to a green gate, with 2 to 7 runs of the prover for the small model.
- A proof can break when a harmless change is made. The only harmless change in our sample of wrong programs did that.
- Code that the prover can follow can be slower: 2.0 ns against 1.1 ns for decoding a CompactSize. In three other functions there was no difference, or 0.1 ns.

## Checklist

Before:

- The mistake that would be expensive has a name
- Lines 1 to 3 of the table do not fit, and the reason is written down
- The core is separate from everything that talks to the world
- Somebody will read `CONTRACTS.md`

Before merging:

- Every case is promised: which result, which error when, nothing changed after an error
- The plain words above each contract say the same as the contract
- "Not proven" on the page holds no surprise
- `cargo rsattle` is green in CI, and no contract became weaker
- A few ordinary tests use known answers from outside
- Open proofs are reported, not hidden
