/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Private interface of the SPOP runtime modules. Only
 * haproxy_spop_diagnostic_runtime.c and haproxy_spop_runtime_*.c include
 * it; each module keeps everything else static.
 */
#ifndef HAPROXY_SPOP_RUNTIME_INTERNAL_H
#define HAPROXY_SPOP_RUNTIME_INTERNAL_H

#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif

#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <netinet/in.h>
#include <poll.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/time.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <pthread.h>
#include "../../../common/runtime/accept_retry.h"
#include "haproxy_modsecurity_binding.h"
#include "haproxy_spop_response_companion_backend.h"
#include "msconnector/event.h"
#include "msconnector/event_jsonl.h"
#include "msconnector/late_intervention.h"
#include "msconnector/limits.h"
#include "msconnector/memory.h"
#include "msconnector/transaction_contract.h"

#include "haproxy_spop_runtime_types.h"

#define log_line(log, ...) \
    do { \
        if ((log) != 0) { \
            (void)pthread_mutex_lock(&runtime_log_lock); \
            if (begin_log_line(log)) { \
                (void)fprintf((log), __VA_ARGS__); \
                end_log_line(log); \
            } \
            (void)pthread_mutex_unlock(&runtime_log_lock); \
        } \
    } while (0)
#define KEY_EQUALS_LITERAL(key, key_len, expected) \
    key_equals_literal((key), (key_len), (const unsigned char *)(expected), sizeof(expected) - 1U)
#define SPOP_BRIDGE_MAX_HEADERS 128U
typedef struct spop_accept_loop_config {
    int listen_fd;
    agent_state *state;
    FILE *log;
    int max_connections;
    const char *rules_file;
    const char *crs_preamble_file;
    unsigned int timeout_ms;
    unsigned int worker_limit;
} spop_accept_loop_config;

typedef struct legacy_server_config {
    const char *host;
    unsigned int port;
    const char *ready_file;
    const char *pid_file;
    const char *port_file;
    const char *log_file;
    const char *rules_file;
    const char *crs_preamble_file;
} legacy_server_config;

/* haproxy_spop_runtime_support.c */
extern volatile sig_atomic_t stop_requested;
extern const unsigned char empty_value[1];
extern pthread_mutex_t runtime_log_lock;
extern pthread_mutex_t legacy_evaluation_lock;
int install_signal_handlers(void);
int begin_log_line(FILE *log);
void end_log_line(FILE *log);
int bounded_cstring_length(const char *value, size_t max_len, size_t *out_len);
size_t safe_cstring_length(const char *value, size_t max_len);
int close_owned_stream(FILE **stream, int owns_stream);
FILE *open_private_file(const char *path, int append);
int mkdir_p(const char *path);
int dirname_to_buffer(const char *path, char *out, size_t out_len);
int write_text_contents(const char *path, const char *contents);
int write_unsigned_text_file(const char *path, unsigned int value);
int write_process_id_file(const char *path, pid_t process_id);
uint64_t monotonic_milliseconds(void);
void log_peer_failure_rate_limited(FILE *log);
int read_full_until(int fd, void *buf, size_t len, uint64_t deadline);
int write_full_until(int fd, const void *buf, size_t len, uint64_t deadline);

/* haproxy_spop_runtime_wire.c */
int append_byte(spop_buffer *buf, unsigned int value);
int append_bytes(spop_buffer *buf, const void *data, size_t data_len, size_t len);
int append_uint32(spop_buffer *buf, uint32_t value);
int append_varint(spop_buffer *buf, uint64_t value);
int read_byte(const unsigned char *data, size_t len, size_t *pos,
        unsigned char *value);
