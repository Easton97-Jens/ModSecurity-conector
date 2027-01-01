// Concrete Rust provider AND selected generated C ABI function type checks.
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    usize,
) -> std::ffi::c_int = crate::body::native::http_chunk_append_mem;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    usize,
) -> std::ffi::c_int = crate::ffi::http_chunk_append_mem;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::body::native::http_chunk_append_buffer;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::ffi::http_chunk_append_buffer;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const crate::ffi::buffer,
    std::ffi::c_int,
    crate::ffi::off_t,
) -> std::ffi::c_int = crate::body::native::http_chunk_append_file_fd;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const crate::ffi::buffer,
    std::ffi::c_int,
    crate::ffi::off_t,
) -> std::ffi::c_int = crate::ffi::http_chunk_append_file_fd;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::stat_cache_entry,
) -> std::ffi::c_int = crate::body::native::http_chunk_append_file_ref;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::stat_cache_entry,
) -> std::ffi::c_int = crate::ffi::http_chunk_append_file_ref;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const crate::ffi::buffer,
    std::ffi::c_int,
    crate::ffi::off_t,
    crate::ffi::off_t,
) -> () = crate::body::native::http_chunk_append_file_fd_range;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const crate::ffi::buffer,
    std::ffi::c_int,
    crate::ffi::off_t,
    crate::ffi::off_t,
) -> () = crate::ffi::http_chunk_append_file_fd_range;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::stat_cache_entry,
    crate::ffi::off_t,
    crate::ffi::off_t,
) -> () = crate::body::native::http_chunk_append_file_ref_range;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::stat_cache_entry,
    crate::ffi::off_t,
    crate::ffi::off_t,
) -> () = crate::ffi::http_chunk_append_file_ref_range;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::chunkqueue,
    usize,
) -> std::ffi::c_int = crate::body::native::http_chunk_transfer_cqlen;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::chunkqueue,
    usize,
) -> std::ffi::c_int = crate::ffi::http_chunk_transfer_cqlen;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::body::native::http_chunk_decode_append_data;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::ffi::http_chunk_decode_append_data;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::body::native::http_chunk_decode_append_buffer;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::ffi::http_chunk_decode_append_buffer;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    u32,
) -> std::ffi::c_int = crate::body::native::http_chunk_decode_append_mem;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    u32,
) -> std::ffi::c_int = crate::ffi::http_chunk_decode_append_mem;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    u32,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::body::native::http_chunk_decode_append_trailers;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    u32,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::ffi::http_chunk_decode_append_trailers;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> () =
    crate::body::native::http_chunk_close;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> () = crate::ffi::http_chunk_close;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::buffer,
    std::ffi::c_int,
) -> std::ffi::c_int = crate::control::native::http_response_append_buffer;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::buffer,
    std::ffi::c_int,
) -> std::ffi::c_int = crate::ffi::http_response_append_buffer;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    u32,
) -> std::ffi::c_int = crate::control::native::http_response_append_mem;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    u32,
) -> std::ffi::c_int = crate::ffi::http_response_append_mem;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::http_response_opts,
    *mut crate::ffi::buffer,
    std::ffi::c_int,
    u32,
) -> std::ffi::c_int = crate::control::native::http_response_append_splice;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::http_response_opts,
    *mut crate::ffi::buffer,
    std::ffi::c_int,
    u32,
) -> std::ffi::c_int = crate::ffi::http_response_append_splice;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut std::ffi::c_void,
    Option<crate::control::native::OwnerFailure>,
) -> std::ffi::c_int = crate::control::native::msconnector_lighttpd_register_body_failure_owner;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut std::ffi::c_void,
    crate::ffi::msconnector_owner_failure,
) -> std::ffi::c_int = crate::ffi::msconnector_lighttpd_register_body_failure_owner;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut std::ffi::c_void,
) -> std::ffi::c_int = crate::control::native::msconnector_lighttpd_unregister_body_failure_owner;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut std::ffi::c_void,
) -> std::ffi::c_int = crate::ffi::msconnector_lighttpd_unregister_body_failure_owner;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st, std::ffi::c_int) -> () =
    crate::control::native::msconnector_lighttpd_host_body_error;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st, std::ffi::c_int) -> () =
    crate::ffi::msconnector_lighttpd_host_body_error;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> crate::ffi::handler_t =
    crate::control::native::http_response_prepare;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> crate::ffi::handler_t =
    crate::ffi::http_response_prepare;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> crate::ffi::handler_t =
    crate::control::native::h1_reqbody_read;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> crate::ffi::handler_t =
    crate::ffi::h1_reqbody_read;
