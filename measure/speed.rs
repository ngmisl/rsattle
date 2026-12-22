#![allow(dead_code)]
mod plain_amounts;
mod plain_barrett;
mod plain_compactsize;
mod proven_amounts;
mod proven_barrett;
mod proven_compactsize;

use std::{hint::black_box, time::Instant};

const ENTRIES: usize = 4096;

/// The fastest of 150 measurements, in nanoseconds for each entry.
fn time(name: &str, mut work: impl FnMut()) {
    let mut best = f64::MAX;
    for _ in 0..150 {
        let start = Instant::now();
        for _ in 0..20 {
            work();
        }
        best = best.min(start.elapsed().as_nanos() as f64 / (20 * ENTRIES) as f64);
    }
    println!("{name:<24}{best:.2} ns");
}

fn main() {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    };
    // All four sizes in random order, so that the branches are hard to predict
    let numbers: Vec<u64> = (0..ENTRIES).map(|_| next()).map(|x| x >> [56, 48, 32, 0][(x % 4) as usize]).collect();
    let amounts: Vec<u64> = (0..ENTRIES).map(|_| next() % 100_000_000).collect();
    let shorts: Vec<i16> = (0..ENTRIES).map(|_| next() as i16).collect();
    let encoded: Vec<[u8; 9]> = numbers.iter().map(|&n| {
        let mut out = [0; 9];
        plain_compactsize::encode(n, &mut out);
        out
    }).collect();
    macro_rules! compare {
        ($name:literal, $list:expr, $plain:expr, $proven:expr) => {
            time(concat!($name, ", plain"), || for entry in $list { black_box($plain(black_box(entry))); });
            time(concat!($name, ", proven"), || for entry in $list { black_box($proven(black_box(entry))); });
        };
    }
    for _ in 0..3 {
        compare!("encode", &numbers,
            |&n: &u64| { let mut out = [0; 9]; (plain_compactsize::encode(n, &mut out), out) },
            |&n: &u64| { let mut out = [0; 9]; (proven_compactsize::encode(n, &mut out), out) });
        compare!("decode", &encoded,
            |bytes: &[u8; 9]| plain_compactsize::decode(bytes).ok(),
            |bytes: &[u8; 9]| proven_compactsize::decode(bytes).ok());
        compare!("sum", std::iter::once(&amounts),
            |list: &Vec<u64>| plain_amounts::sum(list),
            |list: &Vec<u64>| proven_amounts::sum(list));
        compare!("to_canonical", &shorts,
            |&a: &i16| plain_barrett::to_canonical(a),
            |&a: &i16| proven_barrett::to_canonical(a));
        println!();
    }
}
