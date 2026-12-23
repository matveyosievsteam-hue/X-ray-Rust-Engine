//! LZHUF: LZSS with adaptive Huffman coding.
//!
//! Compresses headers of game archives and chunks of game files. A packed block
//! starts with the unpacked size as a little-endian `u32`. The output matches
//! the original C++ code byte for byte.

use alloc::vec::Vec;

const WINDOW: usize = 4096;
const WINDOW_MASK: usize = WINDOW - 1;
const LOOKAHEAD: usize = 60;
const THRESHOLD: usize = 2;

/// Number of codes: 256 bytes and all match lengths above `THRESHOLD`.
const SYMBOLS: usize = 256 - THRESHOLD + LOOKAHEAD;
/// Code of a match is its length plus this value.
const LENGTH_BASE: usize = 255 - THRESHOLD;

const TREE_SIZE: usize = SYMBOLS * 2 - 1;
const ROOT: usize = TREE_SIZE - 1;
const MAX_FREQUENCY: u32 = 0x4000;

/// Returns `None` if `data` holds no packed bytes or if the unpacked size
/// exceeds `limit`.
///
/// Damaged data never fails: missing input reads as zeros, and the result can
/// be up to `LOOKAHEAD` bytes longer than the header says.
pub fn decompress(data: &[u8], limit: Option<u32>) -> Option<Vec<u8>> {
    let (header, packed) = data.split_first_chunk::<4>()?;
    let size = u32::from_le_bytes(*header);
    if size == 0 || limit.is_some_and(|limit| size > limit) {
        return None;
    }

    let size = size as usize;
    // The header can be damaged, so do not trust it with the whole allocation.
    let mut output = Vec::with_capacity(size.min(packed.len().saturating_mul(64)));
    let mut reader = BitReader::new(packed);
    let mut tree = HuffmanTree::new();
    let mut window = [b' '; WINDOW];
    window[WINDOW - LOOKAHEAD..].fill(0);
    let mut head = WINDOW - LOOKAHEAD;

    while output.len() < size {
        let symbol = tree.decode(&mut reader);
        let (start, length) = if symbol < 256 {
            window[head] = symbol as u8;
            (head, 1)
        } else {
            let distance = decode_distance(&mut reader) + 1;
            (head.wrapping_sub(distance), symbol - LENGTH_BASE)
        };

        for offset in 0..length {
            let byte = window[start.wrapping_add(offset) & WINDOW_MASK];
            output.push(byte);
            window[head] = byte;
            head = (head + 1) & WINDOW_MASK;
        }
    }
    Some(output)
}

pub fn compress(data: &[u8]) -> Vec<u8> {
    let mut writer = BitWriter::new((data.len() as u32).to_le_bytes().to_vec());
    if data.is_empty() {
        return writer.finish();
    }

    let mut tree = HuffmanTree::new();
    let mut matcher = Matcher::new();
    let mut tail = 0;
    let mut head = WINDOW - LOOKAHEAD;

    let mut remaining = data.len().min(LOOKAHEAD);
    let (lookahead, input) = data.split_at(remaining);
    let mut input = input.iter();
    matcher.window[head..head + remaining].copy_from_slice(lookahead);

    for offset in 1..=LOOKAHEAD {
        matcher.insert(head - offset);
    }
    matcher.insert(head);

    while remaining > 0 {
        let mut length = matcher.match_length.min(remaining);
        if length <= THRESHOLD {
            length = 1;
            tree.encode(&mut writer, usize::from(matcher.window[head]));
        } else {
            tree.encode(&mut writer, LENGTH_BASE + length);
            encode_distance(&mut writer, matcher.match_distance);
        }

        for _ in 0..length {
            matcher.remove(tail);
            if let Some(&byte) = input.next() {
                matcher.window[tail] = byte;
                // The copy past the end lets matches cross the window border.
                if tail < LOOKAHEAD - 1 {
                    matcher.window[tail + WINDOW] = byte;
                }
            } else {
                remaining -= 1;
            }
            tail = (tail + 1) & WINDOW_MASK;
            head = (head + 1) & WINDOW_MASK;
            if remaining > 0 {
                matcher.insert(head);
            }
        }
    }
    writer.finish()
}

