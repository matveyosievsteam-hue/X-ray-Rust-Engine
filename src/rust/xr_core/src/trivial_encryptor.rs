//! Substitution cipher that protects headers of game archives.

struct Random(u32);

impl Random {
    const fn next(&mut self) -> u8 {
        self.0 = self.0.wrapping_mul(0x0808_8405).wrapping_add(1);
        (self.0 >> 24) as u8
    }
}

pub struct Cipher {
    encrypt_seed: u32,
    alphabet: [u8; 256],
    alphabet_back: [u8; 256],
}

pub static RUSSIAN: Cipher = Cipher::new(2048, 20091958, 20031955);
pub static WORLDWIDE: Cipher = Cipher::new(1024, 6011979, 24031979);

impl Cipher {
    const fn new(table_iterations: u32, table_seed: u32, encrypt_seed: u32) -> Self {
        let mut alphabet = [0; 256];
        let mut index = 0;
        while index < alphabet.len() {
            alphabet[index] = index as u8;
            index += 1;
        }

        let mut random = Random(table_seed);
        let mut iteration = 0;
        while iteration < table_iterations {
            let first = random.next();
            let mut second = random.next();
            while first == second {
                second = random.next();
            }
            alphabet.swap(first as usize, second as usize);
            iteration += 1;
        }

        let mut alphabet_back = [0; 256];
        let mut index = 0;
        while index < alphabet.len() {
            alphabet_back[alphabet[index] as usize] = index as u8;
            index += 1;
        }

        Self {
            encrypt_seed,
            alphabet,
            alphabet_back,
        }
    }

    pub fn encode(&self, data: &mut [u8]) {
        let mut random = Random(self.encrypt_seed);
        for byte in data {
            *byte = self.alphabet[usize::from(*byte)] ^ random.next();
        }
    }

    pub fn decode(&self, data: &mut [u8]) {
        let mut random = Random(self.encrypt_seed);
        for byte in data {
            *byte = self.alphabet_back[usize::from(*byte ^ random.next())];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_data::{fnv1a, generate};

    #[test]
    fn matches_original() {
        // Length, then hashes of data encoded and decoded by the C++ code.
        let russian = [
            (1, 0xAF63EA4C86020456, 0xAF64794C8602F753),
            (256, 0x8FBACF31F60F7E50, 0x020641D18C242F21),
            (5000, 0x560B0354BA48E047, 0x7D186AF161D37EB2),
        ];
        let worldwide = [
            (1, 0xAF64664C8602D70A, 0xAF646E4C8602E4A2),
            (256, 0x9CD7176540A0703E, 0x7984CC406BD0C1FC),
            (5000, 0xA9ADDD54B0C993B3, 0x73469C3C42BA99FF),
        ];

        for (cipher, expected) in [(&RUSSIAN, russian), (&WORLDWIDE, worldwide)] {
            for (length, encoded, decoded) in expected {
                let mut data = generate("random", length, 77);
                cipher.encode(&mut data);
                assert_eq!(fnv1a(&data), encoded, "{length}");

                let mut data = generate("random", length, 77);
                cipher.decode(&mut data);
                assert_eq!(fnv1a(&data), decoded, "{length}");
            }
        }
    }

    #[test]
    fn decode_reverts_encode() {
        let source = generate("words", 3000, 1);
        for cipher in [&RUSSIAN, &WORLDWIDE] {
            let mut data = source.clone();
            cipher.encode(&mut data);
            assert_ne!(data, source);
            cipher.decode(&mut data);
            assert_eq!(data, source);
        }
    }
}
