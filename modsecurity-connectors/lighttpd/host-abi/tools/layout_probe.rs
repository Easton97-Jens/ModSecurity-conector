//! Real libclang record-layout extraction and generated Rust const assertions.
//! No C function implementation, fake layout table, compiler invocation or shim.
use clang_sys::*;
use std::{
    collections::BTreeMap,
    ffi::{c_void, CStr, CString},
    fs,
    path::Path,
    ptr,
};

const RECORDS: &[(&str, &[&str])] = &[
    (
        "request_st",
        &[
            "state",
            "con",
            "http_status",
            "http_version",
            "handler_module",
            "plugin_ctx",
            "rqst_htags",
            "reqbody_length",
            "resp_fn_step",
            "read_queue",
            "reqbody_queue",
            "write_queue",
            "conf.errh",
            "conf.max_request_field_size",
            "conf.stream_request_body",
            "conf.stream_response_body",
            "resp_body_scratchpad",
            "resp_body_finished",
            "resp_body_started",
            "resp_send_chunked",
            "resp_decode_chunked",
            "resp_header_len",
            "reqbody_hook_eos_sent",
            "resp_body_entity_hook_eos_sent",
            "resp_body_entity_hook_suppressed",
            "resp_body_entity_hook_next_offset",
            "gw_dechunk",
        ],
    ),
    (
        "request_config",
        &[
            "errh",
            "stream_request_body",
            "stream_response_body",
            "max_request_field_size",
        ],
    ),
    (
        "server",
        &["plugin_slots", "plugins.ptr", "plugins.used", "ev"],
    ),
    (
        "connection",
        &[
            "fd",
            "srv",
            "plugin_slots",
            "network_read",
            "is_readable",
            "is_writable",
            "read_idle_ts",
            "write_queue",
            "jqnext",
        ],
    ),
    (
        "plugin",
        &[
            "version",
            "handle_request_body",
            "handle_response_body",
            "handle_response_abort",
        ],
    ),
    ("plugin_data_base", &["self"]),
    ("buffer", &["ptr", "used", "size"]),
    (
        "chunk",
        &[
            "next",
            "type",
            "mem",
            "offset",
            "file.length",
            "file.fd",
            "file.is_temp",
            "file.ref",
            "file.refchg",
        ],
    ),
    ("chunkqueue", &["first", "last", "bytes_in", "bytes_out"]),
    ("stat_cache_entry", &["name", "fd", "st.st_size"]),
    ("stat", &["st_size"]),
    ("response_dechunk", &["gw_chunked", "b", "done"]),
    (
        "http_response_opts",
        &["max_per_read", "fdfmt", "backend", "simple_accum", "parse"],
    ),
    (
        "gw_handler_ctx",
        &["proc", "gw_mode", "response", "opts", "fdn", "read_ts"],
    ),
    ("gw_proc", &["last_used"]),
    ("fdnode", &["fd", "events"]),
    ("msconnector_plugin_fn_req_data", &["callback", "data"]),
    ("off_t", &[]),
    ("handler_t", &[]),
    ("plugin_body_hook_result", &[]),
    ("plugin_response_abort_reason", &[]),
];
unsafe fn string(s: CXString) -> String {
    let p = unsafe { clang_getCString(s) };
    let text = if p.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
    };
    unsafe {
        clang_disposeString(s);
    }
    text
}
extern "C" fn records(
    cursor: CXCursor,
    _parent: CXCursor,
    data: CXClientData,
) -> CXChildVisitResult {
    unsafe {
        let kind = clang_getCursorKind(cursor);
        if kind == CXCursor_StructDecl || kind == CXCursor_TypedefDecl {
            let name = string(clang_getCursorSpelling(cursor));
            if RECORDS.iter().any(|r| r.0 == name) {
                (*(data.cast::<BTreeMap<String, CXType>>()))
                    .insert(name, clang_getCanonicalType(clang_getCursorType(cursor)));
            }
        }
    }
    CXChildVisit_Recurse
}
struct FieldSearch<'a> {
    name: &'a str,
    result: Option<CXCursor>,
}
extern "C" fn find_field(
    cursor: CXCursor,
    _parent: CXCursor,
    data: CXClientData,
) -> CXChildVisitResult {
    unsafe {
        let state = &mut *data.cast::<FieldSearch<'_>>();
        if clang_getCursorKind(cursor) == CXCursor_FieldDecl
            && string(clang_getCursorSpelling(cursor)) == state.name
        {
            state.result = Some(cursor);
        }
    }
    CXChildVisit_Continue
}
unsafe fn offset(mut ty: CXType, path: &str) -> Result<i64, String> {
    let mut total = 0i64;
    for part in path.split('.') {
        let mut search = FieldSearch {
            name: part,
            result: None,
        };
        unsafe {
            clang_visitChildren(
                clang_getTypeDeclaration(ty),
                find_field,
                (&mut search as *mut FieldSearch<'_>).cast::<c_void>(),
            );
        }
        let cursor = search
            .result
            .ok_or_else(|| format!("actual C field {path} is missing"))?;
        if unsafe { clang_Cursor_isBitField(cursor) } != 0 {
            return Err(format!("required direct Rust field {path} is a C bitfield"));
        }
        let bits = unsafe { clang_Cursor_getOffsetOfField(cursor) };
        if bits < 0 || bits % 8 != 0 {
            return Err(format!("actual C offset invalid for {path}"));
        }
        total = total
            .checked_add(bits / 8)
            .ok_or("layout offset overflow")?;
        ty = unsafe { clang_getCanonicalType(clang_getCursorType(cursor)) };
    }
    Ok(total)
}
fn json(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
fn rust_field(path: &str) -> String {
    path.split('.')
        .map(|s| match s {
            "self" => "self_",
            "type" => "type_",
            "ref" => "ref_",
            "proc" => "proc_",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(".")
}

pub fn generate(header: &Path, args: &[String], out: &Path) -> Result<(), String> {
    // bindgen and this extractor use the same loaded real library and argv.
    if !clang_sys::is_loaded() {
        clang_sys::load()?;
    }
    let library = clang_sys::get_library().ok_or("libclang not loaded")?;
    let expected =
        std::env::var_os("LIGHTTPD_HOST_LIBCLANG_FILE").ok_or("select exact libclang file")?;
    let observed = library.path().canonicalize().map_err(|e| e.to_string())?;
    if observed
        != Path::new(&expected)
            .canonicalize()
            .map_err(|e| e.to_string())?
    {
        return Err("actual loaded libclang path differs from selected SDK library".into());
    }
    let file = CString::new(header.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    let args: Vec<CString> = args
        .iter()
        .map(|s| CString::new(s.as_bytes()).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let pointers: Vec<_> = args.iter().map(|v| v.as_ptr()).collect();
    unsafe {
        let index = clang_createIndex(0, 0);
        if index.is_null() {
            return Err("clang_createIndex failed".into());
        }
        let tu = clang_parseTranslationUnit(
            index,
            file.as_ptr(),
            pointers.as_ptr(),
            pointers.len() as i32,
            ptr::null_mut(),
            0,
            CXTranslationUnit_SkipFunctionBodies,
        );
        if tu.is_null() {
            clang_disposeIndex(index);
            return Err("actual SDK translation unit parse failed".into());
        }
        let result = (|| -> Result<(), String> {
            let mut diagnostics = Vec::new();
            for n in 0..clang_getNumDiagnostics(tu) {
                let d = clang_getDiagnostic(tu, n);
                let severity = clang_getDiagnosticSeverity(d);
                let text = string(clang_getDiagnosticSpelling(d));
                clang_disposeDiagnostic(d);
                diagnostics.push(text.clone());
                if severity >= CXDiagnostic_Error {
                    return Err(format!("SDK diagnostic: {text}"));
                }
            }
            let mut types = BTreeMap::<String, CXType>::new();
            clang_visitChildren(
                clang_getTranslationUnitCursor(tu),
                records,
                (&mut types as *mut BTreeMap<String, CXType>).cast::<c_void>(),
            );
            let mut rows = Vec::new();
            let mut assertions = String::from(
                "// Generated from actual libclang C SDK layouts, never a hand-written table.\n",
            );
            for &(name, fields) in RECORDS {
                let ty = *types
                    .get(name)
                    .ok_or_else(|| format!("required actual SDK record/type {name} absent"))?;
                let size = clang_Type_getSizeOf(ty);
                let align = clang_Type_getAlignOf(ty);
                if size <= 0 || align <= 0 {
                    return Err(format!("incomplete actual C layout for {name}"));
                }
                assertions.push_str(&format!("const _: [();{size}]=[();std::mem::size_of::<crate::ffi::{name}>()];\nconst _: [();{align}]=[();std::mem::align_of::<crate::ffi::{name}>()];\n"));
                let mut offsets = Vec::new();
                for &field in fields {
                    let at = offset(ty, field)?;
                    assertions.push_str(&format!(
                        "const _: [();{at}]=[();std::mem::offset_of!(crate::ffi::{name},{})];\n",
                        rust_field(field)
                    ));
                    offsets.push(format!("{}:{at}", json(field)));
                }
                rows.push(format!(
                    "{}:{{\"size\":{size},\"align\":{align},\"offsets\":{{{}}}}}",
                    json(name),
                    offsets.join(",")
                ));
            }
            let version = string(clang_getClangVersion());
            let receipt=format!("{{\"provider\":\"actual_libclang_sdk_translation_unit\",\"libclang\":{},\"version\":{},\"header\":{},\"records\":{{{}}},\"diagnostics\":[{}]}}\n",json(&observed.to_string_lossy()),json(&version),json(&header.to_string_lossy()),rows.join(","),diagnostics.iter().map(|d|json(d)).collect::<Vec<_>>().join(","));
            fs::write(out.join("layout_assertions.rs"), assertions).map_err(|e| e.to_string())?;
            fs::write(out.join("c-layouts.json"), receipt).map_err(|e| e.to_string())?;
            Ok(())
        })();
        clang_disposeTranslationUnit(tu);
        clang_disposeIndex(index);
        result
    }
}
