//! Shared ABI proposal: declarations generated from the exact selected SDK.
//! This file neither defines C layouts manually nor executes a C/Go bridge.
#![allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code
)]
pub use crate::ffi::*;

#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
compile_error!("this draft requires the actually inspected Linux/x86_64 SDK producer");

// Current producer contract is the retained Linux/x86_64 large-file SDK.
const _: [(); 8] = [(); std::mem::size_of::<off_t>()];
const _: [(); 8] = [(); std::mem::size_of::<usize>()];
const _: [(); 2] = [(); LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION as usize];
