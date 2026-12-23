#pragma once

// C ABI of Rust code. Keep in sync with src/rust/xr_core/src/ffi.rs

extern "C"
{
	u32 xr_rs_crc32(const u8* data, size_t size, u32 seed, bool use_sse42);
	u32 xr_rs_path_crc32(const u8* path, size_t size);

	void xr_rs_trivial_encode(const u8* source, size_t size, u8* destination, bool russian_key);
	void xr_rs_trivial_decode(const u8* source, size_t size, u8* destination, bool russian_key);

	// Free results with xr_free
	void xr_rs_lzhuf_compress(const u8* source, size_t size, u8** result, u32* result_size);
	bool xr_rs_lzhuf_decompress(const u8* source, size_t size, s32 limit, u8** result, u32* result_size);
}
