use rsattle::prelude::*;

/// What a label says.
#[contract]
pub trait Text {
    /// How many letters fit on it.
    #[contract(letters => ensures letters > 0)]
    fn letters(&self) -> u32;
}

/// A price tag.
#[contract]
#[derive(Debug, Clone, Copy)]
pub struct Label {
    pub cents: u32,
}

#[contract]
impl Text for Label {
    fn letters(&self) -> u32 {
        12
    }
}
