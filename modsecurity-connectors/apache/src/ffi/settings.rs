// SPDX-License-Identifier: Apache-2.0
//! Server/vhost and Directory/Location policies, prepared before privileges drop.
use super::*;
use crate::config::RuleSource;
use modsecurity_core::{config_parser, options::BoolOption};

const fn command(name: &std::ffi::CStr, tag: usize) -> command_rec {
    command_rec {
        name: name.as_ptr(),
        func: cmd_func { take1: Some(set) },
        cmd_data: tag as *mut c_void,
        req_override: (RSRC_CONF | ACCESS_CONF) as _,
        args_how: cmd_how_TAKE1,
        errmsg: c"one ModSecurity configuration argument".as_ptr(),
    }
}

pub(super) static mut COMMANDS: [command_rec; 14] = [
    command(c"modsecurity", 0),
    command(c"modsecurity_rules", 1),
    command(c"modsecurity_rules_file", 2),
    command_rec {
        name: c"modsecurity_rules_remote".as_ptr(),
        func: cmd_func {
            take2: Some(remote),
        },
        cmd_data: ptr::null_mut(),
        req_override: (RSRC_CONF | ACCESS_CONF) as _,
        args_how: cmd_how_TAKE2,
        errmsg: c"remote rule loading is disabled".as_ptr(),
    },
    command(c"modsecurity_use_error_log", 4),
    command(c"modsecurity_transaction_id", 5),
    command(c"modsecurity_transaction_id_expr", 6),
    command(c"modsecurity_phase4_mode", 7),
    command(c"modsecurity_phase4_log", 8),
    command(c"modsecurity_event_run_id", 9),
    command(c"modsecurity_engine_call_budget_ms", 10),
    command(c"modsecurity_response_body_mode", 11),
    command(c"modsecurity_response_capture_limit", 12),
    command_rec {
        name: ptr::null(),
        func: cmd_func { take1: None },
        cmd_data: ptr::null_mut(),
        req_override: 0,
        args_how: 0,
        errmsg: ptr::null(),
    },
];

unsafe extern "C" fn remote(
    _cmd: *mut cmd_parms,
    _conf: *mut c_void,
    _key: *const c_char,
    _url: *const c_char,
) -> *const c_char {
    c"remote rule loading is disabled".as_ptr()
}

pub(super) unsafe extern "C" fn create_server(
    pool: *mut apr_pool_t,
    _server: *mut server_rec,
) -> *mut c_void {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        pool_box(pool, ServerConf::default()).cast()
    }))
    .unwrap_or(ptr::null_mut())
}

pub(super) unsafe extern "C" fn create_directory(
    pool: *mut apr_pool_t,
    _path: *mut c_char,
) -> *mut c_void {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        pool_box(
            pool,
            directory_configuration(ServerPolicy::default(), Vec::new(), 0),
        )
        .cast()
    }))
    .unwrap_or(ptr::null_mut())
}

pub(super) unsafe extern "C" fn merge_directory(
    pool: *mut apr_pool_t,
    parent: *mut c_void,
    child: *mut c_void,
) -> *mut c_void {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        let (Some(parent), Some(child)) = (
            parent.cast::<DirConf>().as_ref(),
            child.cast::<DirConf>().as_ref(),
        ) else {
            return ptr::null_mut();
        };
        let (Ok(parent_policy), Ok(child_policy)) =
            (parent.policy.try_read(), child.policy.try_read())
        else {
            return ptr::null_mut();
        };
        let mut policy = child_policy.clone();
        policy.inherit(&parent_policy);
        let mut fragments = parent.fragments.clone();
        for source in &child.fragments {
            if !fragments
                .iter()
                .any(|previous| Arc::ptr_eq(previous, source))
            {
                fragments.push(Arc::clone(source));
            }
        }
        let server = if child.local.server.load(Ordering::Relaxed) == 0 {
            parent.local.server.load(Ordering::Relaxed)
        } else {
            child.local.server.load(Ordering::Relaxed)
        };
        pool_box(pool, directory_configuration(policy, fragments, server)).cast()
    }))
    .unwrap_or(ptr::null_mut())
}
pub(super) unsafe extern "C" fn merge_server(
    pool: *mut apr_pool_t,
    parent: *mut c_void,
    child: *mut c_void,
) -> *mut c_void {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        let (Some(parent), Some(child)) = (
            parent.cast::<ServerConf>().as_ref(),
            child.cast::<ServerConf>().as_ref(),
        ) else {
            return ptr::null_mut();
        };
        let mut policy = child.policy.clone();
        policy.inherit(&parent.policy);
        pool_box(
            pool,
            ServerConf {
                policy,
                ..ServerConf::default()
            },
        )
        .cast()
    }))
    .unwrap_or(ptr::null_mut())
}

