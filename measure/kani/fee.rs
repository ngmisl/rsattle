// kani measure/kani/fee.rs: does not finish within 5 minutes
pub fn fee(amount: u64, bps: u16) -> Option<u64> {
    if bps > 10_000 {
        return None;
    }
    Some((u128::from(amount) * u128::from(bps) / 10_000) as u64)
}
#[cfg(kani)]
#[kani::proof]
fn never_more_than_the_amount() {
    let (amount, bps): (u64, u16) = (kani::any(), kani::any());
    if let Some(fee) = fee(amount, bps) {
        assert!(fee <= amount);
    }
}
