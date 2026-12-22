# Writing proofs with `rsattle`

Every Rust block here is proven by the gate itself, so you can copy it.

- [Where things go](#where-things-go)
- [Notation](#notation)
- [Patterns](#patterns): a list in a loop, a new list, multiplication, bits, a type with a rule, known answers
- [What a message means](#what-a-message-means)
- [What the prover knows about the standard library](#what-the-prover-knows-about-the-standard-library)

## Where things go

You may know Verus. The logic is the same, the place is different:

| In Verus | Here |
|---|---|
| `fn f(x: u64) -> (r: u64) ensures … { … }` inside `verus! { … }` | `#[contract(r => ensures …)]` on an ordinary `fn f(x: u64) -> u64 { … }` |
| `while … invariant … decreases … { … }` | `#[contract(invariant …, decreases …)] while … { … }` |
| `for x in it: list invariant … { … }` | `#[contract(it => invariant …)] for x in list { … }` |
| `spec fn` that contracts use | `spec! { pub open spec fn … }`: shown to the owner in `CONTRACTS.md` |
| `proof fn`, and `spec fn` that only proofs use | `lemmas! { … }`: not on the page |
| `proof { … }`, `assert(…)` | `proof! { … }` |
| `verus! { struct … }`, `impl`, `const` | `#[contract]` on the item. A method needs it on its `impl` too |
| `assume`, `admit`, `external_body`, `assume_specification` | refused |

## Notation

| | |
|---|---|
| `list@` | a slice, `Vec`, array or string as a mathematical sequence `Seq<T>` |
| `list@[i]`, `list@.len()`, `s.take(n)`, `s.skip(n)`, `s + t`, `s.push(x)`, `s.update(i, x)`, `s.drop_last()`, `seq![1, 2]` | on sequences. `i` and `n` are `int`: write `i as int` for a `usize` |
| `old(x)`, `final(x)` | a `&mut` argument before and after the call |
| `r is Some`, `r matches Some(x) ==> x > 0` | the case, and the case with its content |
| `P ==> Q`, `P <==> Q`, `&&&` | if, exactly if, and an `&&` that starts a line |
| `forall\|i: int\| 0 <= i < n ==> …`, `exists\|i: int\| 0 <= i < n && …` | for every, there is |
| `int`, `nat` | whole numbers without limits. `a + b` in a contract is exact, `(a + b) as u64` goes back |

## Patterns

### A list in a loop

Define the meaning by recursion, then say in the invariant what holds for the first `it.index()` entries. The prover needs two hints: that one more entry is the old start plus that entry, and that the start of full length is the whole list.

```rust
use rsattle::prelude::*;

spec! {
    /// The exact total of a list. The empty list totals 0.
    pub open spec fn total(amounts: Seq<u64>) -> nat
        decreases amounts.len(),
    {
        if amounts.len() == 0 { 0 } else { total(amounts.drop_last()) + amounts.last() as nat }
    }
}

lemmas! {
    /// The start of a list never totals more than the whole list.
    proof fn total_of_start(amounts: Seq<u64>, n: int)
        requires 0 <= n <= amounts.len(),
        ensures total(amounts.take(n)) <= total(amounts),
        decreases amounts.len() - n,
    {
        if n < amounts.len() {
            assert(amounts.take(n + 1).drop_last() == amounts.take(n));
            total_of_start(amounts, n + 1);
        } else {
            assert(amounts.take(n) == amounts);
        }
    }
}

/// The total of `amounts`, or `None` if it does not fit in a `u64`.
#[contract(r => ensures r == if total(amounts@) <= u64::MAX { Some(total(amounts@) as u64) } else { None })]
pub fn sum(amounts: &[u64]) -> Option<u64> {
    let mut sum = 0u64;
    #[contract(it => invariant sum == total(amounts@.take(it.index())))]
    for &amount in amounts {
        proof! {
            assert(amounts@.take(it.index() + 1).drop_last() == amounts@.take(it.index()));
            total_of_start(amounts@, it.index() + 1);
        }
        sum = sum.checked_add(amount)?;
    }
    proof! { assert(amounts@.take(amounts@.len() as int) == amounts@); }
    Some(sum)
}
```

The lemma is there for the `None` case: if a start is already too large, so is the whole list.

If the contract is about the first `n` entries, define the meaning over `n` instead. Then the loop needs no hint at all:

```rust
spec! {
    /// The exact total of the first `n` entries.
    pub open spec fn total_of_first(n: int, amounts: Seq<u64>) -> int
        decreases n,
    {
        if n <= 0 { 0 } else { total_of_first(n - 1, amounts) + amounts[n - 1] }
    }
}

/// How many entries from the front fit into `limit`. Stops at the first one that does not.
#[contract(count =>
    ensures
        count <= amounts@.len(),
        total_of_first(count as int, amounts@) <= limit,
        count < amounts@.len() ==> total_of_first(count + 1, amounts@) > limit,
)]
pub fn fitting(amounts: &[u64], limit: u64) -> usize {
    let mut left = limit;
    #[contract(it => invariant left == limit - total_of_first(it.index(), amounts@))]
    for (i, &amount) in amounts.iter().enumerate() {
        if amount > left {
            return i;
        }
        left -= amount;
    }
    amounts.len()
}
```

### A new list

```rust
/// Every amount, cut off at `cap`.
#[contract(r => ensures r@ == amounts@.map_values(|a: u64| if a < cap { a } else { cap }))]
pub fn capped(amounts: &[u64], cap: u64) -> Vec<u64> {
    let mut out = Vec::new();
    #[contract(it => invariant out@ == amounts@.take(it.index()).map_values(|a: u64| if a < cap { a } else { cap }))]
    for &amount in amounts {
        out.push(amount.min(cap));
        proof! { assert(amounts@.take(it.index() + 1).drop_last() == amounts@.take(it.index())); }
    }
    out
}
```

### Multiplication and division

The prover does not try facts about products by itself. State the one that you need, with `by (nonlinear_arith)` and everything it depends on after `requires`.

```rust
/// The fee on `amount`, rounded down, or `None` if the rate is above 100% (10,000 basis points).
#[contract(r => ensures r == if bps <= 10_000 { Some((amount * bps / 10_000) as u64) } else { None })]
pub fn fee(amount: u64, bps: u16) -> Option<u64> {
    if bps > 10_000 {
        return None;
    }
    proof! { assert(amount * bps <= amount * 10_000) by (nonlinear_arith) requires bps <= 10_000; }
    Some((u128::from(amount) * u128::from(bps) / 10_000) as u64)
}
```

Ready-made lemmas are in `vstd::arithmetic`. Import them where only proofs see them: `lemmas! { use vstd::arithmetic::div_mod::lemma_mod_bound; }`.

### Bits

`&`, `|`, `^`, `<<` and `>>` mean nothing to the prover until you connect them to arithmetic with `by (bit_vector)`. That works on fixed-size integers, not on `int`.

```rust
/// The lowest three bits, and the rest.
#[contract(r => ensures r.0 == n % 8, r.1 == n / 8)]
pub fn split(n: u32) -> (u32, u32) {
    proof! { assert(n & 7 == n % 8 && n >> 3 == n / 8) by (bit_vector); }
    (n & 7, n >> 3)
}
```

### A type with a rule

Keep the fields private and state the rule as a `type_invariant`. From then on every method has to keep it, and may rely on it after `use_type_invariant`. Callers never have to check anything.

```rust
/// A percentage: never above 100.
#[contract]
#[derive(Debug, Clone, Copy)]
pub struct Percent(u8);

spec! {
    impl Percent {
        /// `percent@` is the number.
        pub closed spec fn view(&self) -> int {
            self.0 as int
        }

        #[verifier::type_invariant]
        spec fn at_most_100(&self) -> bool {
            self.0 <= 100
        }
    }
}

#[contract]
impl Percent {
    /// `None` above 100.
    #[contract(r => ensures match r { Some(p) => p@ == n, None => n > 100 })]
    pub fn new(n: u8) -> Option<Self> {
        if n <= 100 { Some(Self(n)) } else { None }
    }

    /// What is left to 100.
    #[contract(r => ensures r@ == 100 - self@)]
    #[must_use]
    pub fn rest(self) -> Self {
        proof! { use_type_invariant(&self); }
        Self(100 - self.0)
    }
}
```

In a `&mut self` method, write `use_type_invariant(&*self)`. Two things need another shape than usual, because the prover checks the rule after every single change to a field:

- **Changing a `Vec` field in several steps.** Do it in a private function that takes the field as `&mut Vec<T>` and has `no_unwind` at the end of its contract.
- **Growing a `Vec` field** (`push`, `insert`), which can fail halfway. Take `self` by value, change the `Vec`, and build a new `Self`.

`examples/ledger` in the `rsattle` repository shows both: accounts whose total no transfer can change.

### Known answers

A definition can be wrong too. Check it against an example that you know:

```rust
lemmas! {
    proof fn known_totals() {
        assert(total(seq![]) == 0) by (compute);
        assert(total(seq![1u64, 2, 3]) == 6) by (compute);
    }
}
```

## What a message means

| Message | What to do |
|---|---|
| `possible arithmetic underflow/overflow` | Either it can really happen: use `checked_*` and return `None`, or a wider type. Or the prover misses a bound: add it to the invariant. |
| `precondition not met: index in bounds for this access` | The same for an index: add `i < list@.len()` to the invariant. |
| `postcondition not satisfied` | Try a concrete input first. If the code is right, `assert` the contract's cases one by one before the `return` until one fails. |
| `invariant not satisfied before loop` | It has to hold for zero steps too. |
| `invariant not satisfied at end of loop body` | One step breaks it, or the prover does not see that it holds: add the `take(it.index() + 1)` hint. |
| A fact from before the loop is "forgotten" | A loop only knows its invariant. Repeat the fact there. |
| `assertion failed` | Split it into smaller steps, or prove it as a lemma. For lists, assert that the two sequences are equal: `assert(a =~= b)`. |
| A recursive definition is not unfolded | `reveal_with_fuel(total, 3)` in `proof!`, or `by (compute)` for fixed values. |
| ``loop must have a `decreases` clause`` | Name a number that shrinks with every step: `decreases high - low`. |
| `could not automatically infer triggers` | Put `#[trigger]` before the term that the prover should look for, such as `#[trigger] list[i]`. |
| `cannot use function … which is ignored` | The function, type or constant has no contract. Add `#[contract]` to it. |
| `… is not supported (note: … assume_specification …)` | The prover knows nothing about this function of the standard library. Write the few lines yourself, or do the work outside the proven part. Do not follow the note: the gate refuses assumptions. |
| ``in `ensures` clause of public function, cannot refer to private …`` | Make the definition or constant `pub`: the contract is public, so its words must be. |
| `matches with && is currently not allowed on the right-hand-side …` | Put parentheses around it: `n > 5 ==> (r matches Some(x) && x == n - 1)`. |
| ``expected `,` `` that points at a whole contract | Often `n as int < 5`: Rust reads the `<` as the start of a type. Write `(n as int) < 5`. |
| `does not currently support slice patterns with ..` | Check `len()` and use indexes. |
| `mutable reference to a field of a datatype with a user-defined type invariant` | See [a type with a rule](#a-type-with-a-rule). |
| `resource limit (rlimit) exceeded` | Too much at once. Move part of the work into a lemma or a smaller function. |

Errors above `NOT REACHED` are about the program text. Fix them first, because nothing has been proven yet.

## What the prover knows about the standard library

Tried one by one with the pinned version:

- **Known, with useful promises**: `checked_*`, `saturating_*`, `wrapping_*`, `min`, `max`, `abs_diff`, integer `from` and `try_from`, `as` casts, `u128`; `Vec` (`push`, `pop`, `insert`, `clone`, `swap`, `extend_from_slice`), slices (`len`, `get`, `first`, `contains`, `sort`), `for` over lists, ranges, `enumerate`, `str::as_bytes`, `str::chars`; `Option` and `Result` (`?`, `copied`, `map`, `unwrap_or`, `ok_or`); `HashMap` and `BTreeMap` (`insert`, `get`); `Box`, `Rc`, `String::push_str`, comparing strings.
- **Accepted, but the prover does not know the result**: floats, `format!`, `iter().any(…)`, `leading_zeros`. Loops over `chunks` and `zip` are accepted too; what they promise was not tried.
- **Refused**: `pow`, `to_vec`, `to_le_bytes` and its relatives, `str::parse`, `println!`, `Mutex`, threads, time, raw pointers, slice patterns with `..`.

More: the [Verus guide](https://verus-lang.github.io/verus/guide/) and the [list of what its library offers](https://verus-lang.github.io/verus/verusdoc/vstd/).
