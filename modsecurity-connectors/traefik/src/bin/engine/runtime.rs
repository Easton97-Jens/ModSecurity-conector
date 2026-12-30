// SPDX-License-Identifier: Apache-2.0
//! Actual shared Runtime construction and operator-only scalar observation.

use super::cli::{Args, Mode};
use modsecurity_connector_native_engine::NativeOps;
use modsecurity_core::{
    error::{Error, ErrorCode},
    profile_registry,
    runtime::connector_runtime::{valid_trusted_provenance_text, Runtime, RuntimeConfig},
};
use std::{
    env,
    io::{self, Write},
    path::PathBuf,
};

pub(super) fn failure(code: ErrorCode, message: &'static str) -> Error {
    Error::with(code, message, "traefik_engine_service")
}

pub(super) fn load(args: &Args) -> Result<Runtime<NativeOps>, Error> {
    let mut runtime = if args.mode == Mode::Legacy {
        let rules = env::var("TRAEFIK_ENGINE_RULES_FILE").map_err(|_| {
            failure(
                ErrorCode::InvalidConfig,
                "legacy rules selection is missing",
            )
        })?;
        let policy = match env::var("TRAEFIK_ENGINE_PHASE4_MODE") {
            Ok(value) => value,
            Err(env::VarError::NotPresent) => "safe".to_owned(),
            Err(_) => {
                return Err(failure(
                    ErrorCode::InvalidConfig,
                    "invalid legacy phase4 mode",
                ))
            }
        };
        let configuration = RuntimeConfig::from_pairs(
            "traefik",
            &[
                ("enabled", "on"),
                ("rules_file", &rules),
                ("request_body_mode", "streaming"),
                ("response_body_mode", "streaming"),
                ("phase4_mode", &policy),
            ],
        )
        .map_err(|_| failure(ErrorCode::InvalidConfig, "legacy config/start failed"))?;
        Runtime::from_configuration(configuration, |_| NativeOps::new("traefik"))
    } else {
        let path = args
            .config
            .as_deref()
            .ok_or_else(|| failure(ErrorCode::InvalidConfig, "config path is missing"))?;
        Runtime::create("traefik", path, |_| NativeOps::new("traefik"))
    }
    .map_err(|_| failure(ErrorCode::InvalidConfig, "config/start failed"))?;
    let profile = *profile_registry::find("traefik-native-uds")
        .ok_or_else(|| failure(ErrorCode::Internal, "canonical native profile is missing"))?;
    if !runtime.set_event_integration_mode("native-traefik-middleware")
        || !runtime.set_transaction_profile(profile)
    {
        return Err(failure(
            ErrorCode::UnsupportedCapability,
            "native profile setup failed",
        ));
    }
    Ok(runtime)
}

pub(super) fn socket(args: &Args) -> Result<PathBuf, Error> {
    if args.mode == Mode::Legacy {
        env::var_os("TRAEFIK_ENGINE_SOCKET")
            .filter(|path| !path.is_empty())
            .map(PathBuf::from)
    } else {
        args.socket.as_ref().map(PathBuf::from)
    }
    .ok_or_else(|| failure(ErrorCode::InvalidConfig, "socket path is missing"))
}

/// Observe only scalar values from this successful Runtime. Never reread its
/// config/rules or turn this receipt into complete configuration/rules proof.
pub(super) fn write_receipt(
    runtime: &Runtime<NativeOps>,
    run_id: Option<&str>,
) -> Result<(), Error> {
    let Some(run_id) = run_id else {
        return Ok(());
    };
    if !valid_trusted_provenance_text(run_id) {
        return Err(failure(
            ErrorCode::InvalidConfig,
            "invalid private run identity",
        ));
    }
    let value = runtime.configuration().snapshot();
    let mut output = io::stdout().lock();
    writeln!(output, concat!(
        "traefik_engine_runtime_config={{\"schema_version\":1,\"run_id\":\"{}\",\"pid\":{},",
        "\"runtime_values_observed\":true,\"full_effective_config_attested\":false,",
        "\"rules_loaded_attested\":false,\"include_closure_attested\":false,\"values\":{{",
        "\"enabled\":{},\"use_error_log\":{},\"request_body_mode\":{},\"response_body_mode\":{},\"phase4_mode\":{},",
        "\"default_block_status\":{},\"default_error_status\":{},\"late_intervention_timeout_ms\":{},",
        "\"max_header_count\":{},\"max_header_name_size\":{},\"max_header_value_size\":{},",
        "\"max_total_header_bytes\":{},\"max_event_json_bytes\":{},",
        "\"response_companion_pending_limit\":{},\"response_companion_total_limit\":{},\"response_companion_ttl_ms\":{}}}}}"),
        run_id, std::process::id(), i32::from(value.enabled), i32::from(value.use_error_log),
        value.request_body_mode as i32, value.response_body_mode as i32, value.phase4_mode as i32,
        value.default_block_status, value.default_error_status, value.late_intervention_timeout_ms,
        value.max_header_count, value.max_header_name_size, value.max_header_value_size,
        value.max_total_header_bytes, value.max_event_json_bytes,
        value.response_companion_pending_limit, value.response_companion_total_limit, value.response_companion_ttl_ms,
    ).and_then(|()| output.flush()).map_err(|_| failure(ErrorCode::Io, "runtime receipt write failed"))
}
