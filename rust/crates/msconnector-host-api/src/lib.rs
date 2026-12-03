use msconnector_core::RuntimeConfig;
use msconnector_ffi::{Engine, Rules, Transaction};
use std::ffi::{c_char, c_int, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

fn c_string_to_string(value: *const c_char) -> Option<String> {
    if value.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(value) }
        .to_str()
        .ok()
        .map(str::to_owned)
}

#[repr(C)]
pub struct MscRustEngine {
    engine: Engine,
    rules: Rules,
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_engine_new(rules_path: *const c_char) -> *mut MscRustEngine {
    if rules_path.is_null() {
        return ptr::null_mut();
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let path = c_string_to_string(rules_path)?;
        let mut config = RuntimeConfig::parse_str("host-api", "").ok()?;
        config.enabled = true;
        config.rules_file = Some(path);
        let mut engine = Engine::new()?;
        let rules = engine.load_configured_rules(&config).ok()??;
        Some(MscRustEngine { engine, rules })
    }));
    match result {
        Ok(Some(engine)) => Box::into_raw(Box::new(engine)),
        _ => ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_engine_free(engine: *mut MscRustEngine) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !engine.is_null() {
            unsafe { drop(Box::from_raw(engine)) };
        }
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_transaction_new(
    engine: *mut MscRustEngine,
    id: *const c_char,
) -> *mut Transaction {
    if engine.is_null() || id.is_null() {
        return ptr::null_mut();
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        let engine = unsafe { &mut *engine };
        let id = c_string_to_string(id)?;
        Transaction::new(&engine.engine, &engine.rules, id)
    }));
    match result {
        Ok(Some(transaction)) => Box::into_raw(Box::new(transaction)),
        _ => ptr::null_mut(),
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_transaction_free(transaction: *mut Transaction) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !transaction.is_null() {
            unsafe { drop(Box::from_raw(transaction)) };
        }
    }));
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_process_connection(
    transaction: *mut Transaction,
    client_ip: *const c_char,
    client_port: c_int,
    server_ip: *const c_char,
    server_port: c_int,
) -> i32 {
    if transaction.is_null()
        || client_ip.is_null()
        || server_ip.is_null()
        || !(0..=u16::MAX as c_int).contains(&client_port)
        || !(0..=u16::MAX as c_int).contains(&server_port)
    {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let transaction = unsafe { &mut *transaction };
        let client_ip = match c_string_to_string(client_ip) {
            Some(value) => value,
            None => return -1,
        };
        let server_ip = match c_string_to_string(server_ip) {
            Some(value) => value,
            None => return -1,
        };
        transaction.process_connection(
            &client_ip,
            client_port as u16,
            &server_ip,
            server_port as u16,
        )
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_process_uri(
    transaction: *mut Transaction,
    uri: *const c_char,
    method: *const c_char,
    http_version: *const c_char,
) -> i32 {
    if transaction.is_null() || uri.is_null() || method.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let transaction = unsafe { &mut *transaction };
        let uri = match c_string_to_string(uri) {
            Some(value) => value,
            None => return -1,
        };
        let method = match c_string_to_string(method) {
            Some(value) => value,
            None => return -1,
        };
        let http_version = if http_version.is_null() {
            "1.1".to_owned()
        } else {
            match c_string_to_string(http_version) {
                Some(value) => value,
                None => return -1,
            }
        };
        transaction.process_uri(&uri, &method, &http_version)
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_add_request_header(
    transaction: *mut Transaction,
    name: *const c_char,
    value: *const c_char,
) -> i32 {
    if transaction.is_null() || name.is_null() || value.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let transaction = unsafe { &mut *transaction };
        let name = match c_string_to_string(name) {
            Some(value) => value,
            None => return -1,
        };
        let value = match c_string_to_string(value) {
            Some(value) => value,
            None => return -1,
        };
        transaction.add_request_header(&name, &value)
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_process_request_headers(transaction: *mut Transaction) -> i32 {
    if transaction.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        unsafe { &mut *transaction }.process_request_headers()
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_append_request_body(
    transaction: *mut Transaction,
    data: *const u8,
    len: usize,
) -> i32 {
    if transaction.is_null() || (len > 0 && data.is_null()) {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let bytes = if len == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(data, len) }
        };
        unsafe { &mut *transaction }.append_request_body(bytes)
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_finish_request_body(transaction: *mut Transaction) -> i32 {
    if transaction.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        unsafe { &mut *transaction }.finish_request_body()
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_disruptive_status(transaction: *mut Transaction) -> i32 {
    if transaction.is_null() {
        return 500;
    }
    catch_unwind(AssertUnwindSafe(|| {
        unsafe { &mut *transaction }.disruptive_status() as i32
    }))
    .unwrap_or(500)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_process_response_headers(
    transaction: *mut Transaction,
    status: i32,
) -> i32 {
    if transaction.is_null() || !(100..=599).contains(&status) {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        unsafe { &mut *transaction }.process_response_headers(status as u16)
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_add_response_header(
    transaction: *mut Transaction,
    name: *const c_char,
    value: *const c_char,
) -> i32 {
    if transaction.is_null() || name.is_null() || value.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let transaction = unsafe { &mut *transaction };
        let name = match c_string_to_string(name) {
            Some(value) => value,
            None => return -1,
        };
        let value = match c_string_to_string(value) {
            Some(value) => value,
            None => return -1,
        };
        transaction.add_response_header(&name, &value)
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_append_response_body(
    transaction: *mut Transaction,
    data: *const u8,
    len: usize,
) -> i32 {
    if transaction.is_null() || (len > 0 && data.is_null()) {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        let bytes = if len == 0 {
            &[][..]
        } else {
            unsafe { std::slice::from_raw_parts(data, len) }
        };
        unsafe { &mut *transaction }.append_response_body(bytes)
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_finish_response_body(transaction: *mut Transaction) -> i32 {
    if transaction.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        unsafe { &mut *transaction }.finish_response_body()
    }))
    .unwrap_or(-1)
}

#[unsafe(no_mangle)]
pub extern "C" fn msc_rust_process_logging(transaction: *mut Transaction) -> i32 {
    if transaction.is_null() {
        return -1;
    }
    catch_unwind(AssertUnwindSafe(|| {
        unsafe { &mut *transaction }.process_logging()
    }))
    .unwrap_or(-1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c_strings_must_be_valid_utf8() {
        let bytes = [0xff_u8, 0];
        assert!(c_string_to_string(bytes.as_ptr().cast()).is_none());
    }

    #[test]
    fn null_transaction_status_fails_closed() {
        assert_eq!(msc_rust_disruptive_status(ptr::null_mut()), 500);
    }
}
