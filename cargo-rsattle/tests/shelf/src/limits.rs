//! Numbers that wrap nowhere.

use rsattle::prelude::*;

/// The larger of two values.
#[contract(max => ensures max == if a > b { a } else { b })]
pub const fn larger(a: u64, b: u64) -> u64 {
    if a > b { a } else { b }
}

pub mod halves {
    use rsattle::prelude::*;

    /// Rounds up.
    #[contract(half => ensures half == (n + 1) / 2)]
    pub fn half(n: u32) -> u32 {
        n / 2 + n % 2
    }
}
