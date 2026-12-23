"""Checks that the built xrCore.dll reaches Rust code and returns correct results.

Calls functions exported by the DLL and compares results with the original
C++ code. Usage: check_xrcore_dll.py <directory with xrCore.dll>
"""

import ctypes
import os
import sys
from ctypes import POINTER, byref, c_bool, c_int, c_size_t, c_ubyte, c_uint32, c_void_p
from pathlib import Path

WORDS = [
    b"stalker ",
    b"zone\n",
    b"[section]\r\n",
    b"visual = ",
    b"anomaly",
    b"artefact_",
    b"0.05, ",
    b"$game_data$\\",
]
RUSSIAN, WORLDWIDE = 0, 1


def generate(kind, length, seed):
    """Same generator as in src/rust/xr_core/src/test_data.rs"""
    data = bytearray()
    while len(data) < length:
        seed = (seed * 1664525 + 1013904223) & 0xFFFFFFFF
        value = seed >> 16
        if kind == "random":
            data.append(value & 0xFF)
        else:
            data += WORDS[value & 7]
    return bytes(data[:length])


def fnv1a(data):
    value = 0xCBF29CE484222325
    for byte in data:
        value = ((value ^ byte) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return value


def check(name, actual, expected):
    if actual != expected:
        sys.exit(f"{name}: got {actual!r}, expected {expected!r}")
    print(f"{name}: OK")


def main():
    directory = Path(sys.argv[1]).resolve()
    os.add_dll_directory(str(directory))
    core = ctypes.CDLL(str(directory / "xrCore.dll"))

    def function(symbol, result, *arguments):
        pointer = getattr(core, symbol)
        pointer.restype = result
        pointer.argtypes = arguments
        return pointer

    crc32 = function("?crc32@@YAIPEBX_K@Z", c_uint32, c_void_p, c_size_t)
    crc32_from = function("?crc32@@YAIPEBX_KI@Z", c_uint32, c_void_p, c_size_t, c_uint32)
    path_crc32 = function("?path_crc32@@YAIPEBD_K@Z", c_uint32, c_void_p, c_size_t)
    output = POINTER(POINTER(c_ubyte))
    compress = function(
        "?_compressLZ@@YAXPEAPEAEPEAIPEAXI@Z",
        None, output, POINTER(c_uint32), c_void_p, c_uint32,
    )
    decompress = function(
        "?_decompressLZ@@YA_NPEAPEAEPEAIPEAXIH@Z",
        c_bool, output, POINTER(c_uint32), c_void_p, c_uint32, c_int,
    )
    cipher = [
        function(
            f"?{name}@trivial_encryptor@@QEAAXPEBXAEBIPEAXW4key_flag@1@@Z",
            None, c_void_p, c_void_p, POINTER(c_uint32), c_void_p, c_int,
        )
        for name in ("encode", "decode")
    ]
    encryptor = ctypes.addressof(
        c_ubyte.in_dll(core, "?g_trivial_encryptor@@3Vtrivial_encryptor@@A")
    )

    # Rust std would add this import, and Windows 7 could not load the DLL.
    imported = b"api-ms-win-core-synch-l1-2-0" in (directory / "xrCore.dll").read_bytes()
    check("import of Windows 8 functions", imported, False)

    # GitHub runners have SSE4.2, so this is the hardware variant.
    data = generate("random", 65537, 10)
    check("crc32", hex(crc32(data, len(data))), "0x5052e80b")
    data = generate("words", 1000, 9)
    check("crc32 with seed", hex(crc32_from(data, len(data), 0xDEADBEEF)), "0x2d998dd6")
    path = b"gamedata\\configs/system.ltx"
    check("path_crc32", hex(path_crc32(path, len(path))), "0xea84dd48")

    source = generate("words", 300000, 12)
    result, size = POINTER(c_ubyte)(), c_uint32()
    compress(byref(result), byref(size), source, len(source))
    packed = ctypes.string_at(result, size.value)
    check("compress", (len(packed), hex(fnv1a(packed))), (28591, "0x539c84f74672c339"))

    success = decompress(byref(result), byref(size), packed, len(packed), len(source))
    check("decompress", (success, ctypes.string_at(result, size.value) == source), (True, True))
    success = decompress(byref(result), byref(size), packed, len(packed), len(source) - 1)
    check("decompress with limit", success, False)

    for key, name, expected in (
        (RUSSIAN, "russian", "367200ac14bf6edd"),
        (WORLDWIDE, "worldwide", "a247faef5b3dda9c"),
    ):
        # The engine works in place, so the buffer is both source and destination.
        buffer = ctypes.create_string_buffer(bytes(range(8)), 8)
        length = c_uint32(8)
        cipher[0](encryptor, buffer, byref(length), buffer, key)
        check(f"encode with {name} key", buffer.raw.hex(), expected)
        cipher[1](encryptor, buffer, byref(length), buffer, key)
        check(f"decode with {name} key", buffer.raw, bytes(range(8)))


if __name__ == "__main__":
    main()
