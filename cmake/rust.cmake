# Rust part of engine: Cargo builds static library, xrCore links it

find_program(CARGO_COMMAND cargo
    HINTS "$ENV{CARGO_HOME}/bin" "$ENV{USERPROFILE}/.cargo/bin" "$ENV{HOME}/.cargo/bin"
)

if(NOT CARGO_COMMAND)
    message(FATAL_ERROR "Cargo is not found. Install Rust from https://rustup.rs and configure project again")
endif()

set(XR_RUST_SOURCE "${CMAKE_SOURCE_DIR}/src/rust")
set(XR_RUST_OUTPUT "${CMAKE_BINARY_DIR}/rust")

if(WIN32)
    if(CMAKE_GENERATOR_PLATFORM MATCHES "[Aa][Rr][Mm]64")
        set(XR_RUST_TARGET "aarch64-pc-windows-msvc")
    else()
        set(XR_RUST_TARGET "x86_64-pc-windows-msvc")
    endif()

    set(XR_RUST_TARGET_ARGS --target ${XR_RUST_TARGET})
    set(XR_RUST_LIBRARY "${XR_RUST_OUTPUT}/${XR_RUST_TARGET}/release/xr_core.lib")
    set(XR_RUST_SYSTEM_LIBRARIES ntdll userenv ws2_32 dbghelp)
else()
    set(XR_RUST_TARGET_ARGS)
    set(XR_RUST_LIBRARY "${XR_RUST_OUTPUT}/release/libxr_core.a")
    set(XR_RUST_SYSTEM_LIBRARIES pthread m ${CMAKE_DL_LIBS})
endif()

file(GLOB_RECURSE XR_RUST_FILES CONFIGURE_DEPENDS "${XR_RUST_SOURCE}/xr_core/src/*.rs")

# All engine configurations use optimized Rust code
add_custom_command(
    OUTPUT "${XR_RUST_LIBRARY}"
    COMMAND "${CARGO_COMMAND}" build --release --locked ${XR_RUST_TARGET_ARGS} --target-dir "${XR_RUST_OUTPUT}"
    DEPENDS ${XR_RUST_FILES}
        "${XR_RUST_SOURCE}/Cargo.toml"
        "${XR_RUST_SOURCE}/Cargo.lock"
        "${XR_RUST_SOURCE}/xr_core/Cargo.toml"
    WORKING_DIRECTORY "${XR_RUST_SOURCE}"
    COMMENT "Building Rust code"
    VERBATIM
)

add_custom_target(xrCoreRustBuild DEPENDS "${XR_RUST_LIBRARY}")
set_target_properties(xrCoreRustBuild PROPERTIES FOLDER "Engine/Pre Build")

add_library(xrCoreRust STATIC IMPORTED GLOBAL)
add_dependencies(xrCoreRust xrCoreRustBuild)
set_target_properties(xrCoreRust PROPERTIES
    IMPORTED_LOCATION "${XR_RUST_LIBRARY}"
    INTERFACE_LINK_LIBRARIES "${XR_RUST_SYSTEM_LIBRARIES}"
)