const _: unsafe extern "C" fn(
    *mut crate::ffi::gw_handler_ctx,
    *mut crate::ffi::request_st,
) -> crate::ffi::handler_t = crate::control::native::gw_recv_response;
const _: unsafe extern "C" fn(
    *mut crate::ffi::gw_handler_ctx,
    *mut crate::ffi::request_st,
) -> crate::ffi::handler_t = crate::ffi::gw_recv_response;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::http_response_opts,
    *mut crate::ffi::buffer,
    *mut crate::ffi::fdnode,
) -> crate::ffi::handler_t = crate::control::native::http_response_read;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::http_response_opts,
    *mut crate::ffi::buffer,
    *mut crate::ffi::fdnode,
) -> crate::ffi::handler_t = crate::ffi::http_response_read;
const _: unsafe extern "C" fn(*mut crate::ffi::server) -> crate::ffi::handler_t =
    crate::core_exports::plugins_call_init;
const _: unsafe extern "C" fn(*mut crate::ffi::server) -> crate::ffi::handler_t =
    crate::ffi::plugins_call_init;
const _: unsafe extern "C" fn(*mut crate::ffi::server) -> () = crate::core_exports::plugins_free;
const _: unsafe extern "C" fn(*mut crate::ffi::server) -> () = crate::ffi::plugins_free;
const _: unsafe extern "C" fn(*const crate::ffi::request_st) -> std::ffi::c_int =
    crate::core_exports::plugins_response_body_hook_registered;
const _: unsafe extern "C" fn(*const crate::ffi::request_st) -> std::ffi::c_int =
    crate::ffi::plugins_response_body_hook_registered;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const crate::ffi::chunkqueue,
    crate::ffi::off_t,
    crate::ffi::off_t,
    crate::ffi::off_t,
    std::ffi::c_int,
) -> crate::ffi::handler_t = crate::core_exports::plugins_call_handle_request_body;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const crate::ffi::chunkqueue,
    crate::ffi::off_t,
    crate::ffi::off_t,
    crate::ffi::off_t,
    std::ffi::c_int,
) -> crate::ffi::handler_t = crate::ffi::plugins_call_handle_request_body;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const u8,
    usize,
    crate::ffi::off_t,
    std::ffi::c_int,
) -> crate::ffi::plugin_body_hook_result = crate::core_exports::plugins_call_handle_response_body;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const u8,
    usize,
    crate::ffi::off_t,
    std::ffi::c_int,
) -> crate::ffi::plugin_body_hook_result = crate::ffi::plugins_call_handle_response_body;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    crate::ffi::plugin_response_abort_reason,
) -> crate::ffi::plugin_body_hook_result = crate::core_exports::plugins_call_handle_response_abort;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    crate::ffi::plugin_response_abort_reason,
) -> crate::ffi::plugin_body_hook_result = crate::ffi::plugins_call_handle_response_abort;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const u8,
    usize,
    std::ffi::c_int,
) -> std::ffi::c_int = crate::core_exports::http_chunk_msconnector_entity_body;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const u8,
    usize,
    std::ffi::c_int,
) -> std::ffi::c_int = crate::ffi::http_chunk_msconnector_entity_body;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> std::ffi::c_int =
    crate::core_exports::http_chunk_msconnector_entity_close;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> std::ffi::c_int =
    crate::ffi::http_chunk_msconnector_entity_close;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> std::ffi::c_int =
    crate::core_exports::http_chunk_msconnector_abort_response;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> std::ffi::c_int =
    crate::ffi::http_chunk_msconnector_abort_response;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st, std::ffi::c_int) -> () =
    crate::core_exports::http_response_body_clear;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st, std::ffi::c_int) -> () =
    crate::ffi::http_response_body_clear;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> () =
    crate::core_exports::request_reset;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> () = crate::ffi::request_reset;

// Exact original delegate declarations checked against generated C prototypes.
const _: unsafe extern "C" fn(
    *mut crate::ffi::gw_handler_ctx,
    *mut crate::ffi::request_st,
) -> crate::ffi::handler_t = crate::control::native::h1_gateway::__ltt_c_gw_authorizer_ok;
const _: unsafe extern "C" fn(
    *mut crate::ffi::gw_handler_ctx,
    *mut crate::ffi::request_st,
) -> crate::ffi::handler_t = crate::ffi::__ltt_c_gw_authorizer_ok;
const _: unsafe extern "C" fn(*mut crate::ffi::gw_handler_ctx, *mut crate::ffi::request_st) -> () =
    crate::control::native::h1_gateway::__ltt_c_gw_connection_close;
const _: unsafe extern "C" fn(*mut crate::ffi::gw_handler_ctx, *mut crate::ffi::request_st) -> () =
    crate::ffi::__ltt_c_gw_connection_close;