int read_varint(const unsigned char *data, size_t len, size_t *pos, uint64_t *value);
int append_string(spop_buffer *buf, const char *value);
int append_typed_string(spop_buffer *buf, const char *value);
int append_typed_uint32(spop_buffer *buf, unsigned int value);
int append_typed_bool(spop_buffer *buf, int value);
int append_kv_string(spop_buffer *buf, const char *key, const char *value);
int append_kv_empty_string(spop_buffer *buf, const char *key);
int append_kv_uint32(spop_buffer *buf, const char *key, unsigned int value);
int read_string_ref(const unsigned char *data, size_t len, size_t *pos, const unsigned char **str, size_t *str_len);
int key_equals_literal(const unsigned char *key, size_t key_len, const unsigned char *expected, size_t expected_len);
int contains_bytes(const unsigned char *value, size_t value_len, const char *needle);
int skip_typed_data(const unsigned char *data, size_t len, size_t *pos);
void copy_spop_string(char *out, size_t out_len, const unsigned char *value, size_t value_len);
void copy_cstring(char *out, size_t out_len, const char *value);
char *dup_bytes_as_cstring(const unsigned char *value, size_t value_len);
char *dup_header_name(const unsigned char *value, size_t value_len);
int copy_bytes(unsigned char **out, size_t *out_len, const unsigned char *value, size_t value_len);

/* haproxy_spop_runtime_notify.c */
void free_notify_request(notify_request *request);
void parse_disconnect_payload(
        const unsigned char *data,
        size_t len,
        unsigned int *status_code,
        char *message,
        size_t message_len);
int parse_notify_payload(const unsigned char *data, size_t len, notify_request *request);

/* haproxy_spop_runtime_frames.c */
int build_set_var_blocked_payload(spop_buffer *payload);
int build_decision_ack_payload(
        spop_buffer *payload,
        const haproxy_modsecurity_decision *decision,
        const char *error_text,
        int enforce_disruptive,
        const char *response_handle);
int parse_hello_payload(const unsigned char *data, size_t len, hello_info *hello);
int send_frame(int fd, unsigned int type, uint64_t stream_id,
        uint64_t frame_id, const spop_buffer *payload);
int send_frame_timeout(int fd, unsigned int type, uint64_t stream_id,
        uint64_t frame_id, const spop_buffer *payload, unsigned int timeout_ms);
int recv_frame(int fd, spop_frame *frame, unsigned int timeout_ms);
int send_agent_hello(int fd, unsigned int max_frame_size,
        unsigned int timeout_ms);
int send_agent_disconnect(int fd, unsigned int code, const char *message,
        unsigned int timeout_ms);

/* haproxy_spop_runtime_config.c */
void config_init(agent_config *config);
int parse_bounded_uint_range(const char *value, unsigned long minimum,
        unsigned long maximum, unsigned int *out);
int valid_fail_mode(const char *value);
int valid_loopback_host(const char *value);
int config_set(agent_config *config, const char *key, const char *value);
int load_config_file(agent_config *config, const char *path);
int mode_enforces(const agent_config *config);

/* haproxy_spop_runtime_decision_log.c */
const char *safe_decision_name(
        const char *decision_text,
        const haproxy_modsecurity_decision *decision);
const char *safe_decision_reason_code(
        const haproxy_modsecurity_decision *decision,
        int modsecurity_processed,
        const char *decision_text);
int decision_log_write(
        agent_state *state,
        const notify_request *request,
        const haproxy_modsecurity_decision *decision,
        int modsecurity_processed,
        const char *decision_text);
int decision_log_write_request_complete(
        agent_state *state,
        const notify_request *request,
        const haproxy_modsecurity_decision *decision,
        const char *decision_text,
        const haproxy_modsecurity_transaction *transaction);
int decision_log_failed(agent_state *state);

/* haproxy_spop_runtime_transactions.c */
int production_config_has_safe_peer_limits(const agent_config *config);
int transaction_cache_init(agent_state *state);
int transaction_cache_store(
        agent_state *state,
        const char *request_id,
        haproxy_modsecurity_transaction *transaction);
haproxy_modsecurity_transaction *transaction_cache_take(
        agent_state *state,
        const char *request_id);
