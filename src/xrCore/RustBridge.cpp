#include "stdafx.h"

// Functions that Rust code needs from engine. See src/rust/xr_core/src/runtime.rs

extern "C"
{
	void* xr_rust_allocate(size_t size)
	{
		return xr_malloc(size);
	}

	void* xr_rust_reallocate(void* pointer, size_t size)
	{
		return xr_realloc(pointer, size);
	}

	void xr_rust_free(void* pointer)
	{
		xr_free(pointer);
	}

	[[noreturn]] void xr_rust_panic(const char* message)
	{
		Debug.fatal(DEBUG_INFO, "%s", message);
		abort();
	}
}
