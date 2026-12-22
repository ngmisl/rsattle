// What the prover knows about Rust's standard library: every promise here is proven in the tests.

use std::collections::{BTreeMap, HashMap};

// Numbers

#[contract(r => ensures r == if a + b <= u64::MAX { Some((a + b) as u64) } else { None })]
pub fn checked_add(a: u64, b: u64) -> Option<u64> { a.checked_add(b) }

#[contract(r => ensures r == if a >= b { Some((a - b) as u64) } else { None })]
pub fn checked_sub(a: u64, b: u64) -> Option<u64> { a.checked_sub(b) }

#[contract(r => ensures r == if b != 0 { Some((a / b) as u64) } else { None })]
pub fn checked_div(a: u64, b: u64) -> Option<u64> { a.checked_div(b) }

#[contract(r => ensures r == if a + b <= u64::MAX { a + b } else { u64::MAX as int })]
pub fn saturating_add(a: u64, b: u64) -> u64 { a.saturating_add(b) }

#[contract(r => ensures r == if a > b { a - b } else { 0 })]
pub fn saturating_sub(a: u64, b: u64) -> u64 { a.saturating_sub(b) }

#[contract(r => ensures r == (a + b) % 0x1_0000_0000)]
pub fn wrapping_add(a: u32, b: u32) -> u32 { a.wrapping_add(b) }

#[contract(r => ensures r.0 <= a, r.0 <= b, r.1 >= a, r.1 >= b)]
pub fn min_and_max(a: u64, b: u64) -> (u64, u64) { (a.min(b), a.max(b)) }

#[contract(r => ensures r == if a > b { a - b } else { b - a })]
pub fn abs_diff(a: u64, b: u64) -> u64 { a.abs_diff(b) }

#[contract(r => ensures r == a + b)]
pub fn wider_integers(a: u64, b: u64) -> u128 { u128::from(a) + u128::from(b) }

#[contract(r => ensures r is Ok <==> n <= 255)]
pub fn try_from(n: u64) -> Result<u8, std::num::TryFromIntError> { u8::try_from(n) }

#[contract(r => ensures r.0 == -3, r.1 == -1)]
pub fn negative_division() -> (i64, i64) { let a: i64 = -7; (a / 2, a % 2) }

// Lists

#[contract(r => ensures r@ == seq![a, b])]
pub fn push(a: u64, b: u64) -> Vec<u64> { let mut v = Vec::new(); v.push(a); v.push(b); v }

#[contract(r => ensures old(v)@.len() > 0 ==> r == Some(old(v)@.last()) && final(v)@ == old(v)@.drop_last())]
pub fn pop(v: &mut Vec<u64>) -> Option<u64> { v.pop() }

#[contract(ensures final(v)@ == seq![x] + old(v)@)]
pub fn insert(v: &mut Vec<u64>, x: u64) { v.insert(0, x); }

#[contract(ensures final(v)@ == old(v)@ + w@)]
pub fn extend_from_slice(v: &mut Vec<u64>, w: &[u64]) { v.extend_from_slice(w); }

#[contract(ensures old(v)@.len() > 1 ==> final(v)@[0] == old(v)@[1] && final(v)@[1] == old(v)@[0])]
pub fn swap(v: &mut Vec<u64>) { if v.len() > 1 { v.swap(0, 1); } }

#[contract(r => ensures r@ == v@)]
pub fn clone(v: &Vec<u64>) -> Vec<u64> { v.clone() }

#[contract(ensures
    final(v)@.to_multiset() == old(v)@.to_multiset(),
    forall|i: int, j: int| 0 <= i <= j < final(v)@.len() ==> final(v)@[i] <= final(v)@[j],
)]
pub fn sort(v: &mut Vec<u64>) { v.sort(); }

#[contract(r => ensures r == v@.contains(x))]
pub fn contains(v: &[u64], x: u64) -> bool { v.contains(&x) }

#[contract(r => ensures r == if v@.len() > 0 { Some(v@[0]) } else { None })]
pub fn first(v: &[u64]) -> Option<u64> { v.first().copied() }

#[contract(r => ensures r == if i < v@.len() { Some(v@[i as int]) } else { None })]
pub fn get(v: &[u64], i: usize) -> Option<u64> { v.get(i).copied() }

#[contract(r => ensures r@.len() == v@.len())]
pub fn map_and_collect(v: &[u64]) -> Vec<bool> { v.iter().map(|&x| x > 1).collect() }

#[contract(r => ensures r matches Some(i) ==> i < v@.len() && v@[i as int] == x)]
pub fn enumerate(v: &[u64], x: u64) -> Option<usize> {
    for (i, &y) in v.iter().enumerate() { if y == x { return Some(i); } }
    None
}

// Options and results

#[contract(r => ensures a is Some ==> r.0 == a->0, a is None ==> r.0 == 5, r.1 is Ok <==> a is Some)]
pub fn unwrap_or_and_ok_or(a: Option<u64>) -> (u64, Result<u64, u8>) { (a.unwrap_or(5), a.ok_or(1)) }

#[contract(r => ensures r is Some <==> a is Some && b is Some)]
pub fn question_mark(a: Option<u64>, b: Option<u64>) -> Option<bool> { Some(a? > b?) }

#[contract(r => ensures r is Some <==> a is Some)]
pub fn option_map(a: Option<u64>) -> Option<u64> { a.map(|x| x / 2) }

// Maps, boxes and text

#[contract(r => ensures r == Some(x))]
pub fn hash_map(n: u32, x: u32) -> Option<u32> { let mut m = HashMap::<u32, u32>::new(); m.insert(n, x); m.get(&n).copied() }

#[contract(r => ensures r == Some(x))]
pub fn btree_map(n: u32, x: u32) -> Option<u32> { let mut m = BTreeMap::<u32, u32>::new(); m.insert(n, x); m.get(&n).copied() }

#[contract(r => ensures r == n + 1)]
pub fn box_and_rc(n: u32) -> u64 { let (a, b) = (Box::new(n), std::rc::Rc::new(1u32)); u64::from(*a) + u64::from(*b) }

#[contract(r => ensures r@ == a@ + b@)]
pub fn push_str(a: &str, b: &str) -> String { let mut s = String::new(); s.push_str(a); s.push_str(b); s }

#[contract(r => ensures r == (a@ == b@))]
pub fn compare_text(a: &str, b: &str) -> bool { a == b }

#[contract]
pub fn bytes_and_characters(text: &str) -> usize {
    let mut n = 0;
    #[contract(it => invariant n <= it.index())]
    for b in text.as_bytes() { if b.is_ascii_digit() { n += 1; } }
    let mut m = 0;
    #[contract(it => invariant m <= it.index())]
    for _ in text.chars() { m += 1; }
    if n < m { n } else { m }
}
