// kani measure/kani/binary_search.rs
pub fn count_below(list: &[u64], limit: u64) -> usize {
    let (mut low, mut high) = (0, list.len());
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
#[cfg(kani)]
#[kani::proof]
#[kani::unwind(10)]
fn splits_a_sorted_list() {
    let list: [u64; 8] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= 8);
    let list = &list[..len];
    kani::assume(list.is_sorted());
    let limit = kani::any();
    let r = count_below(list, limit);
    assert!(r <= len);
    let i: usize = kani::any();
    kani::assume(i < len);
    assert!((list[i] < limit) == (i < r));
}
