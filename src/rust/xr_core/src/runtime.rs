//! Memory allocation and panics, both handled by the engine.

use core::alloc::{GlobalAlloc, Layout};
use core::ffi::{CStr, c_char, c_void};
use core::fmt::{self, Write};
use core::panic::PanicInfo;

// Defined in `src/xrCore/RustBridge.cpp`.
unsafe extern "C" {
    fn xr_rust_allocate(size: usize) -> *mut c_void;
    fn xr_rust_reallocate(pointer: *mut c_void, size: usize) -> *mut c_void;
    fn xr_rust_free(pointer: *mut c_void);
    fn xr_rust_panic(message: *const c_char) -> !;
}

/// Alignment that the engine allocator guarantees for every block.
const ALIGNMENT: usize = 2 * size_of::<usize>();

struct EngineAllocator;

#[global_allocator]
static ALLOCATOR: EngineAllocator = EngineAllocator;

// SAFETY: the functions behave like `malloc`, `realloc` and `free`, and layouts
// that need a larger alignment are refused.
unsafe impl GlobalAlloc for EngineAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if layout.align() > ALIGNMENT {
            return core::ptr::null_mut();
        }
        // SAFETY: any size is allowed.
        unsafe { xr_rust_allocate(layout.size()).cast() }
    }

    unsafe fn dealloc(&self, pointer: *mut u8, _layout: Layout) {
        // SAFETY: the caller guarantees that the block came from this allocator.
        unsafe { xr_rust_free(pointer.cast()) }
    }

    unsafe fn realloc(&self, pointer: *mut u8, _layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller guarantees that the block came from this allocator.
        unsafe { xr_rust_reallocate(pointer.cast(), size).cast() }
    }
}

/// Reports the panic as a fatal engine error, so it gets into the game log.
#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let mut message = Message::new();
    // Writing never fails, long text is cut.
    let _ = write!(message, "{info}");
    // SAFETY: the message is a valid C string.
    unsafe { xr_rust_panic(message.as_c_str().as_ptr()) }
}

/// Text in a fixed buffer, because memory can be the reason of the panic.
struct Message {
    text: [u8; 512],
    length: usize,
}

impl Message {
    fn new() -> Self {
        Self {
            text: [0; 512],
            length: 0,
        }
    }

    fn as_c_str(&self) -> &CStr {
        CStr::from_bytes_until_nul(&self.text).unwrap_or_default()
    }
}

impl Write for Message {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        // The last byte always stays zero.
        let free = self.text.len() - 1 - self.length;
        let count = text.len().min(free);
        self.text[self.length..self.length + count].copy_from_slice(&text.as_bytes()[..count]);
        self.length += count;
        Ok(())
    }
}
