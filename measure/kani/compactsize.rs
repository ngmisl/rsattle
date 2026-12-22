use crate::*;
/// The spec's table, written as an executable reference.
fn spec_len(n: u64) -> usize { if n < 0xFD { 1 } else if n <= 0xFFFF { 3 } else if n <= 0xFFFF_FFFF { 5 } else { 9 } }
fn form_len(first: u8) -> usize { match first { 0xFD => 3, 0xFE => 5, 0xFF => 9, _ => 1 } }
fn le_byte(n: u64, i: u32) -> u8 { ((n >> (8 * i)) & 0xFF) as u8 }
fn is_encoding(form: &[u8], n: u64) -> bool {
    let len = spec_len(n);
    if form.len() < len { return false; }
    if len == 1 { return form[0] as u64 == n; }
    if form_len(form[0]) != len { return false; }
    let mut i = 1;
    while i < len { if form[i] != le_byte(n, i as u32 - 1) { return false; } i += 1; }
    true
}
#[kani::proof]
#[kani::unwind(11)]
fn encode_contract() {
    let n: u64 = kani::any();
    let before: [u8; 9] = kani::any();
    let mut out = before;
    let r = encode(n, &mut out);
    assert!(r == spec_len(n) && is_encoding(&out, n));
    let i: usize = kani::any();
    if i >= r && i < 9 { assert!(out[i] == before[i]); }
    assert!(decode(&out) == Ok((n, r)));
}
/// `decode` never looks past byte 9, so inputs of 0..=10 bytes cover it; longer ones are not checked.
#[kani::proof]
#[kani::unwind(12)]
fn decode_contract() {
    let bytes: [u8; 10] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= 10);
    let input = &bytes[..len];
    match decode(input) {
        Ok((n, used)) => assert!(used <= len && used == spec_len(n) && is_encoding(input, n)),
        Err(DecodeError::Truncated) => assert!(len == 0 || len < form_len(input[0])),
        Err(DecodeError::NonCanonical) => {
            assert!(len != 0 && len >= form_len(input[0]));
            let n: u64 = kani::any();
            assert!(!is_encoding(input, n));
        }
    }
}
