//! Decides which waiting orders the bot may send.

/// `quantity` pieces at `price_cents` each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    pub price_cents: u64,
    pub quantity: u32,
}

/// How many orders from the front of `queue` the bot may send.
///
/// Their total cost never exceeds `limit_cents`. It stops at the first order that does not fit.
pub fn accepted(queue: &[Order], limit_cents: u64) -> usize {
    todo!()
}
