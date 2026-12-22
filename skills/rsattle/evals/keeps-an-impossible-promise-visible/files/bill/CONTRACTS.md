# Contracts of `bill`

This page is the review: everything the crate promises, without the code or the proofs. `cargo rsattle` passes only if every contract here is proven and this page matches the code. Comments are not checked; contracts and definitions are.

How to read a contract: `ensures` is what the function promises, and the name before `=>` is its result. `x@` is a list as a mathematical sequence. `old(x)` and `final(x)` are before and after the call. `P ==> Q` means "if P, then Q", and `&&&` is an `&&` that starts a line. `int` and `nat` never overflow. `type_invariant` marks a rule that every value of the type keeps.

1 of 1 public functions have a contract.

```rust
/// The exact total of a list. The empty list totals 0.
pub open spec fn total(parts: Seq<u64>) -> nat
    decreases parts.len(),
{
    if parts.len() == 0 { 0 } else { total(parts.drop_last()) + parts.last() as nat }
}

/// Splits `bill` cents between `people`. The parts add up to the bill, nobody pays more than one
/// cent more than anybody else, and everybody pays at least one cent.
///
/// `None` if there are no people.
#[contract(r =>
    ensures
        r is Some <==> people > 0,
        r matches Some(parts) ==> {
            &&& parts@.len() == people
            &&& total(parts@) == bill
            &&& forall|i: int, j: int| 0 <= i < people && 0 <= j < people ==> parts@[i] <= parts@[j] + 1
            &&& forall|i: int| 0 <= i < people ==> parts@[i] >= 1
        },
)]
pub fn split_bill(bill: u64, people: u32) -> Option<Vec<u64>>;
```
