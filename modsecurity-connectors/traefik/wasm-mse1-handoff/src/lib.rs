// SPDX-License-Identifier: Apache-2.0
//! Buffered guest adapter for the existing MSE1 client. No physical HTTP-write
//! acknowledgements or disruptive host-action outcomes are inferred here.
#![deny(unsafe_code)]

pub mod budget;
pub mod config;
pub mod context;
pub mod metadata;
pub mod session;

#[cfg(target_arch = "wasm32")]
mod guest;
#[cfg(target_arch = "wasm32")]
#[allow(unsafe_code)]
mod transport;

#[cfg(target_arch = "wasm32")]
pub use guest::initialize;

/// A bounded adapter failure, without copying HTTP values or native identity.
#[derive(Debug, PartialEq, Eq)]
pub enum AdapterError {
    /// Missing, unknown or invalid trusted configuration.
    Configuration,
    /// Missing or unsupported host metadata.
    Metadata,
    /// The first buffered profile accepts at most 64 KiB per body.
    BodyLimit,
    /// A busy, missing, stale or exhausted guest request context.
    Context,
    /// The host adapter cannot yet prove the requested disruptive action.
    UnsupportedIntervention,
    /// Existing client errors remain explicitly classified and fail closed.
    Client(modsecurity_connector_traefik::engine_request::ClientError),
}

impl From<modsecurity_connector_traefik::engine_request::ClientError> for AdapterError {
    fn from(error: modsecurity_connector_traefik::engine_request::ClientError) -> Self {
        Self::Client(error)
    }
}

/// Explicit limit for this buffered profile, independent of engine body mode.
pub const MAX_BODY: usize = 65_536;
/// Existing MSE1 maximum body chunk; no new wire format is introduced.
pub const MAX_CHUNK: usize = 32_768;

#[cfg(test)]
mod tests;

/// Collects bounded host chunks and wipes the retained buffer when dropped.
pub fn collect_body<I, B>(chunks: I) -> Result<zeroize::Zeroizing<Vec<u8>>, AdapterError>
where
    I: IntoIterator<Item = B>,
    B: AsRef<[u8]>,
{
    let mut body = zeroize::Zeroizing::new(Vec::new());
    for chunk in chunks {
        let chunk = chunk.as_ref();
        if chunk.len() > MAX_BODY - body.len() {
            return Err(AdapterError::BodyLimit);
        }
        body.extend_from_slice(chunk);
    }
    Ok(body)
}