/// Upper 6 bits of a match distance use a fixed prefix code, lower 6 bits are
/// stored as is.
struct DistanceCode {
    length: [u8; 64],
    code: [u8; 64],
    decode: [u8; 256],
}

static DISTANCE: DistanceCode = DistanceCode::new();

impl DistanceCode {
    const fn new() -> Self {
        // Code length and number of codes that have it.
        const LENGTHS: [(u8, usize); 6] = [(3, 1), (4, 3), (5, 8), (6, 12), (7, 24), (8, 16)];

        let mut result = Self {
            length: [0; 64],
            code: [0; 64],
            decode: [0; 256],
        };
        let mut value = 0;
        let mut code = 0;
        let mut group = 0;
        while group < LENGTHS.len() {
            let (length, count) = LENGTHS[group];
            let mut index = 0;
            while index < count {
                result.length[value] = length;
                result.code[value] = code as u8;
                let next = code + (1 << (8 - length));
                while code < next {
                    result.decode[code] = value as u8;
                    code += 1;
                }
                value += 1;
                index += 1;
            }
            group += 1;
        }
        result
    }
}

fn encode_distance(writer: &mut BitWriter, distance: usize) {
    let upper = distance >> 6;
    writer.put(
        u32::from(DISTANCE.length[upper]),
        u32::from(DISTANCE.code[upper]) << 8,
    );
    writer.put(6, ((distance & 0x3F) << 10) as u32);
}

fn decode_distance(reader: &mut BitReader) -> usize {
    let mut bits = usize::from(reader.byte());
    let upper = usize::from(DISTANCE.decode[bits]);
    for _ in 2..DISTANCE.length[upper] {
        bits = (bits << 1) + reader.bit();
    }
    (upper << 6) | (bits & 0x3F)
}

/// Adaptive Huffman tree. Nodes are sorted by frequency, siblings are adjacent.
struct HuffmanTree {
    /// The extra last item is a sentinel for `update`.
    frequency: [u32; TREE_SIZE + 1],
    /// Items from `TREE_SIZE` up are leaves of symbols.
    parent: [u16; TREE_SIZE + SYMBOLS],
    /// First child of a node, or `TREE_SIZE` plus a symbol for a leaf.
    child: [u16; TREE_SIZE],
}

impl HuffmanTree {
    fn new() -> Self {
        let mut tree = Self {
            frequency: [1; TREE_SIZE + 1],
            parent: [0; TREE_SIZE + SYMBOLS],
            child: [0; TREE_SIZE],
        };
        for symbol in 0..SYMBOLS {
            tree.child[symbol] = (symbol + TREE_SIZE) as u16;
            tree.parent[symbol + TREE_SIZE] = symbol as u16;
        }
        for node in SYMBOLS..TREE_SIZE {
            let first = (node - SYMBOLS) * 2;
            tree.frequency[node] = tree.frequency[first] + tree.frequency[first + 1];
            tree.child[node] = first as u16;
            tree.parent[first] = node as u16;
            tree.parent[first + 1] = node as u16;
        }
        tree.frequency[TREE_SIZE] = 0xFFFF;
        tree
    }

    fn encode(&mut self, writer: &mut BitWriter, symbol: usize) {
        let mut code = 0;
        let mut length = 0;
        let mut node = usize::from(self.parent[symbol + TREE_SIZE]);
        while node != ROOT {
            code >>= 1;
            if node & 1 != 0 {
                code += 0x8000;
            }
            length += 1;
            node = usize::from(self.parent[node]);
        }
        writer.put(length, code);
        self.update(symbol);
    }

    fn decode(&mut self, reader: &mut BitReader) -> usize {
        let mut node = usize::from(self.child[ROOT]);
        while node < TREE_SIZE {
            node = usize::from(self.child[node + reader.bit()]);
        }
        let symbol = node - TREE_SIZE;
        self.update(symbol);
        symbol
    }

