//! Exactly one canonical generated host ABI for core/body/control.
// This module contains only unchanged bindgen output from the selected SDK.
// Its generated bitfield helpers follow the existing connector FFI lint scope.
// Keep owned runtime code outside this module so its strict Clippy gates apply.
#![allow(
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    dead_code,
    clippy::all
)]
include!(concat!(env!("OUT_DIR"), "/lighttpd.rs"));
