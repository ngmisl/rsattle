//! Bitcoin's CompactSize integers: parsing untrusted bytes, proven for every input.
//!
//! Shows a round trip: decoding what `encode` wrote gives the number back, and nothing else decodes.

use rsattle::prelude::*;

/// Why [`decode`] rejected its input.
#[contract]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// The input is empty, or shorter than the form its first byte announces.
    Truncated,
    /// A shorter form could have encoded the value.
    NonCanonical,
}

spec! {
    /// The low `count` bytes of `n`, lowest first (little-endian).
    pub open spec fn le_bytes(count: nat, n: nat) -> Seq<u8>
        decreases count,
    {
        if count == 0 { seq![] } else { seq![(n % 256) as u8] + le_bytes((count - 1) as nat, n / 256) }
    }

    /// The number that `bytes` give, lowest first (little-endian).
    pub open spec fn le_value(bytes: Seq<u8>) -> nat
        decreases bytes.len(),
    {
        if bytes.len() == 0 { 0 } else { bytes[0] as nat + 256 * le_value(bytes.skip(1)) }
    }

    /// The encoding of `n`: the shortest of the four forms.
    pub open spec fn encoding(n: nat) -> Seq<u8> {
        if n < 0xFD { seq![n as u8] }
        else if n <= 0xFFFF { seq![0xFDu8] + le_bytes(2, n) }
        else if n <= 0xFFFF_FFFF { seq![0xFEu8] + le_bytes(4, n) }
        else { seq![0xFFu8] + le_bytes(8, n) }
    }

    /// The length of the form that a first byte announces.
    pub open spec fn form_length(first: u8) -> nat {
        if first < 0xFD { 1 } else if first == 0xFD { 3 } else if first == 0xFE { 5 } else { 9 }
    }

    /// The value that a form carries.
    pub open spec fn form_value(form: Seq<u8>) -> nat {
        if form[0] < 0xFD { form[0] as nat } else { le_value(form.skip(1)) }
    }

    /// What decoding the front of `input` gives: the value and the bytes consumed, or the error.
    pub open spec fn decoding(input: Seq<u8>) -> Result<(nat, nat), DecodeError> {
        if input.len() == 0 || input.len() < form_length(input[0]) {
            Err(DecodeError::Truncated)
        } else {
            let form = input.take(form_length(input[0]) as int);
            let value = form_value(form);
            if encoding(value).len() < form.len() { Err(DecodeError::NonCanonical) } else { Ok((value, form.len())) }
        }
    }
}

lemmas! {
    use vstd::arithmetic::power::{lemma_pow0, lemma_pow1, lemma_pow_adds, pow};

    /// `count` little-endian bytes hold every number below `256^count`, and give it back.
    proof fn le_bytes_value(count: nat, n: nat)
        requires n < pow(256, count),
        ensures le_bytes(count, n).len() == count, le_value(le_bytes(count, n)) == n,
        decreases count,
    {
        lemma_pow0(256);
        if count > 0 {
            let rest = (count - 1) as nat;
            lemma_pow_adds(256, 1, rest);
            lemma_pow1(256);
            le_bytes_value(rest, n / 256);
            assert(le_bytes(count, n).skip(1) == le_bytes(rest, n / 256));
        }
    }

    /// The converse: any bytes are the little-endian bytes of their value.
    proof fn le_value_bytes(bytes: Seq<u8>)
        ensures le_value(bytes) < pow(256, bytes.len()), le_bytes(bytes.len(), le_value(bytes)) == bytes,
        decreases bytes.len(),
    {
        lemma_pow0(256);
        if bytes.len() > 0 {
            let rest = bytes.skip(1);
            le_value_bytes(rest);
            lemma_pow_adds(256, 1, rest.len());
            lemma_pow1(256);
        }
        assert(le_bytes(bytes.len(), le_value(bytes)) == bytes);
    }

    proof fn powers_of_256()
        ensures pow(256, 2) == 0x1_0000, pow(256, 4) == 0x1_0000_0000, pow(256, 8) == 0x1_0000_0000_0000_0000,
    {
        reveal_with_fuel(pow, 9);
    }

    /// Decoding an encoding gives back the number and its length, whatever bytes follow.
    proof fn decoding_of_encoding(n: u64, rest: Seq<u8>)
        ensures decoding(encoding(n as nat) + rest)
            == Ok::<(nat, nat), DecodeError>((n as nat, encoding(n as nat).len())),
    {
        let n = n as nat;
        let e = encoding(n);
        powers_of_256();
        let count: nat = if n <= 0xFFFF { 2 } else if n <= 0xFFFF_FFFF { 4 } else { 8 };
        le_bytes_value(count, n);
        assert((e + rest).take(e.len() as int) == e);
        assert(n >= 0xFD ==> e.skip(1) == le_bytes(count, n));
    }

    /// Bytes that decode are exactly the encoding of the number they decode to.
    proof fn encoding_of_decoding(input: Seq<u8>)
        ensures decoding(input) matches Ok((n, len)) ==> input.take(len as int) == encoding(n) && n <= u64::MAX,
    {
        if input.len() > 0 && input.len() >= form_length(input[0]) {
            let form = input.take(form_length(input[0]) as int);
            powers_of_256();
            le_value_bytes(form.skip(1));
            assert(form == seq![form[0]] + form.skip(1));
            if form_value(form) <= u64::MAX {
                le_bytes_value(8, form_value(form));
            }
            if form_value(form) <= 0xFFFF_FFFF {
                le_bytes_value(4, form_value(form));
            }
            if form_value(form) <= 0xFFFF {
                le_bytes_value(2, form_value(form));
            }
        }
    }
}

