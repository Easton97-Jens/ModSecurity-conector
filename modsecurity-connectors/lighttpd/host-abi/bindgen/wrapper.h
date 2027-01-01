/* Declarations only for the existing external private callback row ABI. */
#include "first.h"
#include "base.h"
#include "request.h"
#include "reqpool.h"
#include "response.h"
#include "gw_backend.h"
#include "plugin.h"
#include "plugins.h"
#include "http_header.h"
#include "chunk.h"
#include "http_chunk.h"
#include "stat_cache.h"
#include "fdevent.h"
#include "log.h"
#include <errno.h>
#include <sys/stat.h>
typedef struct msconnector_plugin_fn_req_data {
    handler_t (*callback)(request_st *, void *);
    void *data;
} msconnector_plugin_fn_req_data;

/* Export selected SDK expressions; bindgen cannot expand the BV macro itself. */
enum {
    MSCONNECTOR_STREAM_REQUEST = FDEVENT_STREAM_REQUEST,
    MSCONNECTOR_STREAM_REQUEST_BUFMIN = FDEVENT_STREAM_REQUEST_BUFMIN,
    MSCONNECTOR_STREAM_REQUEST_POLLIN = FDEVENT_STREAM_REQUEST_POLLIN,
    MSCONNECTOR_STREAM_RESPONSE = FDEVENT_STREAM_RESPONSE,
    MSCONNECTOR_STREAM_RESPONSE_BUFMIN = FDEVENT_STREAM_RESPONSE_BUFMIN,
    MSCONNECTOR_STREAM_RESPONSE_POLLRDHUP = FDEVENT_STREAM_RESPONSE_POLLRDHUP,
};
#ifdef HAVE_SPLICE
enum { MSCONNECTOR_SELECTED_HAVE_SPLICE = 1 };
#else
enum { MSCONNECTOR_SELECTED_HAVE_SPLICE = 0 };
#endif
#ifdef LIGHTTPD_DEBUG_REQUEST_SET_STATE
enum { MSCONNECTOR_SELECTED_DEBUG_REQUEST_SET_STATE = 1 };
#else
enum { MSCONNECTOR_SELECTED_DEBUG_REQUEST_SET_STATE = 0 };
#endif

#include "http_status.h"
#include "sock_addr.h"
#if !defined(LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION)
#error "selected SDK must provide the genuine declared ABI2"
#elif LIGHTTPD_MSCONNECTOR_STREAM_HOOK_ABI_VERSION != 2
#error "unsupported stream hook ABI"
#endif
enum { MSCONNECTOR_SELECTED_PLUGIN_VERSION = LIGHTTPD_VERSION_ID };

/* Exact private signatures from the selected external C implementation. */
int http_chunk_decode_append_data(request_st *, buffer *);
int http_chunk_decode_append_trailers(request_st *, const char *, uint32_t, buffer *);
int http_response_append_buffer(request_st *, buffer *, int);
int http_response_append_mem(request_st *, const char *, uint32_t);
int http_response_append_splice(request_st *, http_response_opts *, buffer *, int, unsigned int);
handler_t http_response_prepare(request_st *);
handler_t gw_recv_response(gw_handler_ctx *, request_st *);
handler_t h1_reqbody_read(request_st *);
/* New Rust ABI2 callbacks/void-error exports; declarations, never implementations. */
int http_chunk_msconnector_entity_body(request_st *,const unsigned char *,size_t,int);
int http_chunk_msconnector_entity_close(request_st *);
int http_chunk_msconnector_abort_response(request_st *);
typedef int (*msconnector_owner_failure)(request_st *,void *,int);
void msconnector_lighttpd_host_body_error(request_st *,int);
int msconnector_lighttpd_register_body_failure_owner(request_st *,void *,msconnector_owner_failure);
int msconnector_lighttpd_unregister_body_failure_owner(request_st *,void *);

/* Exact original-delegate ABI declarations; actual definitions stay external. */
handler_t __ltt_c_plugins_call_init(server *);
void __ltt_c_plugins_free(server *);
void __ltt_c_http_response_body_clear(request_st *,int);
void __ltt_c_request_reset(request_st *);
int __ltt_c_http_chunk_append_mem(request_st *,const char *,size_t);
int __ltt_c_http_chunk_append_buffer(request_st *,buffer *);
int __ltt_c_http_chunk_append_file_fd(request_st *,const buffer *,int,off_t);
int __ltt_c_http_chunk_append_file_ref(request_st *,stat_cache_entry *);
void __ltt_c_http_chunk_append_file_fd_range(request_st *,const buffer *,int,off_t,off_t);
void __ltt_c_http_chunk_append_file_ref_range(request_st *,stat_cache_entry *,off_t,off_t);
int __ltt_c_http_chunk_transfer_cqlen(request_st *,chunkqueue *,size_t);
void __ltt_c_http_chunk_close(request_st *);
int __ltt_c_http_chunk_decode_append_trailers(request_st *,const char *,uint32_t,buffer *);
#ifdef HAVE_SPLICE
int __ltt_c_http_response_append_splice(request_st *,http_response_opts *,buffer *,int,unsigned int);
#endif
int __ltt_c_h1_check_expect_100(request_st *,connection *);
int __ltt_c_h1_chunked(request_st *,chunkqueue *,chunkqueue *);
int __ltt_c_h1_read_body_unknown(request_st *,chunkqueue *,chunkqueue *);
void __ltt_c_gw_connection_close(gw_handler_ctx *,request_st *);
handler_t __ltt_c_gw_authorizer_ok(gw_handler_ctx *,request_st *);
handler_t __ltt_c_gw_recv_response_error(gw_handler_ctx *,request_st *,gw_proc *);
