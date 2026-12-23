//! C ABI for the engine. Keep in sync with `src/xrCore/RustBridge.h`.

use alloc::boxed::Box;
use alloc::vec::Vec;

use crate::{crc32, lzhuf, trivial_encryptor};

/// # Safety
/// `data` must be valid for reads of `size` bytes. It can be null if `size` is 0.
/// `use_sse42` requires a processor with SSE4.2.
#[unsafe(no_mangle)]
#[cfg_attr(not(target_arch = "x86_64"), allow(unused_variables))]
pub unsafe extern "C" fn xr_rs_crc32(
    data: *const u8,
    size: usize,
    seed: u32,
    use_sse42: bool,
) -> u32 {
    // SAFETY: guaranteed by the caller.
    let data = unsafe { bytes(data, size) };
    #[cfg(target_arch = "x86_64")]
    if use_sse42 {
        // SAFETY: guaranteed by the caller.
        return unsafe { crc32::crc32_sse42(data, seed) };
    }
    crc32::crc32(data, seed)
}

/// # Safety
/// `path` must be valid for reads of `size` bytes. It can be null if `size` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xr_rs_path_crc32(path: *const u8, size: usize) -> u32 {
    // SAFETY: guaranteed by the caller.
    crc32::path_crc32(unsafe { bytes(path, size) })
}

/// # Safety
/// `source` must be valid for reads and `destination` for writes of `size`
/// bytes. They can be the same buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xr_rs_trivial_encode(
    source: *const u8,
    size: usize,
    destination: *mut u8,
    russian_key: bool,
) {
    // SAFETY: guaranteed by the caller.
    let data = unsafe { copy(source, size, destination) };
    cipher(russian_key).encode(data);
}

/// # Safety
/// Same as for `xr_rs_trivial_encode`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xr_rs_trivial_decode(
    source: *const u8,
    size: usize,
    destination: *mut u8,
    russian_key: bool,
) {
    // SAFETY: guaranteed by the caller.
    let data = unsafe { copy(source, size, destination) };
    cipher(russian_key).decode(data);
}

/// The caller frees the result with `xr_free`.
///
/// # Safety
/// `source` must be valid for reads of `size` bytes, `result` and `result_size`
/// must be valid for writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xr_rs_lzhuf_compress(
    source: *const u8,
    size: usize,
    result: *mut *mut u8,
    result_size: *mut u32,
) {
    // SAFETY: guaranteed by the caller.
    unsafe { hand_over(lzhuf::compress(bytes(source, size)), result, result_size) }
}

/// Returns `false` and leaves the result untouched if the data is empty or its
/// unpacked size exceeds `limit`. A `limit` of -1 means no limit. The caller
/// frees the result with `xr_free`.
///
/// # Safety
/// Same as for `xr_rs_lzhuf_compress`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xr_rs_lzhuf_decompress(
    source: *const u8,
    size: usize,
    limit: i32,
    result: *mut *mut u8,
    result_size: *mut u32,
) -> bool {
    let limit = (limit != -1).then_some(limit as u32);
    // SAFETY: guaranteed by the caller.
    let output = lzhuf::decompress(unsafe { bytes(source, size) }, limit);
    let Some(output) = output else {
        return false;
    };
    // SAFETY: guaranteed by the caller.
    unsafe { hand_over(output, result, result_size) };
    true
}

fn cipher(russian_key: bool) -> &'static trivial_encryptor::Cipher {
    if russian_key {
        &trivial_encryptor::RUSSIAN
    } else {
        &trivial_encryptor::WORLDWIDE
    }
}

/// # Safety
/// `data` must be valid for reads of `size` bytes. It can be null if `size` is 0.
unsafe fn bytes<'a>(data: *const u8, size: usize) -> &'a [u8] {
    if size == 0 {
        return &[];
    }
    // SAFETY: guaranteed by the caller.
    unsafe { core::slice::from_raw_parts(data, size) }
}

/// Copies `source` to `destination` and returns the copy.
///
/// # Safety
/// `source` must be valid for reads and `destination` for writes of `size` bytes.
unsafe fn copy<'a>(source: *const u8, size: usize, destination: *mut u8) -> &'a mut [u8] {
    if size == 0 {
        return &mut [];
    }
    // SAFETY: guaranteed by the caller. `copy` allows the buffers to overlap.
    unsafe {
        core::ptr::copy(source, destination, size);
        core::slice::from_raw_parts_mut(destination, size)
    }
}

/// Passes ownership of `output` to the engine. This works because Rust uses the
/// engine allocator.
///
/// # Safety
/// `result` and `result_size` must be valid for writes.
unsafe fn hand_over(output: Vec<u8>, result: *mut *mut u8, result_size: *mut u32) {
    let output = Box::leak(output.into_boxed_slice());
    // SAFETY: guaranteed by the caller.
    unsafe {
        *result = output.as_mut_ptr();
        *result_size = output.len() as u32;
    }
}
