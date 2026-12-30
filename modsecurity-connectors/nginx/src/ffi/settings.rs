// SPDX-License-Identifier: Apache-2.0
//! Directive callbacks; all argument and pool borrows end before returning.
use super::*;
use modsecurity_core::{config_parser, options::BoolOption};

const SCOPE: ngx_uint_t = (NGX_HTTP_MAIN_CONF | NGX_HTTP_SRV_CONF | NGX_HTTP_LOC_CONF) as _;
const fn command(name: ngx_str_t, kind: ngx_uint_t, tag: usize) -> ngx_command_t {
    ngx_command_t {
        name,
        type_: SCOPE | kind,
        set: Some(set),
        conf: NGX_HTTP_LOC_CONF_OFFSET as _,
        offset: tag,
        post: ptr::null_mut(),
    }
}
pub(super) static mut COMMANDS: [ngx_command_t; 15] = [
    command(ngx::ngx_string!("modsecurity"), NGX_CONF_FLAG as _, 0),
    command(
        ngx::ngx_string!("modsecurity_rules"),
        NGX_CONF_TAKE1 as _,
        1,
    ),
    command(
        ngx::ngx_string!("modsecurity_rules_file"),
        NGX_CONF_TAKE1 as _,
        2,
    ),
    command(
        ngx::ngx_string!("modsecurity_rules_remote"),
        NGX_CONF_TAKE2 as _,
        3,
    ),
    command(
        ngx::ngx_string!("modsecurity_transaction_id"),
        NGX_CONF_TAKE1 as _,
        4,
    ),
    command(
        ngx::ngx_string!("modsecurity_phase4_mode"),
        NGX_CONF_TAKE1 as _,
        5,
    ),
    command(
        ngx::ngx_string!("modsecurity_phase4_log"),
        NGX_CONF_TAKE1 as _,
        6,
    ),
    command(
        ngx::ngx_string!("modsecurity_engine_call_budget_ms"),
        NGX_CONF_TAKE1 as _,
        7,
    ),
    command(
        ngx::ngx_string!("modsecurity_use_error_log"),
        NGX_CONF_FLAG as _,
        8,
    ),
    command(
        ngx::ngx_string!("modsecurity_event_run_id"),
        NGX_CONF_TAKE1 as _,
        9,
    ),
    command(
        ngx::ngx_string!("modsecurity_request_body_mode"),
        NGX_CONF_TAKE1 as _,
        10,
    ),
    command(
        ngx::ngx_string!("modsecurity_response_body_mode"),
        NGX_CONF_TAKE1 as _,
        11,
    ),
    command(
        ngx::ngx_string!("modsecurity_response_spool_dir"),
        NGX_CONF_TAKE1 as _,
        12,
    ),
    command(
        ngx::ngx_string!("modsecurity_response_capture_limit"),
        NGX_CONF_TAKE1 as _,
        13,
    ),
    ngx_command_t::empty(),
];

pub(super) unsafe extern "C" fn merge(
    cf: *mut ngx_conf_t,
    parent: *mut c_void,
    child: *mut c_void,
) -> *mut c_char {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        let (Some(cf), Some(parent), Some(child)) = (
            cf.as_mut(),
            parent.cast::<NgxLocConf>().as_ref(),
            child.cast::<NgxLocConf>().as_mut(),
        ) else {
            return NGX_CONF_ERROR;
        };
        child.inherit(parent);
        if child.runtime_configuration().is_err() {
            return c"invalid ModSecurity scope configuration"
                .as_ptr()
                .cast_mut();
        }
        let Some(main) = Module::main_conf_mut(cf) else {
            return NGX_CONF_ERROR;
        };
        let id = main
            .locations
            .iter()
            .position(|existing| existing == child)
            .unwrap_or_else(|| {
                let id = main.locations.len();
                main.locations.push(child.clone());
                id
            });
        child.runtime_id = Some(id);
        NGX_CONF_OK
    }))
    .unwrap_or(NGX_CONF_ERROR)
}

