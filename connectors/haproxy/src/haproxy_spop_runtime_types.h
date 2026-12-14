/* SPDX-License-Identifier: Apache-2.0 */
/*
 * SPOP wire constants, runtime limits and shared state types.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */
#ifndef HAPROXY_SPOP_RUNTIME_TYPES_H
#define HAPROXY_SPOP_RUNTIME_TYPES_H

#define SPOP_FRAME_MAX 65536U
#define SPOP_MIN_FRAME_SIZE 256U
#define SPOP_FIN_FLAG 0x00000001U
#define SPOP_LEGACY_TIMEOUT_MS 2000U
#define SPOP_DEFAULT_MAX_TRANSACTIONS 4096U

#define SPOP_FRM_HAPROXY_HELLO 1U
#define SPOP_FRM_HAPROXY_DISCONNECT 2U
#define SPOP_FRM_NOTIFY 3U
#define SPOP_FRM_AGENT_HELLO 101U
#define SPOP_FRM_AGENT_DISCONNECT 102U
#define SPOP_FRM_ACK 103U

#define SPOP_DATA_BOOL 1U
#define SPOP_DATA_UINT32 3U
#define SPOP_DATA_IPV4 6U
#define SPOP_DATA_IPV6 7U
#define SPOP_DATA_STR 8U
#define SPOP_DATA_BIN 9U
#define SPOP_BOOL_TRUE 0x10U
#define SPOP_DATA_TYPE_MASK 0x0fU

#define SPOP_ACT_SET_VAR 1U
#define SPOP_SCOPE_TXN 2U
#define RUNTIME_PATH_LIMIT 4096U
#define RUNTIME_TEXT_LIMIT 65536U
#define SPOP_MIN_WORKER_COUNT 2U
#define SPOP_MAX_WORKER_COUNT 64U
#define SPOP_MAX_TRANSACTIONS 4096U
#define SPOP_MAX_TRANSACTION_SLOTS_TOTAL 65536U

typedef struct spop_buffer {
    unsigned char data[SPOP_FRAME_MAX];
    size_t len;
} spop_buffer;

typedef struct spop_frame {
    unsigned int type;
    uint32_t flags;
    uint64_t stream_id;
    uint64_t frame_id;
    unsigned char payload[SPOP_FRAME_MAX];
    size_t payload_len;
} spop_frame;

typedef struct hello_info {
    unsigned int max_frame_size;
    int has_supported_versions;
    int has_max_frame_size;
    int has_capabilities;
    int healthcheck;
} hello_info;

typedef struct runtime_header {
    char *name;
    char *value;
} runtime_header;

typedef struct notify_request {
    /* Protocol values, owned payload and presence markers retain the existing
     * direct access; HTTP route metadata has its own named state. */
    struct {
    char message_name[64];
    char request_id[128];
    char client_ip[64];
    char server_ip[64];
    char method[32];
    char path[MSCONNECTOR_MAX_PATH_LENGTH + 1U];
    char uri[MSCONNECTOR_MAX_PATH_LENGTH + 1U];
    char host[256];
    char test_header[1024];
    unsigned int client_port;
    unsigned int server_port;
    unsigned int response_status;
    };
    struct {
    runtime_header *headers;
    unsigned int header_count;
    unsigned char *body;
    size_t body_len;
    };
    struct {
    int has_notify;
    int has_request_id;
    int has_client_ip;
    int has_client_port;
    int has_server_ip;
    int has_server_port;
    int has_method;
    int has_path;
    int has_uri;
    int has_host;
    int has_test_header;
    int has_headers_bin;
    int has_headers_text;
    int has_body;
    int has_body_len_arg;
    };
    /* HTTP version and response route metadata parsed for this notify frame. */
    struct {
        int has_http_version;
        char http_version[4];
        unsigned int advertised_body_len;
        int has_response_status;
        int is_response;
        int is_response_body;
    } http_metadata;
} notify_request;

