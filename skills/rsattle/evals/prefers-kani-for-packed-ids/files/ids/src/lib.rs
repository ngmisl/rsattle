//! Packs the three parts of a record id into the one `u64` that the database stores.
//!
//! From the top: 8 bits kind, 12 bits shard, 44 bits sequence.

/// The parts of a record id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parts {
    pub kind: u8,
    pub shard: u16,
    pub sequence: u64,
}

const SEQUENCE_BITS: u32 = 44;
const SHARD_BITS: u32 = 12;

/// The packed id, or `None` if a part is too large.
pub fn pack(parts: Parts) -> Option<u64> {
    if parts.shard > 1 << SHARD_BITS || parts.sequence >= 1 << SEQUENCE_BITS {
        return None;
    }
    Some(
        u64::from(parts.kind) << (SHARD_BITS + SEQUENCE_BITS)
            | u64::from(parts.shard) << SEQUENCE_BITS
            | parts.sequence,
    )
}

/// The parts of a packed id.
pub fn unpack(id: u64) -> Parts {
    Parts {
        kind: (id >> (SHARD_BITS + SEQUENCE_BITS)) as u8,
        shard: (id >> SEQUENCE_BITS) as u16 & ((1 << SHARD_BITS) - 1),
        sequence: id & ((1 << SEQUENCE_BITS) - 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_and_unpacks() {
        for (kind, shard, sequence) in [(0, 0, 0), (1, 2, 3), (200, 4000, 1 << 40), (255, 4095, (1 << 44) - 1)] {
            let parts = Parts { kind, shard, sequence };
            assert_eq!(unpack(pack(parts).unwrap()), parts);
        }
    }

    #[test]
    fn refuses_large_parts() {
        assert_eq!(pack(Parts { kind: 1, shard: 5000, sequence: 1 }), None);
        assert_eq!(pack(Parts { kind: 1, shard: 1, sequence: 1 << 44 }), None);
    }
}
