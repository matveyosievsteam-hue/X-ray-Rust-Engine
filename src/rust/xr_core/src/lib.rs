//! Rust part of `xrCore`.
//!
//! C++ code calls it through the C ABI declared in `src/xrCore/RustBridge.h`.

mod crc32;
mod ffi;
mod lzhuf;
mod trivial_encryptor;

#[cfg(test)]
mod test_data;
