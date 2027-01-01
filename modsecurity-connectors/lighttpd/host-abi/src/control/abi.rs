#![allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code
)]
pub use crate::ffi::*;
#[cfg(not(all(target_os = "linux", target_arch = "x86_64")))]
compile_error!("the inspected SDK contract is Linux/x86_64");
const _: [(); 8] = [(); std::mem::size_of::<off_t>()];
const _: [(); 2] = [(); LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION as usize];
const _: [(); 0] = [(); MSCONNECTOR_SELECTED_DEBUG_REQUEST_SET_STATE as usize];
const _: [(); cfg!(feature = "host-splice") as usize] =
    [(); MSCONNECTOR_SELECTED_HAVE_SPLICE as usize];
