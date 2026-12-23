//! C ABI for the engine. Keep in sync with `src/xrCore/RustBridge.h`.

use crate::{crc32, lzhuf, trivial_encryptor};

/// Engine allocator. The engine frees returned buffers with `xr_free`.
type Allocate = unsafe extern "C" fn(size: usize) -> *mut u8;

/// # Safety
/// `data` must be valid for reads of `size` bytes. It can be null if `size` is 0.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xr_rs_crc32(
    data: *const u8,
    size: usize,
    seed: u32,
    allow_sse42: bool,
) -> u32 {
    // SAFETY: guaranteed by the caller.
    crc32::crc32(unsafe { bytes(data, size) }, seed, allow_sse42)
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

/// Returns `false` if there is no memory for the result.
///
/// # Safety
/// `source` must be valid for reads of `size` bytes, `result` and `result_size`
/// must be valid for writes, and `allocate` must return null or a buffer of the
/// requested size.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xr_rs_lzhuf_compress(
    source: *const u8,
    size: usize,
    allocate: Allocate,
    result: *mut *mut u8,
    result_size: *mut u32,
) -> bool {
    // SAFETY: guaranteed by the caller.
    unsafe {
        let output = lzhuf::compress(bytes(source, size));
        hand_over(&output, allocate, result, result_size)
    }
}

/// Returns `false` and leaves the result untouched if the data is empty or its
/// unpacked size exceeds `limit`. A `limit` of -1 means no limit.
///
/// # Safety
/// Same as for `xr_rs_lzhuf_compress`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn xr_rs_lzhuf_decompress(
    source: *const u8,
    size: usize,
    limit: i32,
    allocate: Allocate,
    result: *mut *mut u8,
    result_size: *mut u32,
) -> bool {
    let limit = (limit != -1).then_some(limit as u32);
    // SAFETY: guaranteed by the caller.
    unsafe {
        lzhuf::decompress(bytes(source, size), limit)
            .is_some_and(|output| hand_over(&output, allocate, result, result_size))
    }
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
    unsafe { std::slice::from_raw_parts(data, size) }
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
        std::ptr::copy(source, destination, size);
        std::slice::from_raw_parts_mut(destination, size)
    }
}

/// Copies `output` to memory owned by the engine.
///
/// # Safety
/// `result` and `result_size` must be valid for writes, and `allocate` must
/// return null or a buffer of the requested size.
unsafe fn hand_over(
    output: &[u8],
    allocate: Allocate,
    result: *mut *mut u8,
    result_size: *mut u32,
) -> bool {
    // SAFETY: guaranteed by the caller. The new buffer does not overlap `output`.
    unsafe {
        let buffer = allocate(output.len());
        if buffer.is_null() {
            return false;
        }
        std::ptr::copy_nonoverlapping(output.as_ptr(), buffer, output.len());
        *result = buffer;
        *result_size = output.len() as u32;
    }
    true
}
