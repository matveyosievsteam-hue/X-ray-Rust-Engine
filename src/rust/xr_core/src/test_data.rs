//! Input data for tests.
//!
//! The expected values in tests come from the original C++ code, which was run
//! on data made by the same generator.

use alloc::vec::Vec;

pub struct Generator(pub u32);

impl Generator {
    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.0 >> 16
    }
}

pub fn generate(kind: &str, length: usize, seed: u32) -> Vec<u8> {
    const WORDS: [&str; 8] = [
        "stalker ",
        "zone\n",
        "[section]\r\n",
        "visual = ",
        "anomaly",
        "artefact_",
        "0.05, ",
        "$game_data$\\",
    ];

    let mut generator = Generator(seed);
    let mut data = Vec::new();
    while data.len() < length {
        match kind {
            "random" => data.push(generator.next() as u8),
            "words" => {
                let word = WORDS[(generator.next() & 7) as usize];
                data.extend_from_slice(word.as_bytes());
            }
            "runs" => {
                let byte = (generator.next() & 3) as u8;
                let count = 1 + (generator.next() & 127) as usize;
                data.resize(data.len() + count, byte);
            }
            "skewed" => data.push((generator.next() as u16).trailing_ones() as u8),
            _ => panic!("unknown kind of data: {kind}"),
        }
    }
    data.truncate(length);
    data
}

pub fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xCBF2_9CE4_8422_2325, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01B3)
    })
}