    /// Counts one more use of `symbol` and restores the order of nodes.
    fn update(&mut self, symbol: usize) {
        if self.frequency[ROOT] == MAX_FREQUENCY {
            self.rebuild();
        }

        let mut node = usize::from(self.parent[symbol + TREE_SIZE]);
        loop {
            self.frequency[node] += 1;
            let frequency = self.frequency[node];

            if frequency > self.frequency[node + 1] {
                let mut other = node + 1;
                while frequency > self.frequency[other + 1] {
                    other += 1;
                }
                self.frequency.swap(node, other);
                self.child.swap(node, other);
                self.adopt(node);
                self.adopt(other);
                node = other;
            }

            node = usize::from(self.parent[node]);
            if node == 0 {
                break;
            }
        }
    }

    /// Halves all frequencies and builds the tree again.
    fn rebuild(&mut self) {
        let mut leaves = 0;
        for node in 0..TREE_SIZE {
            if usize::from(self.child[node]) >= TREE_SIZE {
                self.frequency[leaves] = self.frequency[node].div_ceil(2);
                self.child[leaves] = self.child[node];
                leaves += 1;
            }
        }

        for end in SYMBOLS..TREE_SIZE {
            let first = (end - SYMBOLS) * 2;
            let frequency = self.frequency[first] + self.frequency[first + 1];
            let mut place = end;
            while frequency < self.frequency[place - 1] {
                place -= 1;
            }
            self.frequency.copy_within(place..end, place + 1);
            self.frequency[place] = frequency;
            self.child.copy_within(place..end, place + 1);
            self.child[place] = first as u16;
        }

        for node in 0..TREE_SIZE {
            self.adopt(node);
        }
    }

    /// Points children of `node` back to it.
    fn adopt(&mut self, node: usize) {
        let child = usize::from(self.child[node]);
        self.parent[child] = node as u16;
        if child < TREE_SIZE {
            self.parent[child + 1] = node as u16;
        }
    }
}

/// Binary search trees over the window, one per first byte of a string.
struct Matcher {
    window: [u8; WINDOW + LOOKAHEAD],
    left: [u16; WINDOW + 1],
    /// Items above `NIL` are roots of the trees.
    right: [u16; WINDOW + 257],
    parent: [u16; WINDOW + 1],
    match_distance: usize,
    match_length: usize,
}

/// Absent node.
const NIL: u16 = WINDOW as u16;

impl Matcher {
    fn new() -> Self {
        let mut window = [0; WINDOW + LOOKAHEAD];
        window[..WINDOW - LOOKAHEAD].fill(b' ');
        Self {
            window,
            left: [NIL; WINDOW + 1],
            right: [NIL; WINDOW + 257],
            parent: [NIL; WINDOW + 1],
            match_distance: 0,
            match_length: 0,
        }
    }

    /// Adds the string at `node` and finds its longest match.
    fn insert(&mut self, node: usize) {
        self.left[node] = NIL;
        self.right[node] = NIL;
        self.match_length = 0;

        let mut other = WINDOW + 1 + usize::from(self.window[node]);
        let mut go_right = true;
        loop {
            let branch = if go_right {
                &mut self.right[other]
            } else {
                &mut self.left[other]
            };
            if *branch == NIL {
                *branch = node as u16;
                self.parent[node] = other as u16;
                return;
            }
            other = usize::from(*branch);

            let string = &self.window[node + 1..node + LOOKAHEAD];
            let candidate = &self.window[other + 1..other + LOOKAHEAD];
            let difference = string.iter().zip(candidate).position(|(a, b)| a != b);
            go_right = difference.is_none_or(|index| string[index] > candidate[index]);
            let length = difference.map_or(LOOKAHEAD, |index| index + 1);

            if length > THRESHOLD {
                let distance = (node.wrapping_sub(other) & WINDOW_MASK) - 1;
                if length > self.match_length {
                    self.match_length = length;
                    self.match_distance = distance;
                    if length == LOOKAHEAD {
                        break;
                    }
                } else if length == self.match_length {
                    self.match_distance = self.match_distance.min(distance);
                }
            }
        }

        // The strings are equal, so the new one takes the place of the old one.
        let (left, right) = (self.left[other], self.right[other]);
        self.left[node] = left;
        self.right[node] = right;
        self.parent[usize::from(left)] = node as u16;
        self.parent[usize::from(right)] = node as u16;
        self.replace(other, node as u16);
    }

