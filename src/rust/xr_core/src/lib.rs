//! Rust part of `xrCore`.
//!
//! C++ code calls it through the C ABI declared in `src/xrCore/RustBridge.h`.
//!
//! The crate does not use `std`: on Windows it needs functions that Windows 7
//! does not have, and the engine still supports Windows 7.

#![no_std]

extern crate alloc;
#[cfg(test)]
extern crate std;

mod crc32;
mod ffi;
mod lzhuf;
#[cfg(not(test))]
mod runtime;
mod trivial_encryptor;

#[cfg(test)]
mod test_data;
