#include "stdafx.h"
#include "trivial_encryptor.h"
#include "RustBridge.h"

trivial_encryptor g_trivial_encryptor;

void trivial_encryptor::encode(const void* source, const u32& source_size, void* destination, key_flag what /*= key_flag::worldwide*/)
{
    xr_rs_trivial_encode(static_cast<const u8*>(source), source_size, static_cast<u8*>(destination), what == key_flag::russian);
}

void trivial_encryptor::decode(const void* source, const u32& source_size, void* destination, key_flag what /*= key_flag::worldwide*/)
{
    xr_rs_trivial_decode(static_cast<const u8*>(source), source_size, static_cast<u8*>(destination), what == key_flag::russian);
}
