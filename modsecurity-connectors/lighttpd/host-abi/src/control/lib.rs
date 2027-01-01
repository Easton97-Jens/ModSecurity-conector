#![deny(unsafe_op_in_unsafe_fn)]
#[cfg(feature = "native-abi2")]
pub mod native;
pub mod policy;
#[cfg(test)]
mod tests;
