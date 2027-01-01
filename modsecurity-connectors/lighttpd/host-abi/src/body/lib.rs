//! Actual Rust body/file/dechunk implementation package; not host qualification.
#![deny(unsafe_op_in_unsafe_fn)]
/// A policy response already handled by the original owner is not an I/O error.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fault {
    Handled,
    Hook,
    Host,
    Io,
    Wire,
    HeaderChars,
    HeaderLong,
    Overflow,
    Range,
}
pub mod decoder;
#[cfg(feature = "native-abi2")]
pub mod native;
pub mod ranges;
#[cfg(test)]
mod tests;
