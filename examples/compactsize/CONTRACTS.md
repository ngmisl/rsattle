# Contracts of `compactsize`

This page is the review: everything the crate promises, without the code or the proofs. `cargo rsattle` passes only if every contract here is proven and this page matches the code. Comments are not checked; contracts and definitions are.

How to read a contract: `ensures` is what the function promises, and the name before `=>` is its result. `x@` is a list as a mathematical sequence. `old(x)` and `final(x)` are before and after the call. `P ==> Q` means "if P, then Q", and `&&&` is an `&&` that starts a line. `int` and `nat` never overflow. `type_invariant` marks a rule that every value of the type keeps.

2 of 2 public functions have a contract.

```rust
/// Why [`decode`] rejected its input.
pub enum DecodeError {
    /// The input is empty, or shorter than the form its first byte announces.
    Truncated,
    /// A shorter form could have encoded the value.
    NonCanonical,
}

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

/// Writes the encoding of `n` into the front of `out`, returns its length (1, 3, 5 or 9).
#[contract(r =>
    ensures
        r == encoding(n as nat).len(),
        r == 1 || r == 3 || r == 5 || r == 9,
        final(out)@ == encoding(n as nat) + old(out)@.skip(r as int),
        decoding(final(out)@) == Ok::<(nat, nat), DecodeError>((n as nat, r as nat)),
)]
pub fn encode(n: u64, out: &mut [u8; 9]) -> usize;

/// Decodes one CompactSize from the front of `input`: the value and the bytes consumed.
#[contract(r =>
    ensures
        r matches Ok((n, len)) ==> decoding(input@) == Ok::<(nat, nat), DecodeError>((n as nat, len as nat)),
        r matches Err(e) ==> decoding(input@) == Err::<(nat, nat), DecodeError>(e),
        r matches Ok((n, len)) ==> input@.take(len as int) == encoding(n as nat),
)]
pub fn decode(input: &[u8]) -> Result<(u64, usize), DecodeError>;
```
