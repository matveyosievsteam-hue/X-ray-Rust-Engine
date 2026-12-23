#pragma once

class XRCORE_API trivial_encryptor
{
public:
    enum class key_flag
    {
        russian,
        worldwide
    };

    void encode(const void* source, const u32& source_size, void* destination, key_flag what = key_flag::worldwide);
    void decode(const void* source, const u32& source_size, void* destination, key_flag what = key_flag::worldwide);
};

extern XRCORE_API trivial_encryptor g_trivial_encryptor;