    fn remove(&mut self, node: usize) {
        if self.parent[node] == NIL {
            return;
        }

        let (left, right) = (self.left[node], self.right[node]);
        let heir = if right == NIL {
            left
        } else if left == NIL {
            right
        } else {
            let mut heir = left;
            if self.right[usize::from(heir)] != NIL {
                while self.right[usize::from(heir)] != NIL {
                    heir = self.right[usize::from(heir)];
                }
                let orphan = self.left[usize::from(heir)];
                let parent = self.parent[usize::from(heir)];
                self.right[usize::from(parent)] = orphan;
                self.parent[usize::from(orphan)] = parent;
                self.left[usize::from(heir)] = left;
                self.parent[usize::from(left)] = heir;
            }
            self.right[usize::from(heir)] = right;
            self.parent[usize::from(right)] = heir;
            heir
        };
        self.replace(node, heir);
    }

    /// Links `heir` to the parent of `node` and detaches `node`.
    fn replace(&mut self, node: usize, heir: u16) {
        let parent = self.parent[node];
        self.parent[usize::from(heir)] = parent;
        let parent = usize::from(parent);
        if usize::from(self.right[parent]) == node {
            self.right[parent] = heir;
        } else {
            self.left[parent] = heir;
        }
        self.parent[node] = NIL;
    }
}

struct BitReader<'a> {
    input: core::slice::Iter<'a, u8>,
    buffer: u32,
    length: u32,
}

impl<'a> BitReader<'a> {
    fn new(input: &'a [u8]) -> Self {
        Self {
            input: input.iter(),
            buffer: 0,
            length: 0,
        }
    }

    fn fill(&mut self) {
        while self.length <= 8 {
            let byte = self.input.next().copied().unwrap_or(0);
            self.buffer |= u32::from(byte) << (8 - self.length);
            self.length += 8;
        }
    }

    fn bit(&mut self) -> usize {
        self.fill();
        let bit = (self.buffer >> 15) & 1;
        self.buffer <<= 1;
        self.length -= 1;
        bit as usize
    }

    fn byte(&mut self) -> u8 {
        self.fill();
        let byte = (self.buffer >> 8) as u8;
        self.buffer <<= 8;
        self.length -= 8;
        byte
    }
}

struct BitWriter {
    output: Vec<u8>,
    buffer: u32,
    length: u32,
}

impl BitWriter {
    fn new(output: Vec<u8>) -> Self {
        Self {
            output,
            buffer: 0,
            length: 0,
        }
    }

    /// Writes `length` upper bits of the 16-bit `code`.
    fn put(&mut self, length: u32, code: u32) {
        self.buffer |= code >> self.length;
        self.length += length;
        if self.length >= 8 {
            self.output.push((self.buffer >> 8) as u8);
            self.length -= 8;
            if self.length >= 8 {
                self.output.push(self.buffer as u8);
                self.length -= 8;
                self.buffer = code << (length - self.length);
            } else {
                self.buffer <<= 8;
            }
        }
    }