/// The 8 bytes of `n`, lowest first. The prover's description of the standard `to_le_bytes` does
/// not say which byte goes where, so this is written out.
#[contract(r => ensures r@ == le_bytes(8, n as nat))]
fn to_le_bytes(n: u64) -> [u8; 8] {
    proof! { reveal_with_fuel(le_bytes, 9); }
    [
        (n % 256) as u8,
        (n / 256 % 256) as u8,
        (n / 256 / 256 % 256) as u8,
        (n / 256 / 256 / 256 % 256) as u8,
        (n / 256 / 256 / 256 / 256 % 256) as u8,
        (n / 256 / 256 / 256 / 256 / 256 % 256) as u8,
        (n / 256 / 256 / 256 / 256 / 256 / 256 % 256) as u8,
        (n / 256 / 256 / 256 / 256 / 256 / 256 / 256 % 256) as u8,
    ]
}

/// The number that up to 8 bytes give, lowest first.
#[contract(r =>
    requires bytes@.len() <= 8,
    ensures r == le_value(bytes@),
)]
fn from_le_bytes(bytes: &[u8]) -> u64 {
    proof! { powers_of_256(); le_value_bytes(bytes@); assert(bytes@.skip(bytes@.len() as int) == Seq::<u8>::empty()); }
    let mut value: u64 = 0;
    let mut i = bytes.len();
    #[contract(
        invariant
            i <= bytes@.len() <= 8,
            value == le_value(bytes@.skip(i as int)),
        decreases i,
    )]
    while i > 0 {
        i -= 1;
        proof! {
            assert(bytes@.skip(i as int).skip(1) == bytes@.skip(i + 1));
            powers_of_256();
            le_value_bytes(bytes@.skip(i as int));
            vstd::arithmetic::power::lemma_pow_increases(256, (bytes@.len() - i) as nat, 8);
        }
        value = value * 256 + u64::from(bytes[i]);
    }
    proof! { assert(bytes@.skip(0) == bytes@); }
    value
}

/// Writes the encoding of `n` into the front of `out`, returns its length (1, 3, 5 or 9).
#[contract(r =>
    ensures
        r == encoding(n as nat).len(),
        r == 1 || r == 3 || r == 5 || r == 9,
        final(out)@ == encoding(n as nat) + old(out)@.skip(r as int),
        decoding(final(out)@) == Ok::<(nat, nat), DecodeError>((n as nat, r as nat)),
)]
pub fn encode(n: u64, out: &mut [u8; 9]) -> usize {
    proof! {
        reveal_with_fuel(le_bytes, 9);
        let after = encoding(n as nat) + out@.skip(encoding(n as nat).len() as int);
        decoding_of_encoding(n, out@.skip(encoding(n as nat).len() as int));
        assert forall|bytes: Seq<u8>| bytes =~= after implies #[trigger] decoding(bytes) == decoding(after) by {}
    }
    let [b0, b1, b2, b3, b4, b5, b6, b7] = to_le_bytes(n);
    match n {
        0..=0xFC => {
            out[0] = b0;
            1
        }
        0xFD..=0xFFFF => {
            out[..3].copy_from_slice(&[0xFD, b0, b1]);
            3
        }
        0x1_0000..=0xFFFF_FFFF => {
            out[..5].copy_from_slice(&[0xFE, b0, b1, b2, b3]);
            5
        }
        0x1_0000_0000..=u64::MAX => {
            *out = [0xFF, b0, b1, b2, b3, b4, b5, b6, b7];
            9
        }
    }
}

/// Decodes one CompactSize from the front of `input`: the value and the bytes consumed.
#[contract(r =>
    ensures
        r matches Ok((n, len)) ==> decoding(input@) == Ok::<(nat, nat), DecodeError>((n as nat, len as nat)),
        r matches Err(e) ==> decoding(input@) == Err::<(nat, nat), DecodeError>(e),
        r matches Ok((n, len)) ==> input@.take(len as int) == encoding(n as nat),
)]
pub fn decode(input: &[u8]) -> Result<(u64, usize), DecodeError> {
    proof! { encoding_of_decoding(input@); }
    if input.is_empty() {
        return Err(DecodeError::Truncated);
    }
    // The form's length, and the smallest value that needs that form.
    let (len, min) = match input[0] {
        0..=0xFC => return Ok((u64::from(input[0]), 1)),
        0xFD => (3, 0xFD),
        0xFE => (5, 0x1_0000),
        0xFF => (9, 0x1_0000_0000),
    };
    if input.len() < len {
        return Err(DecodeError::Truncated);
    }
    let value = from_le_bytes(&input[1..len]);
    proof! {
        assert(input@.take(len as int).skip(1) == input@.subrange(1, len as int));
        reveal_with_fuel(le_bytes, 9);
    }
    if value < min {
        return Err(DecodeError::NonCanonical);
    }
    Ok((value, len))
}
