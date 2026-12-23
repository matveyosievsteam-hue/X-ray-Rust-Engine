//! Checksums stored in archives, collision caches and shader caches.

const POLYNOMIAL: u32 = 0xEDB8_8320;

static TABLE: [u32; 256] = make_table();

const fn make_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut index = 0;
    while index < table.len() {
        let mut crc = index as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = (crc >> 1) ^ (if crc & 1 != 0 { POLYNOMIAL } else { 0 });
            bit += 1;
        }
        table[index] = crc;
        index += 1;
    }
    table
}

/// Checksum of `data` that continues from `seed`.
///
/// The hardware and software paths return different values: SSE4.2 uses the
/// CRC-32C polynomial, and its result is not inverted. The original engine
/// behaves this way, and existing files depend on it.
#[cfg_attr(not(target_arch = "x86_64"), allow(unused_variables))]
pub fn crc32(data: &[u8], seed: u32, allow_sse42: bool) -> u32 {
    #[cfg(target_arch = "x86_64")]
    if allow_sse42 && std::arch::is_x86_feature_detected!("sse4.2") {
        // SAFETY: the processor supports SSE4.2.
        return unsafe { crc32_sse42(data, seed) };
    }

    !data.iter().fold(!seed, |crc, &byte| step(crc, byte))
}

/// Checksum of a path without its separators.
pub fn path_crc32(path: &[u8]) -> u32 {
    !path
        .iter()
        .filter(|&&byte| byte != b'/' && byte != b'\\')
        .fold(!0, |crc, &byte| step(crc, byte))
}

fn step(crc: u32, byte: u8) -> u32 {
    (crc >> 8) ^ TABLE[usize::from(crc as u8 ^ byte)]
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "sse4.2")]
fn crc32_sse42(data: &[u8], seed: u32) -> u32 {
    use std::arch::x86_64::{_mm_crc32_u8, _mm_crc32_u64};

    let (chunks, tail) = data.as_chunks::<8>();
    let mut crc = u64::from(!seed);
    for chunk in chunks {
        crc = _mm_crc32_u64(crc, u64::from_le_bytes(*chunk));
    }
    let mut crc = crc as u32;
    for &byte in tail {
        crc = _mm_crc32_u8(crc, byte);
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_data::generate;

    /// Kind, length, generator seed, initial value, then results of the C++
    /// code: SSE4.2, software, path.
    #[rustfmt::skip]
    const EXPECTED: &[(&str, usize, u32, u32, u32, u32, u32)] = &[
        ("random", 0, 1, 0x00000000, 0xFFFFFFFF, 0x00000000, 0x00000000),
        ("random", 1, 1, 0x00000000, 0xA5ADCF19, 0x3161E49F, 0x3161E49F),
        ("random", 2, 2, 0x00000000, 0x5AF92F65, 0x6DA15DE7, 0x6DA15DE7),
        ("random", 3, 3, 0x00000000, 0xB59BCB36, 0x2B39B9CD, 0x2B39B9CD),
        ("random", 4, 4, 0x00000000, 0x5C77A8DD, 0x00764CF1, 0x00764CF1),
        ("random", 7, 5, 0x00000000, 0x6B2EFAA3, 0xE658CAF3, 0xE658CAF3),
        ("random", 8, 6, 0x00000000, 0x9B96048B, 0xC369DAB8, 0xC369DAB8),
        ("random", 15, 7, 0x12345678, 0x1751D4AE, 0x950A002E, 0xA4F562F4),
        ("words", 31, 8, 0x00000000, 0xBD359800, 0xF0FF49B2, 0xF0FF49B2),
        ("words", 1000, 9, 0xDEADBEEF, 0x2D998DD6, 0x1C3F1B0C, 0xD9CE86A3),
        ("random", 65537, 10, 0x00000000, 0x5052E80B, 0x8D03EE6A, 0xA8E4F78E),
    ];

    #[test]
    fn matches_original() {
        for &(kind, length, generator_seed, seed, hardware, software, path) in EXPECTED {
            let data = generate(kind, length, generator_seed);
            #[cfg(target_arch = "x86_64")]
            assert_eq!(crc32(&data, seed, true), hardware, "{kind} {length}");
            assert_eq!(crc32(&data, seed, false), software, "{kind} {length}");
            assert_eq!(path_crc32(&data), path, "{kind} {length}");
        }
    }

    #[test]
    fn path_ignores_separators() {
        assert_eq!(path_crc32(b"gamedata\\configs/system.ltx"), 0xEA84_DD48);
        assert_eq!(path_crc32(b"gamedataconfigssystem.ltx"), 0xEA84_DD48);
    }
}
