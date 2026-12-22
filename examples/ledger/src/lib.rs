//! A ledger whose total no transfer can change, proven for any number of accounts and transfers.
//!
//! Shows a rule about a type: every method may rely on it, and every method has to keep it.

use rsattle::prelude::*;

/// The balance of each account. Together they never hold more than a `u64` can count.
#[contract]
#[derive(Debug)]
pub struct Ledger {
    balances: Vec<u64>,
}

/// Why a transfer did not happen.
#[contract]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferError {
    UnknownAccount,
    Overdraft,
}

spec! {
    /// The exact total of a list. The empty list totals 0.
    pub open spec fn total(balances: Seq<u64>) -> nat
        decreases balances.len(),
    {
        if balances.len() == 0 { 0 } else { total(balances.drop_last()) + balances.last() as nat }
    }

    /// The balances after `amount` left one account and then reached the other.
    pub open spec fn moved(balances: Seq<u64>, from: int, to: int, amount: u64) -> Seq<u64> {
        let sent = balances.update(from, (balances[from] - amount) as u64);
        sent.update(to, (sent[to] + amount) as u64)
    }

    impl Ledger {
        /// `ledger@` is the list of its balances.
        pub closed spec fn view(&self) -> Seq<u64> {
            self.balances@
        }

        #[verifier::type_invariant]
        spec fn is_countable(&self) -> bool {
            total(self.balances@) <= u64::MAX
        }
    }
}

lemmas! {
    /// Changing one balance changes the total by as much.
    proof fn total_of_update(balances: Seq<u64>, i: int, new: u64)
        requires 0 <= i < balances.len(),
        ensures total(balances.update(i, new)) == total(balances) - balances[i] + new,
        decreases balances.len(),
    {
        let updated = balances.update(i, new);
        if i == balances.len() - 1 {
            assert(updated.drop_last() == balances.drop_last());
        } else {
            assert(updated.drop_last() == balances.drop_last().update(i, new));
            total_of_update(balances.drop_last(), i, new);
        }
    }
}

#[contract]
impl Ledger {
    /// A ledger with one account, which holds everything.
    #[contract(ledger => ensures ledger@ == seq![supply], total(ledger@) == supply)]
    pub fn new(supply: u64) -> Self {
        proof! { reveal_with_fuel(total, 2); }
        Self {
            balances: vec![supply],
        }
    }

    /// Adds an empty account, with the next number.
    #[contract(ledger => ensures ledger@ == self@.push(0), total(ledger@) == total(self@))]
    #[must_use]
    pub fn with_account(self) -> Self {
        proof! {
            use_type_invariant(&self);
            assert(self@.push(0).drop_last() == self@);
        }
        let mut balances = self.balances;
        balances.push(0);
        Self { balances }
    }

    /// Moves `amount` from one account to another, or changes nothing and says why.
    #[contract(r =>
        ensures
            total(final(self)@) == total(old(self)@),
            final(self)@ == if r is Ok { moved(old(self)@, from as int, to as int, amount) } else { old(self)@ },
            r == if from >= old(self)@.len() || to >= old(self)@.len() {
                Err(TransferError::UnknownAccount)
            } else if amount > old(self)@[from as int] {
                Err(TransferError::Overdraft)
            } else {
                Ok(())
            },
    )]
    pub fn transfer(&mut self, from: usize, to: usize, amount: u64) -> Result<(), TransferError> {
        proof! { use_type_invariant(&*self); }
        if from >= self.balances.len() || to >= self.balances.len() {
            return Err(TransferError::UnknownAccount);
        }
        if amount > self.balances[from] {
            return Err(TransferError::Overdraft);
        }
        shift(&mut self.balances, from, to, amount);
        Ok(())
    }

    /// The balance of an account, or `None` if there is no such account.
    #[contract(r => ensures r == if account < self@.len() { Some(self@[account as int]) } else { None })]
    pub fn balance(&self, account: usize) -> Option<u64> {
        if account < self.balances.len() {
            Some(self.balances[account])
        } else {
            None
        }
    }
}

/// The two halves of a transfer.
///
/// A separate function, because the prover checks the rule of [`Ledger`] after each change to one of
/// its fields, and it does not see that turning a `Vec` into a slice cannot panic halfway.
#[contract(
    requires
        from < old(balances)@.len(),
        to < old(balances)@.len(),
        amount <= old(balances)@[from as int],
        total(old(balances)@) <= u64::MAX,
    ensures
        final(balances)@ == moved(old(balances)@, from as int, to as int, amount),
        total(final(balances)@) == total(old(balances)@),
    no_unwind
)]
#[expect(clippy::ptr_arg, reason = "see above")]
fn shift(balances: &mut Vec<u64>, from: usize, to: usize, amount: u64) {
    proof! {
        let sent = balances@.update(from as int, (balances@[from as int] - amount) as u64);
        total_of_update(balances@, from as int, sent[from as int]);
        // One balance is never more than the total, so there is room for `amount` on top of it.
        total_of_update(sent, to as int, 0);
        total_of_update(sent, to as int, (sent[to as int] + amount) as u64);
    }
    balances[from] -= amount;
    balances[to] += amount;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_money() {
        let mut ledger = Ledger::new(100).with_account();
        assert_eq!(ledger.transfer(0, 1, 30), Ok(()));
        assert_eq!(ledger.transfer(1, 0, 31), Err(TransferError::Overdraft));
        assert_eq!(ledger.transfer(0, 2, 1), Err(TransferError::UnknownAccount));
        assert_eq!(ledger.transfer(1, 1, 30), Ok(()));
        assert_eq!(
            (ledger.balance(0), ledger.balance(1), ledger.balance(2)),
            (Some(70), Some(30), None)
        );
    }
}