unsafe extern "C" fn set(
    cmd: *mut cmd_parms,
    per_dir: *mut c_void,
    argument: *const c_char,
) -> *const c_char {
    catch_unwind(AssertUnwindSafe(|| unsafe {
        set_inner(cmd, per_dir, argument)
    }))
    .unwrap_or(c"Rust ModSecurity directive failed".as_ptr())
}
unsafe fn set_inner(
    cmd: *mut cmd_parms,
    per_dir: *mut c_void,
    argument: *const c_char,
) -> *const c_char {
    unsafe {
        if cmd.is_null() {
            return c"missing Rust Apache command".as_ptr();
        }
        if !ap_check_cmd_context(cmd, NOT_IN_HTACCESS as _).is_null() {
            return c"Rust Apache .htaccess policies are unsupported; preload Directory/Location policies".as_ptr();
        }
        let directory = if (*cmd).path.is_null() {
            None
        } else {
            let Some(directory) = per_dir.cast::<DirConf>().as_ref() else {
                return c"missing Rust Apache directory configuration".as_ptr();
            };
            directory
                .local
                .server
                .store((*cmd).server as usize, Ordering::Relaxed);
            Some(directory)
        };
        let Ok(value) = request::text(argument, 8191) else {
            return c"invalid ModSecurity directive argument".as_ptr();
        };
        if value.is_empty() {
            return c"empty ModSecurity directive".as_ptr();
        }
        let tag = (*cmd).info as usize;
        let mut directory_policy;
        let policy = if let Some(directory) = directory {
            let Ok(borrowed) = directory.policy.try_write() else {
                return c"Rust Apache directory policy is already borrowed".as_ptr();
            };
            directory_policy = borrowed;
            &mut *directory_policy
        } else {
            let Some(conf) = server_conf((*cmd).server).as_mut() else {
                return c"missing Rust Apache server configuration".as_ptr();
            };
            &mut conf.policy
        };
        let duplicate = c"duplicate or conflicting ModSecurity directive".as_ptr();
        let invalid = c"invalid ModSecurity directive value".as_ptr();
        match tag {
            0 | 4 => {
                let slot = if tag == 0 {
                    &mut policy.enable
                } else {
                    &mut policy.use_error_log
                };
                if slot.is_some() {
                    return duplicate;
                }
                let Some(parsed) = config_parser::parse_bool(value) else {
                    return invalid;
                };
                *slot = Some(parsed == BoolOption::On);
            }
            1 => policy.rules.push(RuleSource::Inline(value.into())),
            2 | 8 => {
                if value.len() >= 4096 {
                    return invalid;
                }
                if tag == 8 && policy.phase4_log_path.is_some() {
                    return duplicate;
                }
                let path = ap_server_root_relative((*cmd).pool, argument);
                let Ok(path) = request::text(path, 4095) else {
                    return invalid;
                };
                if tag == 2 {
                    policy.rules.push(RuleSource::File(path.into()));
                } else {
                    policy.phase4_log_path = Some(path.into());
                }
            }
            5 | 6 => {
                if policy.transaction_id.is_some() || policy.transaction_expr.is_some() {
                    return duplicate;
                }
                if tag == 5 {
                    if value.len() >= 129 {
                        return invalid;
                    }
                    policy.transaction_id = Some(value.into());
                } else {
                    let mut error = ptr::null();
                    let expression = ap_expr_parse_cmd_mi(
                        cmd,
                        argument,
                        AP_EXPR_FLAG_STRING_RESULT,
                        &mut error,
                        None,
                        module_index().unwrap_or(0) as _,
                    );
                    if expression.is_null() || !error.is_null() {
                        return c"invalid Apache transaction ID expression".as_ptr();
                    }
                    policy.transaction_expr = Some(expression as usize);
                }
            }
            7 => {
                if policy.phase4_mode.is_some() {
                    return duplicate;
                }
                let Some(mode) = config_parser::parse_phase4_mode(value) else {
                    return invalid;
                };
                policy.phase4_mode = Some(mode);
            }
            9 => {
                if policy.event_run_id.is_some() {
                    return duplicate;
                }
                if !modsecurity_core::runtime::connector_runtime::valid_trusted_provenance_text(
                    value,
                ) {
                    return invalid;
                }
                policy.event_run_id = Some(value.into());
            }
            10 => {
                if policy.engine_call_budget_ms.is_some() {
                    return duplicate;
                }
                let Ok(ms) = value.parse::<u32>() else {
                    return invalid;
                };
                if ms > 600_000 || !value.bytes().all(|b| b.is_ascii_digit()) {
                    return invalid;
                }
                policy.engine_call_budget_ms = Some(ms);
            }
            11 => {
                if policy.response_body_mode.is_some() {
                    return duplicate;
                }
                let Some(mode) = crate::buffered::ResponseMode::parse(value) else {
                    return invalid;
                };
                policy.response_body_mode = Some(mode);
            }
            12 => {
                if policy.response_capture_limit.is_some() {
                    return duplicate;
                }
                if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
                    return invalid;
                }
                let Ok(limit) = value.parse::<usize>() else {
                    return invalid;
                };
                if limit == 0 || limit > crate::buffered::CHILD_BYTES {
                    return invalid;
                }
                policy.response_capture_limit = Some(limit);
            }
            _ => return invalid,
        }
        if matches!(tag, 1 | 2) {
            if let Some(directory) = directory {
                let Ok(mut sources) = directory.local.rules.try_write() else {
                    return c"Rust Apache rules are already borrowed".as_ptr();
                };
                let Some(source) = policy.rules.last() else {
                    return c"missing Rust Apache rule source".as_ptr();
                };
                let mut next = sources.clone();
                next.push(source.clone());
                if engine::validate_fragment(&next).is_err() {
                    return c"Rust Apache rule source was rejected".as_ptr();
                }
                *sources = next;
            }
        }
        ptr::null()
    }
}
