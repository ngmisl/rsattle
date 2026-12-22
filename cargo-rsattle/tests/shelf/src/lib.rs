//! A shelf with room for a few items.

use rsattle::prelude::*;
use std::fmt;

mod label;
pub mod limits;

pub use label::Label;

/// The most items that fit.
#[contract]
const ROOM: usize = 100;

/// Items by weight in grams.
#[contract]
#[derive(Debug)]
pub struct Shelf {
    weights: Vec<u32>,
}

spec! {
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
}

#[contract]
impl Shelf {
    /// An empty shelf.
    #[contract(shelf => ensures shelf@.len() == 0, shelf.has_room())]
    pub fn new() -> Self {
        Self { weights: Vec::new() }
    }

    /// Adds an item, if there is room.
    #[contract(added =>
        ensures
            added == old(self).has_room(),
            added ==> final(self)@ == old(self)@.push(weight),
            !added ==> final(self)@ == old(self)@,
    )]
    pub fn add(&mut self, weight: u32) -> bool {
        if self.is_full() {
            return false;
        }
        self.weights.push(weight);
        true
    }

    #[contract(full => ensures full == !self.has_room())]
    fn is_full(&self) -> bool {
        self.weights.len() >= ROOM
    }

    /// The weight of item `i`.
    #[contract]
    pub fn weight(&self, i: usize) -> Option<u32> {
        if i < self.weights.len() { Some(self.weights[i]) } else { None }
    }
}

impl Shelf {
    /// Nobody has proven this one.
    pub fn heaviest(
        &self,
    ) -> Option<u32> {
        self.weights.iter().copied().max()
    }
}

impl fmt::Display for Shelf {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} items", self.weights.len())
    }
}

#[cfg(windows)]
pub fn open_window() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_the_number_of_items() {
        let mut shelf = Shelf::new();
        assert!(shelf.add(5));
        assert_eq!(shelf.to_string(), "1 items");
    }
}
