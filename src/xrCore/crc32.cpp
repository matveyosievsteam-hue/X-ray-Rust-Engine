#include "stdafx.h"
#include "RustBridge.h"

u32 crc32(const void* P, size_t len)
{
	return crc32(P, len, 0);
}

u32 crc32(const void* P, size_t len, u32 starting_crc)
{
	return xr_rs_crc32(static_cast<const u8*>(P), len, starting_crc, CPU::ID.hasFeature(CPUFeature::SSE42));
}

u32 path_crc32(const char* path, size_t len)
{
	return xr_rs_path_crc32(reinterpret_cast<const u8*>(path), len);
}