void transaction_cache_destroy(agent_state *state);
int send_empty_ack(int fd, const spop_frame *frame, unsigned int timeout_ms);
void ensure_notify_request_id(notify_request *request, const spop_frame *frame);
const char *set_processing_failure(
        const agent_state *state,
        haproxy_modsecurity_decision *decision,
        int phase,
        const char *reason);
const char *set_admission_failure(
        haproxy_modsecurity_decision *decision,
        int phase,
        const char *reason);
const char *set_response_correlation_failure(
        haproxy_modsecurity_decision *decision,
        int phase);
const char *set_response_phase_disabled_failure(
        haproxy_modsecurity_decision *decision,
        int phase);
int protocol_failure_requires_enforcement(const char *decision_text);
int send_malformed_notify_outcome(
        int fd,
        const spop_frame *frame,
        agent_state *state,
        FILE *log);
const char *notify_request_method(const notify_request *request);
const char *notify_request_uri(const notify_request *request);
const char *notify_request_path(const notify_request *request);
const char *notify_request_host(const notify_request *request);
int notify_request_has_required_endpoints(const notify_request *request);
const char *notify_test_header(const notify_request *request);
void build_response_from_notify(
        const notify_request *request,
        haproxy_modsecurity_response *response);

/* haproxy_spop_runtime_production.c */
int spop_owner_cond_init(pthread_cond_t *condition);
int spop_owner_task_initialize(
        spop_owner_task *task,
        void (*run)(void *context),
        void *context,
        void (*destroy_context)(void *context),
        void (*copy_result)(const void *context, void *result),
        void *result);
int spop_owner_queue_admit(
        spop_owner_queue *queue,
        spop_owner_task *task,
        const struct timespec *deadline);
int spop_owner_task_wait(spop_owner_queue *queue,
        spop_owner_task *task, unsigned int timeout_ms);
void build_modsecurity_request_from_notify(
        const notify_request *request,
        const char *rules_file,
        haproxy_modsecurity_request *modsec_request);
int process_production_notify(
        int fd,
        const spop_frame *frame,
        agent_state *state,
        FILE *log,
        notify_request *request);

/* haproxy_spop_runtime_owner_queue.c */
unsigned int spop_owner_timeout_ms(unsigned int timeout_ms,
        unsigned int fallback_ms);
void spop_owner_task_request_cancel(spop_owner_task *task);
void spop_owner_queue_request_restart(spop_owner_queue *queue);
void spop_owner_task_release(spop_owner_task *task);
int spop_owner_deadline(struct timespec *deadline, unsigned int timeout_ms);
int spop_owner_queue_init(agent_state *state);
void spop_owner_queue_set_listener(agent_state *state, int listener_fd);
int spop_owner_queue_requires_restart(const agent_state *state);
int spop_owner_queue_destroy(agent_state *state);
int spop_owner_queue_submit(
        agent_state *state,
        void (*run)(void *context),
        void *context,
        void (*destroy_context)(void *context),
        void (*copy_result)(const void *context, void *result),
        void *result,
        unsigned int timeout_ms);

/* haproxy_spop_runtime_native_bridge.c */
int spop_response_companion_owner_dispatch(
        void *opaque, haproxy_modsecurity_transaction *transaction,
        const haproxy_spop_response_companion_owner_command *command,
        msconnector_decision *decision, msconnector_error *error,
        int *transaction_consumed);

/* haproxy_spop_runtime_connections.c */
int bind_localhost(const char *host, unsigned int port, unsigned int *bound_port);
int accept_loop(const spop_accept_loop_config *config);
int write_server_runtime_files(
        const char *pid_file,
        const char *port_file,
        const char *ready_file,
        unsigned int bound_port);
int run_server(const legacy_server_config *config);

/* haproxy_spop_runtime_agent.c */
int run_agent_server(const agent_config *config);

#endif /* HAPROXY_SPOP_RUNTIME_INTERNAL_H */
