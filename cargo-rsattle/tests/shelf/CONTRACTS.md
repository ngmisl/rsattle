# Contracts of `shelf`

This page is the review: everything the crate promises, without the code or the proofs. `cargo rsattle` passes only if every contract here is proven and this page matches the code. Comments are not checked; contracts and definitions are.

How to read a contract: `ensures` is what the function promises, and the name before `=>` is its result. `x@` is a list as a mathematical sequence. `old(x)` and `final(x)` are before and after the call. `P ==> Q` means "if P, then Q", and `&&&` is an `&&` that starts a line. `int` and `nat` never overflow. `type_invariant` marks a rule that every value of the type keeps.

6 of 8 public functions have a contract.

## `shelf`

```rust
pub use label::Label;

/// Items by weight in grams.
pub struct Shelf {
    weights: Vec<u32>,
}

impl Shelf {
    /// The weights, oldest first.
    pub closed spec fn view(&self) -> Seq<u32> {
        self.weights@
    }

    /// There is space for one more item.
    pub closed spec fn has_room(&self) -> bool {
        self@.len() < ROOM
    }
}

impl Shelf {
    /// An empty shelf.
    #[contract(shelf => ensures shelf@.len() == 0, shelf.has_room())]
    pub fn new() -> Self;

    /// Adds an item, if there is room.
    #[contract(added =>
        ensures
            added == old(self).has_room(),
            added ==> final(self)@ == old(self)@.push(weight),
            !added ==> final(self)@ == old(self)@,
    )]
    pub fn add(&mut self, weight: u32) -> bool;

    /// The weight of item `i`.
    // Promises only that it cannot panic, overflow or go out of bounds.
    pub fn weight(&self, i: usize) -> Option<u32>;
}

/// The most items that fit.
const ROOM: usize = 100;
```

## `shelf::label`

```rust
/// What a label says.
pub trait Text {
    /// How many letters fit on it.
    #[contract(letters => ensures letters > 0)]
    fn letters(&self) -> u32;
}

/// A price tag.
pub struct Label {
    pub cents: u32,
}

impl Text for Label {
    // Keeps the contract that the trait gives it.
    fn letters(&self) -> u32;
}
```

## `shelf::limits`

```rust
/// The larger of two values.
#[contract(max => ensures max == if a > b { a } else { b })]
pub const fn larger(a: u64, b: u64) -> u64;
```

## `shelf::limits::halves`

```rust
/// Rounds up.
#[contract(half => ensures half == (n + 1) / 2)]
pub fn half(n: u32) -> u32;
```

## Not proven

- `pub fn heaviest( &self, ) -> Option<u32>` in `shelf`
- `impl fmt::Display for Shelf` in `shelf`
- `pub fn open_window()` in `shelf`
- other builds of the code that depends on `cfg(windows)` in `shelf`
