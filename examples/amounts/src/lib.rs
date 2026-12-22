//! T2: Wallet amount arithmetic. Spec: the owner spec T2-amounts.md.

use rsattle::prelude::*;

/// The largest valid amount: 21 million BTC, in satoshis.
#[contract]
pub const MAX_MONEY: u64 = 2_100_000_000_000_000;

/// Why [`fee`] has no answer.
#[contract]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeeError {
    InvalidAmount,
    Overspend,
}

spec! {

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

}

lemmas! {

/// A list's total is at least the total of any of its prefixes.
proof fn total_of_prefix(amounts: Seq<u64>, n: int)
    requires 0 <= n <= amounts.len(),
    ensures total(amounts.take(n)) <= total(amounts),
    decreases amounts.len() - n,
{
    if n < amounts.len() {
        assert(amounts.take(n + 1).drop_last() == amounts.take(n));
        total_of_prefix(amounts, n + 1);
    } else {
        assert(amounts.take(n) == amounts);
    }
}

}

#[contract(r =>
    ensures r == (amount <= MAX_MONEY),
)]
fn is_valid(amount: u64) -> bool {
    amount <= MAX_MONEY
}

/// The total of `amounts`, or `None` when an amount is invalid or the total exceeds `MAX_MONEY`.
#[contract(r =>
    ensures
        summable(amounts@) ==> r == Some(total(amounts@) as u64),
        !summable(amounts@) ==> r is None,
)]
pub fn sum(amounts: &[u64]) -> Option<u64> {
    let mut total: u64 = 0;
    #[contract(it =>
        invariant
            total == crate::total(amounts@.take(it.index())),
            total <= MAX_MONEY,
            forall|i: int| 0 <= i < it.index() ==> amounts@[i] <= MAX_MONEY,
    )]
    for &amount in amounts {
        if !is_valid(amount) {
            return None;
        }
        proof! {
            assert(amounts@.take(it.index() + 1).drop_last() == amounts@.take(it.index()));
            total_of_prefix(amounts@, it.index() + 1);
        }
        total += amount;
        if total > MAX_MONEY {
            return None;
        }
    }
    proof! { assert(amounts@.take(amounts@.len() as int) == amounts@); }
    Some(total)
}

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
pub fn fee(inputs: &[u64], outputs: &[u64]) -> Result<u64, FeeError> {
    let (Some(total_in), Some(total_out)) = (sum(inputs), sum(outputs)) else {
        return Err(FeeError::InvalidAmount);
    };
    total_in.checked_sub(total_out).ok_or(FeeError::Overspend)
}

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
pub fn transfer(from: u64, to: u64, amount: u64) -> Option<(u64, u64)> {
    if amount > from || !is_valid(from) || !is_valid(to) || !is_valid(amount) {
        return None;
    }
    let new_to = to + amount;
    if new_to > MAX_MONEY {
        return None;
    }
    Some((from - amount, new_to))
}
