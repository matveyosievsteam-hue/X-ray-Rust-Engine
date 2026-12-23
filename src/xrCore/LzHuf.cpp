#include "stdafx.h"
#include "lzhuf.h"
#include "RustBridge.h"

#include <fcntl.h>

static u8* RustAllocate(size_t size)
{
	return static_cast<u8*>(xr_malloc(size));
}

unsigned _writeLZ(int hf, void* d, unsigned size)
{
	u8* packed = nullptr;
	unsigned packed_size = 0;
	_compressLZ(&packed, &packed_size, d, size);

	_write(hf, packed, packed_size);
	xr_free(packed);
	return packed_size;
}

void _compressLZ(u8** dest, unsigned* dest_sz, void* src, unsigned src_sz)
{
	const bool success = xr_rs_lzhuf_compress(static_cast<const u8*>(src), src_sz, RustAllocate, dest, dest_sz);
	R_ASSERT(success);
}

bool _decompressLZ(u8** dest, unsigned* dest_sz, void* src, unsigned src_sz, int total_size /*= -1*/)
{
	return xr_rs_lzhuf_decompress(static_cast<const u8*>(src), src_sz, total_size, RustAllocate, dest, dest_sz);
}

unsigned _readLZ(int hf, void*& d, unsigned size)
{
	u8* packed = static_cast<u8*>(xr_malloc(size));
	_read(hf, packed, size);

	u8* unpacked = nullptr;
	unsigned unpacked_size = 0;
	_decompressLZ(&unpacked, &unpacked_size, packed, size, -1);
	xr_free(packed);

	d = unpacked;
	return unpacked_size;
}
