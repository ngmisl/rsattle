# Contracts of `ledger`

This page is the review: everything the crate promises, without the code or the proofs. `cargo rsattle` passes only if every contract here is proven and this page matches the code. Comments are not checked; contracts and definitions are.

How to read a contract: `ensures` is what the function promises, and the name before `=>` is its result. `x@` is a list as a mathematical sequence. `old(x)` and `final(x)` are before and after the call. `P ==> Q` means "if P, then Q", and `&&&` is an `&&` that starts a line. `int` and `nat` never overflow. `type_invariant` marks a rule that every value of the type keeps.

4 of 4 public functions have a contract.

```rust
/// The balance of each account. Together they never hold more than a `u64` can count.
pub struct Ledger {
    balances: Vec<u64>,
}

/// Why a transfer did not happen.
pub enum TransferError {
    UnknownAccount,
    Overdraft,
}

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

impl Ledger {
    /// A ledger with one account, which holds everything.
    #[contract(ledger => ensures ledger@ == seq![supply], total(ledger@) == supply)]
    pub fn new(supply: u64) -> Self;

    /// Adds an empty account, with the next number.
    #[contract(ledger => ensures ledger@ == self@.push(0), total(ledger@) == total(self@))]
    pub fn with_account(self) -> Self;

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
    pub fn transfer(&mut self, from: usize, to: usize, amount: u64) -> Result<(), TransferError>;

    /// The balance of an account, or `None` if there is no such account.
    #[contract(r => ensures r == if account < self@.len() { Some(self@[account as int]) } else { None })]
    pub fn balance(&self, account: usize) -> Option<u64>;
}
```
