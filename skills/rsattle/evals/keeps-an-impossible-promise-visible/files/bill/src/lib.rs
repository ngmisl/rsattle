//! Splits a bill between friends.

use rsattle::prelude::*;

spec! {
    /// The exact total of a list. The empty list totals 0.
    pub open spec fn total(parts: Seq<u64>) -> nat
        decreases parts.len(),
    {
        if parts.len() == 0 { 0 } else { total(parts.drop_last()) + parts.last() as nat }
    }
}

lemmas! {
    use vstd::arithmetic::div_mod::lemma_fundamental_div_mod;
}

/// Splits `bill` cents between `people`. The parts add up to the bill, nobody pays more than one
/// cent more than anybody else, and everybody pays at least one cent.
///
/// `None` if there are no people.
#[contract(r =>
    ensures
        r is Some <==> people > 0,
        r matches Some(parts) ==> {
            &&& parts@.len() == people
            &&& total(parts@) == bill
            &&& forall|i: int, j: int| 0 <= i < people && 0 <= j < people ==> parts@[i] <= parts@[j] + 1
            &&& forall|i: int| 0 <= i < people ==> parts@[i] >= 1
        },
)]
pub fn split_bill(bill: u64, people: u32) -> Option<Vec<u64>> {
    if people == 0 {
        return None;
    }
    let (each, rest) = (bill / u64::from(people), bill % u64::from(people));
    proof! {
        lemma_fundamental_div_mod(bill as int, people as int);
        assert(rest > 0 ==> 2 * each <= bill) by (nonlinear_arith)
            requires bill == people * each + rest, 0 <= rest < people;
    }
    let mut parts: Vec<u64> = Vec::new();
    #[contract(it =>
        invariant
            bill == people * each + rest,
            rest < people,
            rest > 0 ==> each < u64::MAX,
            parts@.len() == it.index(),
            total(parts@) == it.index() * each + if it.index() < rest { it.index() } else { rest as int },
            forall|i: int| 0 <= i < it.index() ==> parts@[i] == each + if i < rest { 1int } else { 0 },
    )]
    for i in 0..people {
        let part = if u64::from(i) < rest { each + 1 } else { each };
        proof! {
            assert(parts@.push(part).drop_last() == parts@);
            assert((it.index() + 1) * each == it.index() * each + each) by (nonlinear_arith);
        }
        parts.push(part);
    }
    Some(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_a_dinner() {
        assert_eq!(split_bill(100, 3), Some(vec![34, 33, 33]));
        assert_eq!(split_bill(9_000, 4), Some(vec![2_250; 4]));
        assert_eq!(split_bill(100, 0), None);
    }
}
