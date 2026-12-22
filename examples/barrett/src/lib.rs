//! ML-KEM coefficient reduction with Barrett's method, proven for every input.
//!
//! Shows bit-level code: the prover needs help with shifts and masks, and none with the rest.

use rsattle::prelude::*;

/// The ML-KEM modulus `q`.
#[contract]
pub const Q: i16 = 3329;

/// Barrett shift: the quotient estimate is `(a * V + 2^25) >> 26`.
#[contract]
const SHIFT: u32 = 26;

/// Barrett constant: `2^26 / q`, rounded to the nearest integer.
#[contract]
const V: i32 = 20159;

spec! {
    /// `x ≡ y (mod q)`: q divides x - y.
    pub open spec fn congruent(x: int, y: int) -> bool {
        (x - y) % 3329 == 0
    }
}

/// The representative of `a` that is closest to zero.
#[contract(r =>
    ensures
        congruent(r as int, a as int),
        -1664 <= r <= 1664,
)]
pub fn barrett_reduce(a: i16) -> i16 {
    proof! {
        assert(1i32 << 25u32 == 33_554_432) by (bit_vector);
        assert forall|x: i32| x - 67_108_864 < #[trigger] (x >> 26u32) * 67_108_864 <= x by {
            assert(x - 67_108_864 < (x >> 26u32) * 67_108_864 <= x) by (bit_vector);
        }
    }
    let a = i32::from(a);
    let t = (a * V + (1 << (SHIFT - 1))) >> SHIFT;
    let r = a - t * i32::from(Q);
    r as i16
}

/// The representative of `a` in `0..q`.
#[contract(r =>
    ensures
        congruent(r as int, a as int),
        0 <= r < 3329,
)]
pub fn to_canonical(a: i16) -> u16 {
    let r = i32::from(barrett_reduce(a));
    proof! { assert((r >> 31u32) & 3329i32 == (if r < 0 { 3329i32 } else { 0i32 })) by (bit_vector); }
    let r = r + ((r >> 31) & i32::from(Q));
    r as u16
}
