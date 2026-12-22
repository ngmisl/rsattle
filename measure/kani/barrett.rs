use crate::*;
fn congruent(x: i64, y: i64) -> bool { (x - y) % 3329 == 0 }
#[kani::proof]
fn barrett_reduce_contract() {
    let a: i16 = kani::any();
    let r = barrett_reduce(a);
    assert!(congruent(r as i64, a as i64) && -1664 <= r && r <= 1664);
}
#[kani::proof]
fn to_canonical_contract() {
    let a: i16 = kani::any();
    let r = to_canonical(a);
    assert!(congruent(r as i64, a as i64) && r < 3329);
}