unsafe extern "C" fn set(
    cf: *mut ngx_conf_t,
    command: *mut ngx_command_t,
    conf: *mut c_void,
) -> *mut c_char {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        let (Some(cf), Some(command), Some(conf)) = (cf.as_mut(), command.as_ref(), conf.cast::<NgxLocConf>().as_mut()) else { return NGX_CONF_ERROR; };
        if command.offset == 3 { return c"remote rule loading is disabled".as_ptr().cast_mut(); }
        let args: &[ngx_str_t] = (*cf.args).as_slice();
        let Some(argument) = args.get(1) else { return NGX_CONF_ERROR; };
        let Ok(value) = argument.to_str() else { return c"ModSecurity directive must be UTF-8".as_ptr().cast_mut(); };
        if value.is_empty() || value.contains('\0') { return c"empty or NUL-bearing ModSecurity value".as_ptr().cast_mut(); }
        let duplicate = c"duplicate ModSecurity directive".as_ptr().cast_mut();
        let invalid = c"invalid ModSecurity directive value".as_ptr().cast_mut();
        match command.offset {
            0 | 8 => {
                let slot = if command.offset == 0 { &mut conf.enable } else { &mut conf.use_error_log };
                if slot.is_some() { return duplicate; }
                let Some(parsed) = config_parser::parse_bool(value) else { return invalid; };
                *slot = Some(parsed == BoolOption::On);
            }
            1 => {
                if value.len() >= 8192 { return invalid; }
                conf.rules.push(RuleSource::Inline(value.into()));
            }
            2 | 6 => {
                if value.len() >= 4096 { return invalid; }
                if command.offset == 6 && conf.phase4_log_path.is_some() { return duplicate; }
                let mut path = *argument;
                if ngx_conf_full_name(cf.cycle, &mut path, 1) != NGX_OK as _ { return NGX_CONF_ERROR; }
                let Ok(path) = path.to_str() else { return invalid; };
                if command.offset == 2 { conf.rules.push(RuleSource::File(path.into())); }
                else { conf.phase4_log_path = Some(path.into()); }
            }
            4 => {
                if conf.transaction_id.is_some() { return duplicate; }
                if value.contains('$') { return c"dynamic ModSecurity transaction IDs are not supported by this adapter revision".as_ptr().cast_mut(); }
                if value.len() >= 129 { return invalid; }
                conf.transaction_id = Some(value.into());
            }
            5 => {
                if conf.phase4_mode.is_some() { return duplicate; }
                let Some(mode) = config_parser::parse_phase4_mode(value) else { return invalid; };
                conf.phase4_mode = Some(mode);
            }
            7 => {
                if conf.engine_call_budget_ms.is_some() { return duplicate; }
                let Ok(budget) = value.parse::<u32>() else { return invalid; };
                if budget > 600_000 || !value.bytes().all(|byte| byte.is_ascii_digit()) { return invalid; }
                conf.engine_call_budget_ms = Some(budget);
            }
            9 => {
                if conf.event_run_id.is_some() { return duplicate; }
                if !modsecurity_core::runtime::connector_runtime::valid_trusted_provenance_text(value) { return invalid; }
                conf.event_run_id = Some(value.into());
            }
            10 | 11 => {
                let slot = if command.offset == 10 { &mut conf.request_body_mode } else { &mut conf.response_body_mode };
                if slot.is_some() { return duplicate; }
                *slot = Some(match value {
                    "none" => modsecurity_core::body_policy::BodyMode::None,
                    "buffered" => modsecurity_core::body_policy::BodyMode::Buffered,
                    "streaming" => modsecurity_core::body_policy::BodyMode::Streaming,
                    _ => return invalid,
                });
            }
            12 => {
                if conf.response_spool_dir.is_some() { return duplicate; }
                if value.len() >= 4096 { return invalid; }
                let mut path = *argument;
                if ngx_conf_full_name(cf.cycle, &mut path, 1) != NGX_OK as _ { return NGX_CONF_ERROR; }
                let Ok(path) = path.to_str() else { return invalid; };
                conf.response_spool_dir = Some(path.into());
            }
            13 => {
                if conf.response_capture_limit.is_some() { return duplicate; }
                let Ok(limit) = value.parse::<u64>() else { return invalid; };
                if !(1..=crate::buffered::MAX_CAPTURE_BYTES).contains(&limit)
                    || !value.bytes().all(|byte| byte.is_ascii_digit()) { return invalid; }
                conf.response_capture_limit = Some(limit);
            }
            _ => return NGX_CONF_ERROR,
        }
        NGX_CONF_OK
    })).unwrap_or(NGX_CONF_ERROR)
}
