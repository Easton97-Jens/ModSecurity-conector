//! One final Rust host staticlib; genuine generated SDK ABI only.
#![deny(unsafe_op_in_unsafe_fn)]
#[path = "body/lib.rs"]
pub mod body;
#[path = "control/lib.rs"]
pub mod control;
#[cfg(feature = "native-abi2")]
pub mod core_exports;
#[cfg(feature = "native-abi2")]
pub mod ffi;
#[cfg(not(feature = "native-abi2"))]
#[path = "abi2_hook_logic.rs"]
pub mod hook_logic;
#[cfg(feature = "native-abi2")]
include!(concat!(env!("OUT_DIR"), "/layout_assertions.rs"));

#[cfg(feature = "native-abi2")]
mod provider_type_checks;
