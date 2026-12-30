// SPDX-License-Identifier: Apache-2.0
//! Operator-supplied Unix peer path and actual listener identity.
use crate::AdapterError;
use std::net::IpAddr;

/// The guest cannot derive the local listener endpoint from http-wasm 1.2.0.
/// These fields must describe the real trusted listener, not request headers.
pub struct Config {
    /// Absolute UDS path exported by the native MSE1 service.
    pub unix_path: String,
    /// Actual listener IP, required because the SDK exposes only source_addr.
    pub listener_address: IpAddr,
    /// Actual listener TCP port, never guessed from Host or forwarding headers.
    pub listener_port: u16,
}

impl Config {
    /// Parses the closed three-field configuration. Traefik scalar strings and
    /// JSON integer ports have the same strict positive-u16 interpretation.
    ///
    /// # Errors
    /// Returns Configuration for any missing, oversized or unknown input.
    pub fn parse(bytes: &[u8]) -> Result<Self, AdapterError> {
        if bytes.len() > 4096 {
            return Err(AdapterError::Configuration);
        }
        let value: serde_json::Value =
            serde_json::from_slice(bytes).map_err(|_| AdapterError::Configuration)?;
        let object = value.as_object().ok_or(AdapterError::Configuration)?;
        if object.len() != 3
            || object.keys().any(|key| {
                !matches!(
                    key.as_str(),
                    "unixPath" | "listenerAddress" | "listenerPort"
                )
            })
        {
            return Err(AdapterError::Configuration);
        }
        let path = object["unixPath"]
            .as_str()
            .ok_or(AdapterError::Configuration)?;
        if !valid_unix_path(path) {
            return Err(AdapterError::Configuration);
        }
        let listener_address = object["listenerAddress"]
            .as_str()
            .and_then(|value| value.parse().ok())
            .ok_or(AdapterError::Configuration)?;
        let listener_port = port(&object["listenerPort"])?;
        Ok(Self {
            unix_path: path.to_owned(),
            listener_address,
            listener_port,
        })
    }
}

pub(crate) fn valid_unix_path(path: &str) -> bool {
    path.starts_with('/')
        && path.len() <= 107
        && !path.bytes().any(|byte| byte <= 32 || byte == 127)
}

fn port(value: &serde_json::Value) -> Result<u16, AdapterError> {
    let number = match value {
        serde_json::Value::Number(number) => number.as_u64(),
        serde_json::Value::String(number)
            if !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit()) =>
        {
            number.parse().ok()
        }
        _ => None,
    };
    number
        .and_then(|value| u16::try_from(value).ok())
        .filter(|value| *value != 0)
        .ok_or(AdapterError::Configuration)
}