const _: unsafe extern "C" fn(
    *mut crate::ffi::gw_handler_ctx,
    *mut crate::ffi::request_st,
    *mut crate::ffi::gw_proc,
) -> crate::ffi::handler_t = crate::control::native::h1_gateway::__ltt_c_gw_recv_response_error;
const _: unsafe extern "C" fn(
    *mut crate::ffi::gw_handler_ctx,
    *mut crate::ffi::request_st,
    *mut crate::ffi::gw_proc,
) -> crate::ffi::handler_t = crate::ffi::__ltt_c_gw_recv_response_error;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::connection,
) -> std::ffi::c_int = crate::control::native::h1_gateway::__ltt_c_h1_check_expect_100;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::connection,
) -> std::ffi::c_int = crate::ffi::__ltt_c_h1_check_expect_100;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::chunkqueue,
    *mut crate::ffi::chunkqueue,
) -> std::ffi::c_int = crate::control::native::h1_gateway::__ltt_c_h1_chunked;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::chunkqueue,
    *mut crate::ffi::chunkqueue,
) -> std::ffi::c_int = crate::ffi::__ltt_c_h1_chunked;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::chunkqueue,
    *mut crate::ffi::chunkqueue,
) -> std::ffi::c_int = crate::control::native::h1_gateway::__ltt_c_h1_read_body_unknown;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::chunkqueue,
    *mut crate::ffi::chunkqueue,
) -> std::ffi::c_int = crate::ffi::__ltt_c_h1_read_body_unknown;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::body::native::__ltt_c_http_chunk_append_buffer;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::ffi::__ltt_c_http_chunk_append_buffer;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const crate::ffi::buffer,
    std::ffi::c_int,
    crate::ffi::off_t,
) -> std::ffi::c_int = crate::body::native::__ltt_c_http_chunk_append_file_fd;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const crate::ffi::buffer,
    std::ffi::c_int,
    crate::ffi::off_t,
) -> std::ffi::c_int = crate::ffi::__ltt_c_http_chunk_append_file_fd;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const crate::ffi::buffer,
    std::ffi::c_int,
    crate::ffi::off_t,
    crate::ffi::off_t,
) -> () = crate::body::native::__ltt_c_http_chunk_append_file_fd_range;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const crate::ffi::buffer,
    std::ffi::c_int,
    crate::ffi::off_t,
    crate::ffi::off_t,
) -> () = crate::ffi::__ltt_c_http_chunk_append_file_fd_range;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::stat_cache_entry,
) -> std::ffi::c_int = crate::body::native::__ltt_c_http_chunk_append_file_ref;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::stat_cache_entry,
) -> std::ffi::c_int = crate::ffi::__ltt_c_http_chunk_append_file_ref;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::stat_cache_entry,
    crate::ffi::off_t,
    crate::ffi::off_t,
) -> () = crate::body::native::__ltt_c_http_chunk_append_file_ref_range;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::stat_cache_entry,
    crate::ffi::off_t,
    crate::ffi::off_t,
) -> () = crate::ffi::__ltt_c_http_chunk_append_file_ref_range;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    usize,
) -> std::ffi::c_int = crate::body::native::__ltt_c_http_chunk_append_mem;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    usize,
) -> std::ffi::c_int = crate::ffi::__ltt_c_http_chunk_append_mem;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> () =
    crate::body::native::__ltt_c_http_chunk_close;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> () =
    crate::ffi::__ltt_c_http_chunk_close;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    u32,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::body::native::__ltt_c_http_chunk_decode_append_trailers;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *const std::ffi::c_char,
    u32,
    *mut crate::ffi::buffer,
) -> std::ffi::c_int = crate::ffi::__ltt_c_http_chunk_decode_append_trailers;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::chunkqueue,
    usize,
) -> std::ffi::c_int = crate::body::native::__ltt_c_http_chunk_transfer_cqlen;
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::chunkqueue,
    usize,
) -> std::ffi::c_int = crate::ffi::__ltt_c_http_chunk_transfer_cqlen;
#[cfg(feature = "host-splice")]
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::http_response_opts,
    *mut crate::ffi::buffer,
    std::ffi::c_int,
    u32,
) -> std::ffi::c_int = crate::control::native::append::__ltt_c_http_response_append_splice;
#[cfg(feature = "host-splice")]
const _: unsafe extern "C" fn(
    *mut crate::ffi::request_st,
    *mut crate::ffi::http_response_opts,
    *mut crate::ffi::buffer,
    std::ffi::c_int,
    u32,
) -> std::ffi::c_int = crate::ffi::__ltt_c_http_response_append_splice;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st, std::ffi::c_int) -> () =
    crate::core_exports::__ltt_c_http_response_body_clear;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st, std::ffi::c_int) -> () =
    crate::ffi::__ltt_c_http_response_body_clear;
const _: unsafe extern "C" fn(*mut crate::ffi::server) -> crate::ffi::handler_t =
    crate::core_exports::__ltt_c_plugins_call_init;
const _: unsafe extern "C" fn(*mut crate::ffi::server) -> crate::ffi::handler_t =
    crate::ffi::__ltt_c_plugins_call_init;
const _: unsafe extern "C" fn(*mut crate::ffi::server) -> () =
    crate::core_exports::__ltt_c_plugins_free;
const _: unsafe extern "C" fn(*mut crate::ffi::server) -> () = crate::ffi::__ltt_c_plugins_free;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> () =
    crate::core_exports::__ltt_c_request_reset;
const _: unsafe extern "C" fn(*mut crate::ffi::request_st) -> () =
    crate::ffi::__ltt_c_request_reset;
