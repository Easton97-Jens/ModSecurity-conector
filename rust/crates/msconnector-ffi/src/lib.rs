use msconnector_core::{path_has_parent_reference, RuntimeConfig, TransactionLifecycle};
use std::ffi::{c_char, c_int, CStr, CString};

#[repr(C)]
struct MsShimEngine {
    _private: [u8; 0],
}
#[repr(C)]
struct MsShimRules {
    _private: [u8; 0],
}
#[repr(C)]
struct MsShimTransaction {
    _private: [u8; 0],
}

extern "C" {
    fn msc_shim_engine_new() -> *mut MsShimEngine;
    fn msc_shim_engine_free(engine: *mut MsShimEngine);
    fn msc_shim_rules_new() -> *mut MsShimRules;
    fn msc_shim_rules_add_file(
        rules: *mut MsShimRules,
        path: *const c_char,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn msc_shim_rules_add_inline(
        rules: *mut MsShimRules,
        source: *const c_char,
        error: *mut c_char,
        error_len: usize,
    ) -> c_int;
    fn msc_shim_rules_free(rules: *mut MsShimRules);
    fn msc_shim_transaction_new(
        engine: *mut MsShimEngine,
        rules: *mut MsShimRules,
        id: *const c_char,
    ) -> *mut MsShimTransaction;
    fn msc_shim_transaction_free(transaction: *mut MsShimTransaction);
    fn msc_shim_process_connection(
        transaction: *mut MsShimTransaction,
        client_ip: *const c_char,
        client_port: c_int,
        server_ip: *const c_char,
        server_port: c_int,
    ) -> c_int;
    fn msc_shim_process_uri(
        transaction: *mut MsShimTransaction,
        uri: *const c_char,
        method: *const c_char,
        http_version: *const c_char,
    ) -> c_int;
    fn msc_shim_add_request_header(
        transaction: *mut MsShimTransaction,
        name: *const c_char,
        value: *const c_char,
    ) -> c_int;
    fn msc_shim_process_request_headers(transaction: *mut MsShimTransaction) -> c_int;
    fn msc_shim_append_request_body(
        transaction: *mut MsShimTransaction,
        data: *const u8,
        len: usize,
    ) -> c_int;
    fn msc_shim_finish_request_body(transaction: *mut MsShimTransaction) -> c_int;
    fn msc_shim_process_response_headers(
        transaction: *mut MsShimTransaction,
        status: c_int,
    ) -> c_int;
    fn msc_shim_add_response_header(
        transaction: *mut MsShimTransaction,
        name: *const c_char,
        value: *const c_char,
    ) -> c_int;
    fn msc_shim_append_response_body(
        transaction: *mut MsShimTransaction,
        data: *const u8,
        len: usize,
    ) -> c_int;
    fn msc_shim_finish_response_body(transaction: *mut MsShimTransaction) -> c_int;
    fn msc_shim_process_logging(transaction: *mut MsShimTransaction) -> c_int;
    fn msc_shim_disruptive_status(transaction: *mut MsShimTransaction) -> c_int;
}

pub struct Engine {
    raw: *mut MsShimEngine,
}
impl Engine {
    pub fn new() -> Option<Self> {
        let raw = unsafe { msc_shim_engine_new() };
        (!raw.is_null()).then_some(Self { raw })
    }
    pub fn load_rules(&mut self, path: &str) -> Result<Rules, String> {
        let mut rules =
            Rules::new().ok_or_else(|| "libmodsecurity rules allocation failed".to_string())?;
        rules.add_file(path)?;
        Ok(rules)
    }

    pub fn load_rules_inline(&mut self, source: &str) -> Result<Rules, String> {
        let mut rules =
            Rules::new().ok_or_else(|| "libmodsecurity rules allocation failed".to_string())?;
        rules.add_inline(source)?;
        Ok(rules)
    }

    pub fn load_configured_rules(
        &mut self,
        config: &RuntimeConfig,
    ) -> Result<Option<Rules>, String> {
        config.validate().map_err(|error| error.to_string())?;
        if !config.enabled {
            return Ok(None);
        }
        let mut rules =
            Rules::new().ok_or_else(|| "libmodsecurity rules allocation failed".to_string())?;
        if let Some(source) = config.rules_inline.as_deref() {
            rules.add_inline(source)?;
        }
        if let Some(path) = config.rules_file.as_deref() {
            rules.add_file(path)?;
        }
        Ok(Some(rules))
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        unsafe { msc_shim_engine_free(self.raw) }
    }
}

fn rules_load_error(error: &[c_char], fallback: &str) -> String {
    let message = unsafe { CStr::from_ptr(error.as_ptr()) }
        .to_string_lossy()
        .into_owned();
    if message.is_empty() {
        fallback.to_owned()
    } else {
        message
    }
}

pub struct Rules {
    raw: *mut MsShimRules,
}
impl Rules {
    pub fn new() -> Option<Self> {
        let raw = unsafe { msc_shim_rules_new() };
        (!raw.is_null()).then_some(Self { raw })
    }

    pub fn add_file(&mut self, path: &str) -> Result<(), String> {
        if path.is_empty() || path_has_parent_reference(path) {
            return Err("valid rules file path is required".to_string());
        }
        let path = CString::new(path).map_err(|_| "NUL in rules path".to_string())?;
        let rules = self.raw;
        self.add_source(
            move |error, error_len| unsafe {
                msc_shim_rules_add_file(rules, path.as_ptr(), error, error_len)
            },
            "libmodsecurity rules load failed",
        )
    }

    pub fn add_inline(&mut self, source: &str) -> Result<(), String> {
        if source.is_empty() {
            return Err("inline rules are required".to_string());
        }
        let source = CString::new(source).map_err(|_| "NUL in inline rules".to_string())?;
        let rules = self.raw;
        self.add_source(
            move |error, error_len| unsafe {
                msc_shim_rules_add_inline(rules, source.as_ptr(), error, error_len)
            },
            "libmodsecurity inline rules load failed",
        )
    }

    fn add_source(
        &mut self,
        load: impl FnOnce(*mut c_char, usize) -> c_int,
        fallback: &str,
    ) -> Result<(), String> {
        let mut error = [0 as c_char; 512];
        if load(error.as_mut_ptr(), error.len()) == 0 {
            return Err(rules_load_error(&error, fallback));
        }
        Ok(())
    }
}
impl Drop for Rules {
    fn drop(&mut self) {
        unsafe { msc_shim_rules_free(self.raw) }
    }
}

pub struct Transaction {
    raw: *mut MsShimTransaction,
    lifecycle: TransactionLifecycle,
}

impl Transaction {
    pub fn new(engine: &Engine, rules: &Rules, id: impl Into<String>) -> Option<Self> {
        let id = id.into();
        let native_id = CString::new(id.as_str()).ok()?;
        let lifecycle = TransactionLifecycle::new(id);
        let raw = unsafe { msc_shim_transaction_new(engine.raw, rules.raw, native_id.as_ptr()) };
        (!raw.is_null()).then_some(Self { raw, lifecycle })
    }
    pub fn process_connection(
        &mut self,
        client_ip: &str,
        client_port: u16,
        server_ip: &str,
        server_port: u16,
    ) -> i32 {
        let client_ip = match CString::new(client_ip) {
            Ok(value) => value,
            Err(_) => return -1,
        };
        let server_ip = match CString::new(server_ip) {
            Ok(value) => value,
            Err(_) => return -1,
        };
        unsafe {
            msc_shim_process_connection(
                self.raw,
                client_ip.as_ptr(),
                c_int::from(client_port),
                server_ip.as_ptr(),
                c_int::from(server_port),
            )
        }
    }
    pub fn process_uri(&mut self, uri: &str, method: &str, http_version: &str) -> i32 {
        let uri = match CString::new(uri) {
            Ok(value) => value,
            Err(_) => return -1,
        };
        let method = match CString::new(method) {
            Ok(value) => value,
            Err(_) => return -1,
        };
        let version = http_version.strip_prefix("HTTP/").unwrap_or(http_version);
        let http_version = match CString::new(version) {
            Ok(value) => value,
            Err(_) => return -1,
        };
        unsafe {
            msc_shim_process_uri(
                self.raw,
                uri.as_ptr(),
                method.as_ptr(),
                http_version.as_ptr(),
            )
        }
    }
    pub fn add_request_header(&mut self, name: &str, value: &str) -> i32 {
        let name = match CString::new(name) {
            Ok(value) => value,
            Err(_) => return -1,
        };
        let value = match CString::new(value) {
            Ok(value) => value,
            Err(_) => return -1,
        };
        unsafe { msc_shim_add_request_header(self.raw, name.as_ptr(), value.as_ptr()) }
    }
    pub fn process_request_headers(&mut self) -> i32 {
        unsafe { msc_shim_process_request_headers(self.raw) }
    }
    pub fn append_request_body(&mut self, data: &[u8]) -> i32 {
        if self
            .lifecycle
            .request_body()
            .append(data, usize::MAX)
            .is_err()
        {
            return -1;
        }
        unsafe { msc_shim_append_request_body(self.raw, data.as_ptr(), data.len()) }
    }
    pub fn finish_request_body(&mut self) -> i32 {
        if self.lifecycle.request_body().finish().is_err() {
            return -1;
        }
        unsafe { msc_shim_finish_request_body(self.raw) }
    }
    pub fn process_response_headers(&mut self, status: u16) -> i32 {
        unsafe { msc_shim_process_response_headers(self.raw, status as c_int) }
    }
    pub fn add_response_header(&mut self, name: &str, value: &str) -> i32 {
        let name = match CString::new(name) {
            Ok(value) => value,
            Err(_) => return -1,
        };
        let value = match CString::new(value) {
            Ok(value) => value,
            Err(_) => return -1,
        };
        unsafe { msc_shim_add_response_header(self.raw, name.as_ptr(), value.as_ptr()) }
    }
    pub fn append_response_body(&mut self, data: &[u8]) -> i32 {
        if self
            .lifecycle
            .response_body()
            .append(data, usize::MAX)
            .is_err()
        {
            return -1;
        }
        unsafe { msc_shim_append_response_body(self.raw, data.as_ptr(), data.len()) }
    }
    pub fn finish_response_body(&mut self) -> i32 {
        if self.lifecycle.response_body().finish().is_err() {
            return -1;
        }
        unsafe { msc_shim_finish_response_body(self.raw) }
    }
    pub fn process_logging(&mut self) -> i32 {
        unsafe { msc_shim_process_logging(self.raw) }
    }
    pub fn disruptive_status(&mut self) -> u16 {
        unsafe { msc_shim_disruptive_status(self.raw).clamp(0, 599) as u16 }
    }
}
impl Drop for Transaction {
    fn drop(&mut self) {
        unsafe { msc_shim_transaction_free(self.raw) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENGINE_TEST_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn engine_initializes() {
        let _guard = ENGINE_TEST_LOCK.lock().unwrap();
        assert!(Engine::new().is_some());
    }

    #[test]
    fn disabled_config_does_not_create_rules() {
        let _guard = ENGINE_TEST_LOCK.lock().unwrap();
        let mut engine = Engine::new().unwrap();
        let config = RuntimeConfig::parse_str("ffi-test", "").unwrap();
        assert!(engine.load_configured_rules(&config).unwrap().is_none());
    }

    #[test]
    fn inline_rules_create_native_transactions_with_ids() {
        let _guard = ENGINE_TEST_LOCK.lock().unwrap();
        let mut engine = Engine::new().unwrap();
        let config = RuntimeConfig::parse_str(
            "ffi-test",
            "enabled=true\nrules_inline=SecRuleEngine DetectionOnly\n",
        )
        .unwrap();
        let rules = engine.load_configured_rules(&config).unwrap().unwrap();
        assert!(Transaction::new(&engine, &rules, "rust-transaction-id").is_some());
    }

    #[test]
    fn process_uri_uses_the_http_method() {
        let _guard = ENGINE_TEST_LOCK.lock().unwrap();
        let engine = Engine::new().unwrap();
        let mut rules = Rules::new().unwrap();
        rules
            .add_inline(
                "SecRuleEngine On\nSecRule REQUEST_METHOD \"@streq TRACE\" \"id:1001001,phase:1,deny,status:403\"\n",
            )
            .unwrap();
        let mut transaction = Transaction::new(&engine, &rules, "method-check").unwrap();
        assert_eq!(
            transaction.process_connection("127.0.0.1", 12345, "192.0.2.1", 80),
            1
        );
        assert_eq!(transaction.process_uri("/check", "TRACE", "HTTP/1.1"), 1);
        assert_eq!(transaction.process_request_headers(), 1);
        assert_eq!(transaction.disruptive_status(), 403);
    }
}
