# Contracts of `barrett`

This page is the review: everything the crate promises, without the code or the proofs. `cargo rsattle` passes only if every contract here is proven and this page matches the code. Comments are not checked; contracts and definitions are.

How to read a contract: `ensures` is what the function promises, and the name before `=>` is its result. `x@` is a list as a mathematical sequence. `old(x)` and `final(x)` are before and after the call. `P ==> Q` means "if P, then Q", and `&&&` is an `&&` that starts a line. `int` and `nat` never overflow. `type_invariant` marks a rule that every value of the type keeps.

2 of 2 public functions have a contract.

```rust
/// The ML-KEM modulus `q`.
pub const Q: i16 = 3329;

/// `x ≡ y (mod q)`: q divides x - y.
pub open spec fn congruent(x: int, y: int) -> bool {
    (x - y) % 3329 == 0
}

/// The representative of `a` that is closest to zero.
#[contract(r =>
    ensures
        congruent(r as int, a as int),
        -1664 <= r <= 1664,
)]
pub fn barrett_reduce(a: i16) -> i16;

/// The representative of `a` in `0..q`.
#[contract(r =>
    ensures
        congruent(r as int, a as int),
        0 <= r < 3329,
)]
pub fn to_canonical(a: i16) -> u16;
```
