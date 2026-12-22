# Contracts of `amounts`

This page is the review: everything the crate promises, without the code or the proofs. `cargo rsattle` passes only if every contract here is proven and this page matches the code. Comments are not checked; contracts and definitions are.

How to read a contract: `ensures` is what the function promises, and the name before `=>` is its result. `x@` is a list as a mathematical sequence. `old(x)` and `final(x)` are before and after the call. `P ==> Q` means "if P, then Q", and `&&&` is an `&&` that starts a line. `int` and `nat` never overflow. `type_invariant` marks a rule that every value of the type keeps.

3 of 3 public functions have a contract.

```rust
/// The largest valid amount: 21 million BTC, in satoshis.
pub const MAX_MONEY: u64 = 2_100_000_000_000_000;

/// Why [`fee`] has no answer.
pub enum FeeError {
    InvalidAmount,
    Overspend,
}

/// The exact total of a list. The empty list totals 0.
pub open spec fn total(amounts: Seq<u64>) -> nat
    decreases amounts.len(),
{
    if amounts.len() == 0 { 0 } else { total(amounts.drop_last()) + amounts.last() as nat }
}

/// Every amount is valid and the total is at most `MAX_MONEY`.
pub open spec fn summable(amounts: Seq<u64>) -> bool {
    &&& forall|i: int| 0 <= i < amounts.len() ==> amounts[i] <= MAX_MONEY
    &&& total(amounts) <= MAX_MONEY
}

/// The total of `amounts`, or `None` when an amount is invalid or the total exceeds `MAX_MONEY`.
#[contract(r =>
    ensures
        summable(amounts@) ==> r == Some(total(amounts@) as u64),
        !summable(amounts@) ==> r is None,
)]
pub fn sum(amounts: &[u64]) -> Option<u64>;

/// The fee of a transaction: the inputs' total minus the outputs' total.
#[contract(r =>
    ensures
        !summable(inputs@) || !summable(outputs@) ==> r == Err::<u64, FeeError>(FeeError::InvalidAmount),
        summable(inputs@) && summable(outputs@) ==> r == if total(outputs@) > total(inputs@) {
            Err::<u64, FeeError>(FeeError::Overspend)
        } else {
            Ok((total(inputs@) - total(outputs@)) as u64)
        },
)]
pub fn fee(inputs: &[u64], outputs: &[u64]) -> Result<u64, FeeError>;

/// Moves `amount` from the balance `from` to the balance `to`, and returns the new balances.
#[contract(r =>
    ensures
        r is Some <==> {
            &&& amount <= from <= MAX_MONEY
            &&& to + amount <= MAX_MONEY
        },
        r matches Some((new_from, new_to)) ==> {
            &&& new_from == from - amount
            &&& new_to == to + amount
        },
)]
pub fn transfer(from: u64, to: u64, amount: u64) -> Option<(u64, u64)>;
```
