//! Contracts for ordinary Rust, proven for every input.
//!
//! State what a function promises in [`contract`], define the words that the promise uses in
//! [`spec`], and run `cargo rsattle`. It proves the code against its contracts with
//! [Verus](https://github.com/verus-lang/verus), or shows what is still open.
//!
//! ```
//! use rsattle::prelude::*;
//!
//! spec! {
//!     /// Never goes down.
//!     pub open spec fn sorted(list: Seq<u64>) -> bool {
//!         forall|i: int, j: int| 0 <= i <= j < list.len() ==> list[i] <= list[j]
//!     }
//! }
//!
//! /// How many entries of a sorted list are below `limit`. For any other list, the result means nothing.
//! #[contract(r =>
//!     ensures
//!         r <= list@.len(),
//!         sorted(list@) ==> forall|i: int| 0 <= i < list@.len() ==> (list@[i] < limit <==> i < r),
//! )]
//! pub fn count_below(list: &[u64], limit: u64) -> usize {
//!     let (mut low, mut high) = (0, list.len());
//!     #[contract(
//!         invariant
//!             low <= high <= list@.len(),
//!             sorted(list@) ==> forall|i: int| 0 <= i < low ==> list@[i] < limit,
//!             sorted(list@) ==> forall|i: int| high <= i < list@.len() ==> list@[i] >= limit,
//!         decreases high - low,
//!     )]
//!     while low < high {
//!         let middle = low + (high - low) / 2;
//!         if list[middle] < limit {
//!             low = middle + 1;
//!         } else {
//!             high = middle;
//!         }
//!     }
//!     low
//! }
//! # assert_eq!(count_below(&[1, 3, 3, 7], 7), 3);
//! # assert_eq!(count_below(&[], 7), 0);
//! ```
//!
//! An ordinary build ignores all of it: the macros leave the code as it is, so what is proven is
//! what ships.
//!
//! # Do you need it?
//!
//! Most code does not. Stop at the first line that fits:
//!
//! 1. A type can rule the mistake out: use the type.
//! 2. A wrong result is cheap to notice and fix, or the work is mostly talking to something else
//!    (HTTP, CLI, UI, config, database): write tests. A contract on a small helper in such a
//!    program proves nothing that matters.
//! 3. It has to be right for every input, and every input has a small, fixed size: use
//!    [Kani](https://github.com/model-checking/kani). There is no proof to write.
//! 4. It has to be right for every input, and inputs have any length or a value lives through many
//!    calls (totals, ledgers, parsers, indexes): use `rsattle`, if the core is plain calculation,
//!    the promise is simpler than the code, and somebody will read it.
//!
//! It cannot help with floating point, speed, memory, threads, raw pointers or C libraries.
//! `PLAYBOOK.md` in the repository has the reasons, the costs and the risks. The setup is in
//! `skills/rsattle/references/setup.md`.
#![no_std]
#![forbid(unsafe_code)]

pub use rsattle_macros::{contract, lemmas, proof, spec};

/// Everything a crate with contracts needs: `use rsattle::prelude::*;`
pub mod prelude {
    pub use crate::{contract, lemmas, proof, spec};
    #[cfg(feature = "prove")]
    pub use vstd::prelude::*;
}