    fn finish(mut self) -> Vec<u8> {
        if self.length > 0 {
            self.output.push((self.buffer >> 8) as u8);
        }
        self.output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_data::{Generator, fnv1a, generate};

    /// Kind, length and seed of data, then results of the C++ code as pairs of
    /// length and hash: packed data, then unpacked damaged and truncated data.
    #[rustfmt::skip]
    const EXPECTED: &[(&str, usize, u32, [(usize, u64); 3])] = &[
        ("random", 1, 1, [(5, 0xD80D78AEA7DC9350), (1, 0xAF643A4C86028C46), (1, 0xAF63E94C860202A3)]),
        ("random", 2, 2, [(6, 0x9188EB6005E664A6), (2, 0x0A1F9307B68E8F65), (2, 0x09754E07B5FD9A28)]),
        ("random", 3, 3, [(7, 0x3A4454A0286A5C42), (42, 0xB2B9857E7672112F), (61, 0x7AE0BAA55E709FBA)]),
        ("words", 59, 4, [(53, 0x05959E0173E1D1EE), (101, 0xADE5F7D24E7CC754), (75, 0xB5ED3C4F2D5625B4)]),
        ("words", 60, 5, [(50, 0x902C6D96E238656A), (74, 0x9CC5EC34E132B945), (80, 0x7B4376B904BA4698)]),
        ("words", 61, 6, [(53, 0x9F34733A7DCCE1E3), (72, 0x85B2E04F86749DB6), (76, 0x3783EA955259EA84)]),
        ("runs", 4095, 7, [(173, 0xD9F277664E73BA4D), (4103, 0xC74D92CCE83E5F35), (4101, 0x9D2357A6AC6E19EF)]),
        ("runs", 4096, 8, [(158, 0x77AA9767FF7F058A), (4108, 0x022621C39E8713C2), (4109, 0x184FEC21F77A421D)]),
        ("runs", 4097, 9, [(153, 0xAA15EEDECB5CD5BF), (4097, 0x6CCFFBBEA0BB1B02), (4100, 0x3AFE1729C83A7860)]),
        ("random", 5000, 10, [(5097, 0x8EEECA1DEEAB998A), (5000, 0x04F916FD8E178F29), (5012, 0x5CF0BD5E5BAD2F91)]),
        ("words", 56158, 11, [(5571, 0x2C3558C2FA96439B), (56164, 0x63609BEADBEB9217), (56179, 0xDD7EDB5435F7544E)]),
        ("words", 300000, 12, [(28591, 0x539C84F74672C339), (300006, 0x8DE25E6C43897AF8), (300000, 0xDA0EA7E2F76C0349)]),
        ("random", 100000, 13, [(100231, 0x65547687FA31C7D6), (100033, 0x33C4B34017A7A75E), (100000, 0x37C2CC6F6A636D89)]),
        ("runs", 300000, 14, [(8315, 0xF8ADCCB29CA392A6), (300057, 0xF71C971B5736C519), (300043, 0xF3887C00E369C005)]),
        ("skewed", 400000, 15, [(135027, 0x93FFBCAB4C3CA533), (400000, 0x0B6AB0056D4BAAA1), (400000, 0x0076507BA41FF172)]),
    ];

    #[test]
    fn matches_original() {
        for &(kind, length, seed, expected) in EXPECTED {
            let data = generate(kind, length, seed);
            let packed = compress(&data);
            assert_eq!(decompress(&packed, Some(length as u32)), Some(data));

            let mut damaged = packed.clone();
            let mut generator = Generator(seed + 1000);
            for _ in 0..8 {
                let change = 1 + (generator.next() & 0x7F) as u8;
                let index = 4 + generator.next() as usize % (damaged.len() - 4);
                damaged[index] ^= change;
            }
            let damaged = decompress(&damaged, None).unwrap();
            let truncated = &packed[..4 + (packed.len() - 4) / 2];
            let truncated = decompress(truncated, None).unwrap();

            let actual = [packed, damaged, truncated].map(|data| (data.len(), fnv1a(&data)));
            assert_eq!(actual, expected, "{kind} {length}");
        }
    }

    #[test]
    fn rejects_empty_and_oversized() {
        assert_eq!(compress(b""), [0; 4]);
        assert_eq!(decompress(&[0; 4], None), None);
        assert_eq!(decompress(&[1, 0], None), None);

        let packed = compress(&generate("words", 100, 1));
        assert_eq!(decompress(&packed, Some(99)), None);
        assert!(decompress(&packed, Some(100)).is_some());
    }
}