typedef struct agent_config {
    /* Keep each configuration concern independently bounded without changing
     * its C17 anonymous-member access at existing call sites. */
    struct {
    char host[128];
    unsigned int port;
    };
    struct {
    char ready_file[4096];
    char pid_file[4096];
    char port_file[4096];
    char log_file[4096];
    char decision_log[4096];
    char audit_log[4096];
    };
    struct {
    char modsecurity_conf[4096];
    char crs_root[4096];
    char rules_file[4096];
    char rules_dir[4096];
    };
    struct {
    char mode[32];
    char fail_mode[32];
    char runtime_mode[32];
    char variant[64];
    char case_name[256];
    char response_companion[32];
    char response_companion_socket[108];
    unsigned int response_companion_uid;
    unsigned int response_companion_gid;
    unsigned int expected_status;
    };
    struct {
    unsigned int response_body_timeout_ms;
    unsigned int spoe_timeout_ms;
    unsigned int worker_count;
    unsigned int max_transactions;
    int debug;
    int response_phases_enabled;
    };
} agent_config;

typedef struct transaction_slot {
    char request_id[128];
    haproxy_modsecurity_transaction *transaction;
    time_t updated;
} transaction_slot;

/* The SPOP socket reader is not the owner of a native ModSecurity
 * transaction.  Production operations are handed to this bounded,
 * single-owner queue.  Tasks are heap-owned and reference counted: a caller
 * may time out while the owner is still inside a native call, but the task
 * (and its transferred request payload) remains quarantined until the owner
 * marks it done.  This is deliberate: the native API has no cancellation
 * primitive, so freeing a timed-out stack task would be a use-after-free. */
#define SPOP_OWNER_QUEUE_CAPACITY 128U
#define SPOP_OWNER_QUEUE_WAIT_MS 100U
#define SPOP_OWNER_CALLER_WAIT_MS 1000U
#define SPOP_OWNER_SHUTDOWN_WAIT_MS 1000U
#define SPOP_OWNER_RESTART_EXIT_CODE 75
#define SPOP_RUNTIME_CLEANUP_FAILURE 77

typedef enum spop_owner_task_state {
    SPOP_OWNER_TASK_QUEUED = 0,
    SPOP_OWNER_TASK_RUNNING,
    SPOP_OWNER_TASK_CANCEL_REQUESTED,
    SPOP_OWNER_TASK_DONE
} spop_owner_task_state;

typedef struct spop_owner_task {
    void (*run)(void *context);
    void *context;
    void (*destroy_context)(void *context);
    void (*copy_result)(const void *context, void *result);
    void *result;
    pthread_mutex_t lock;
    pthread_cond_t completed;
    unsigned int references;
    spop_owner_task_state state;
} spop_owner_task;

typedef struct spop_owner_queue {
    pthread_mutex_t lock;
    pthread_cond_t available;
    pthread_cond_t space;
    pthread_cond_t submitters_done;
    pthread_cond_t owner_stopped;
    spop_owner_task *tasks[SPOP_OWNER_QUEUE_CAPACITY];
    size_t head;
    size_t tail;
    size_t count;
    size_t submitters;
    int stopping;
    int owner_exited;
    atomic_int restart_required;
    int listener_fd;
    int initialized;
    pthread_t owner;
    struct agent_state *state;
} spop_owner_queue;

typedef struct agent_state {
    agent_config config;
    haproxy_modsecurity_engine *engine;
    transaction_slot *transactions;
    size_t transaction_capacity;
    FILE *log;
    FILE *decision_log;
    pthread_mutex_t decision_log_lock;
    int decision_log_lock_initialized;
    /* Protected by decision_log_lock; one failed physical sink stays terminal. */
    msconnector_error decision_log_error;
    spop_owner_queue owner_queue;
    haproxy_spop_response_companion_backend response_backend;
    haproxy_spop_response_companion_slot *response_slots;
    msconnector_response_companion_transport response_transport;
    int response_transport_started;
    int response_backend_initialized;
} agent_state;

#endif /* HAPROXY_SPOP_RUNTIME_TYPES_H */
