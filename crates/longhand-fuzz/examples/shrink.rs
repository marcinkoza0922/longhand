//! Shrink inputs that make a target panic, each on its own, and print what
//! is left of them without repeats: one assertion can hide several bugs, and
//! `cargo xtask fuzz` shrinks only one input for each place.
//!
//! ```sh
//! cargo run --release -p longhand-fuzz --example shrink -- export_markdown fuzz/artifacts/export_markdown/*
//! ```

use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};

fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().expect("usage: shrink TARGET FILE...");
    let target = longhand_fuzz::target(&name).expect("a target's name");
    panic::set_hook(Box::new(|_| {}));
    let fails = |input: &[u8]| panic::catch_unwind(AssertUnwindSafe(|| (target.run)(input))).is_err();
    let mut found: BTreeMap<Vec<u8>, usize> = BTreeMap::new();
    for path in args {
        let input = std::fs::read(&path).expect("a readable file");
        if fails(&input) {
            *found.entry(shrink(input, &fails)).or_default() += 1;
        }
    }
    for (input, count) in found {
        println!("{count:4}  {:?}", String::from_utf8_lossy(&input));
    }
}

/// Take pieces out of `input`, then make its bytes plain, for as long as it
/// still fails.
fn shrink(mut input: Vec<u8>, fails: &dyn Fn(&[u8]) -> bool) -> Vec<u8> {
    loop {
        let before = input.clone();
        let mut piece = input.len().div_ceil(2);
        while piece > 0 {
            let mut at = 0;
            while at < input.len() {
                let shorter: Vec<u8> = input.iter().take(at).chain(input.iter().skip(at + piece)).copied().collect();
                if fails(&shorter) {
                    input = shorter;
                } else {
                    at += piece;
                }
            }
            piece /= 2;
        }
        for at in 0..input.len() {
            for plain in *b"a \n" {
                let mut simpler = input.clone();
                let Some(byte) = simpler.get_mut(at) else { break };
                if *byte <= plain && byte.is_ascii() && matches!(*byte, b'a' | b' ' | b'\n') {
                    break;
                }
                *byte = plain;
                if fails(&simpler) {
                    input = simpler;
                    break;
                }
            }
        }
        if input == before {
            return input;
        }
    }
}
