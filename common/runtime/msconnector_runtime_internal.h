/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Private interface of the Common runtime. Only msconnector_runtime.c and its
 * modules (msconnector_runtime_<area>.c) include this header; connectors use
 * msconnector_runtime.h.
 */
#ifndef MSCONNECTOR_RUNTIME_INTERNAL_H
#define MSCONNECTOR_RUNTIME_INTERNAL_H

#if !defined(_WIN32) && !defined(_DEFAULT_SOURCE)
#define _DEFAULT_SOURCE
#endif
#if !defined(_WIN32) && !defined(_POSIX_C_SOURCE)
#define _POSIX_C_SOURCE 200809L
#endif

#include "msconnector_runtime.h"

#include "modsecurity/modsecurity.h"
#include "modsecurity/rules_set.h"
#include "modsecurity/transaction.h"

#include "msconnector/body_policy.h"
#include "msconnector/block_statuses.h"
#include "msconnector/config.h"
#include "msconnector/config_parser.h"
#include "msconnector/decision_action.h"
#include "msconnector/directive_adapter.h"
#include "msconnector/dos_guard.h"
#include "msconnector/event_jsonl.h"
#include "msconnector/flow_guard.h"
#include "msconnector/headers.h"
#include "msconnector/http_status.h"
#include "msconnector/integrity_event.h"
#include "msconnector/intervention.h"
#include "msconnector/transaction_contract.h"
#include "msconnector/limits.h"
#include "msconnector/memory.h"
#include "msconnector/modsecurity_engine.h"
#include "msconnector/native_result.h"
#include "msconnector/path_policy.h"
#include "msconnector/rule_id.h"
#include "msconnector/rule_loader.h"
#include "msconnector/transaction_id.h"

#include <ctype.h>
#include <errno.h>
#include <inttypes.h>
#include <pthread.h>
#include <sched.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#if defined(__linux__)
#include <sys/random.h>
#endif

#if !defined(_WIN32)
#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>
#endif

#define RUNTIME_NAME_SIZE 64U
#define RUNTIME_PATH_SIZE 4096U
#define RUNTIME_INLINE_RULE_SIZE 8192U
#define RUNTIME_HEADER_NAME_SIZE 256U
#define RUNTIME_CONFIG_LINE_SIZE 12288U
#define RUNTIME_REASON_SIZE 256U
#define RUNTIME_REDIRECT_SIZE 1024U
#define RUNTIME_TIMESTAMP_SIZE 32U
#define RUNTIME_METHOD_SIZE 256U
#define RUNTIME_URI_SIZE 16384U
#define RUNTIME_HTTP_VERSION_SIZE 64U
#define RUNTIME_ADDRESS_SIZE 1024U
#define RUNTIME_EVENT_METHOD_SIZE 64U
#define RUNTIME_EVENT_URI_SIZE 256U
#define RESPONSE_COMPANION_PRECLAIM_TTL_MS 5000ULL
#define RUNTIME_EVENT_CLIENT_IP_SIZE 64U
#define RUNTIME_EVENT_CONTENT_TYPE_SIZE 256U
#define RUNTIME_INTEGRATION_MODE_SIZE 64U

typedef struct msconnector_runtime_owned_config {
    char rules_inline[RUNTIME_INLINE_RULE_SIZE];
    char rules_file[RUNTIME_PATH_SIZE];
    char rules_remote_key[RUNTIME_HEADER_NAME_SIZE];
    char rules_remote_url[RUNTIME_PATH_SIZE];
    char transaction_id[RUNTIME_HEADER_NAME_SIZE];
    char transaction_id_header[RUNTIME_HEADER_NAME_SIZE];
    char event_path[RUNTIME_PATH_SIZE];
} msconnector_runtime_owned_config;

typedef struct msconnector_native_transaction {
    Transaction *transaction;
    char rule_id[MSCONNECTOR_MAX_RULE_ID_LENGTH];
    char reason[RUNTIME_REASON_SIZE];
    char redirect_url[RUNTIME_REDIRECT_SIZE];
    msconnector_decision pending_request_decision;
    int request_decision_pending;
    msconnector_decision pending_response_decision;
    int response_decision_pending;
    int request_partial_observed;
} msconnector_native_transaction;

typedef struct msconnector_runtime_event_metadata {
    char transaction_id[MSCONNECTOR_MAX_TRANSACTION_ID_LENGTH];
    char request_method[RUNTIME_EVENT_METHOD_SIZE];
    char request_uri[RUNTIME_EVENT_URI_SIZE];
    char request_client_ip[RUNTIME_EVENT_CLIENT_IP_SIZE];
    char response_content_type[RUNTIME_EVENT_CONTENT_TYPE_SIZE];
    int truncated;
} msconnector_runtime_event_metadata;

struct msconnector_runtime {
    char connector_name[RUNTIME_NAME_SIZE];
    char integration_mode[RUNTIME_INTEGRATION_MODE_SIZE];
    const msconnector_transaction_profile *profile;
    msconnector_config config;
    msconnector_runtime_owned_config owned;
    msconnector_body_policy body_policy;
    msconnector_resource_limits limits;
    /* Response companion registry limits and capability lifetime. */
    struct {
        size_t pending_limit;
        size_t total_limit;
        uint64_t ttl_ms;
    } response_companion;
    msconnector_modsecurity_engine engine;
    ModSecurity *modsecurity;
    FILE *event_file;
    /* Only the shared JSONL sink and integrity hash chain are serialized.
     * Loaded engine/rules/configuration are immutable while transactions run;
     * each independently owned native transaction can evaluate concurrently. */
    pthread_mutex_t event_lock;
    int event_lock_initialized;
    uint64_t previous_event_hash;
    atomic_ulong transaction_counter;
};

struct msconnector_runtime_transaction {
    msconnector_runtime *runtime;
    msconnector_modsecurity_transaction modsecurity;
    msconnector_flow_guard flow;
    msconnector_transaction_contract contract;
    msconnector_runtime_event_metadata metadata;
    struct {
        char run_id[MSCONNECTOR_RUNTIME_PROVENANCE_TEXT_SIZE];
        char transport_case_id[MSCONNECTOR_RUNTIME_PROVENANCE_TEXT_SIZE];
        char connection_id[MSCONNECTOR_RUNTIME_PROVENANCE_TEXT_SIZE];
        int connection_reused;
    } provenance;
    msconnector_runtime_body_progress request_body;
    msconnector_runtime_body_progress response_body;
    int response_original_status;
    int native_started;
    int request_blocked;
    int native_body_limit_status;
    int response_headers_processed;
    int response_headers_sent;
    int defer_request_body_eos;
    int response_body_started;
    int host_action_event_emitted;
    int terminal_event_emitted;
    /* Retain the first event failure class, not a boolean that would turn
     * physical I/O failure into an event-size error on the next callback.
     * Zero means no failure. No borrowed error text or body is retained. */
    msconnector_error_code event_write_failed;
    /* Completion retains transferred ownership and once-only cleanup state.
     * A finish attempt's result remains stable on re-entry. */
    struct {
        int response_companion_handed_off;
        unsigned long cleanup_event_sequence;
        int cleanup_event_attempted;
        int finish_attempted;
        msconnector_error_code finish_error;
        int finished;
        /* Set only by a validated late Safe P4 rule event. A failed optional
         * event is diagnosed once and never becomes a sticky processing error. */
        int optional_safe_rule;
        msconnector_error_code optional_event_error;
    } completion;
};

typedef struct msconnector_runtime_begin_options {
    int defer_request_body_eos;
    const msconnector_runtime_trusted_provenance *provenance;
    const char *run_id;
} msconnector_runtime_begin_options;

typedef struct msconnector_runtime_host_action {
    msconnector_decision_action actual_action;
    int visible_http_status;
    const char *transport_result;
    int connection_aborted;
} msconnector_runtime_host_action;

enum {
    RUNTIME_EVENT_WRITE_FAILED = 0,
    RUNTIME_EVENT_WRITTEN = 1,
    RUNTIME_EVENT_DROPPED = 2
};

/*
 * Functions that one module defines and others call. They keep external
 * linkage only between the runtime modules: hidden visibility keeps them out
 * of the dynamic symbol table of a connector module or library.
 */
#if defined(__GNUC__) || defined(__clang__)
#define MSCONNECTOR_RUNTIME_INTERNAL __attribute__((visibility("hidden")))
#else
#define MSCONNECTOR_RUNTIME_INTERNAL
#endif

/* msconnector_runtime.c */
MSCONNECTOR_RUNTIME_INTERNAL void set_text_error(char *error, size_t error_len, const char *message);

MSCONNECTOR_RUNTIME_INTERNAL int runtime_error(
    msconnector_error *error,
    msconnector_error_code code,
    const char *message,
    const char *source);

MSCONNECTOR_RUNTIME_INTERNAL int replay_event_write_failure(
    const msconnector_runtime_transaction *transaction,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL FILE *open_event_file_secure(const char *path);

MSCONNECTOR_RUNTIME_INTERNAL uint64_t transaction_now_ms(void);

MSCONNECTOR_RUNTIME_INTERNAL int contract_error(
    msconnector_error *error,
    int transition,
    const char *message);

MSCONNECTOR_RUNTIME_INTERNAL int string_is_empty(const char *value);

MSCONNECTOR_RUNTIME_INTERNAL int runtime_event_lock(msconnector_runtime *runtime,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL void runtime_event_unlock(msconnector_runtime *runtime);

MSCONNECTOR_RUNTIME_INTERNAL msconnector_runtime *transaction_mutable_runtime(
    msconnector_runtime_transaction *transaction);

MSCONNECTOR_RUNTIME_INTERNAL int append_request_body_to_engine(
    msconnector_runtime_transaction *transaction,
    const unsigned char *data,
    size_t append_size,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int finish_request_body_in_engine(
    msconnector_runtime_transaction *transaction,
    msconnector_decision *decision,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int valid_host_action(msconnector_decision_action action);

MSCONNECTOR_RUNTIME_INTERNAL int valid_host_transport_result(const char *value);

MSCONNECTOR_RUNTIME_INTERNAL const char *phase4_mode_name(enum msconnector_phase4_mode mode);

MSCONNECTOR_RUNTIME_INTERNAL int bounded_c_string(
    const char *value,
    size_t capacity,
    int required);

MSCONNECTOR_RUNTIME_INTERNAL int validate_request_input(
    const msconnector_request *request,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int validate_response_input(
    const msconnector_response *response,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL size_t header_bytes(const msconnector_header *headers, size_t header_count);

MSCONNECTOR_RUNTIME_INTERNAL int contract_host_id_for_request(
    const msconnector_runtime *runtime,
    const msconnector_transaction_profile *profile,
    const msconnector_request *request,
    char out[MSCONNECTOR_TRANSACTION_CONTRACT_HOST_ID_SIZE]);

/* msconnector_runtime_config.c */
MSCONNECTOR_RUNTIME_INTERNAL int load_runtime_config(
    msconnector_runtime *runtime,
    const char *connector_name,
    const char *config_path,
    char *error,
    size_t error_len);

/* msconnector_runtime_events.c */
MSCONNECTOR_RUNTIME_INTERNAL void record_request_event_metadata(
    msconnector_runtime_transaction *transaction,
    const msconnector_request *request);

MSCONNECTOR_RUNTIME_INTERNAL void record_response_event_metadata(
    msconnector_runtime_transaction *transaction,
    const msconnector_response *response);

MSCONNECTOR_RUNTIME_INTERNAL int emit_decision_event(
    msconnector_runtime_transaction *transaction,
    const msconnector_decision *decision,
    const msconnector_runtime_host_action *host_action,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL enum msconnector_phase contract_terminal_phase(
    const msconnector_transaction_contract *contract);

MSCONNECTOR_RUNTIME_INTERNAL int emit_contract_terminal_event(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int reserve_cleanup_event_sequence(msconnector_runtime_transaction *transaction,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int emit_cleanup_event(msconnector_runtime_transaction *transaction,
    msconnector_error *error);

/* msconnector_runtime_transaction.c */
MSCONNECTOR_RUNTIME_INTERNAL int mark_flow(
    msconnector_runtime_transaction *transaction,
    enum msconnector_phase phase,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int begin_contract_phase(
    msconnector_runtime_transaction *transaction,
    enum msconnector_phase phase,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int begin_companion_contract_phase(
    msconnector_runtime_transaction *transaction,
    enum msconnector_phase phase,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int begin_or_resume_streaming_body_phase(
    msconnector_runtime_transaction *transaction,
    enum msconnector_phase phase,
    int companion,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int complete_contract_phase(
    msconnector_runtime_transaction *transaction,
    enum msconnector_phase phase,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int handle_decision(
    msconnector_runtime_transaction *transaction,
    const msconnector_decision *decision,
    msconnector_error *error,
    int *terminal);

/* msconnector_runtime_response.c */
MSCONNECTOR_RUNTIME_INTERNAL int process_companion_response_headers(
    msconnector_runtime_transaction *transaction,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int append_companion_response_body_chunk(
    msconnector_runtime_transaction *transaction,
    const unsigned char *data,
    size_t size,
    msconnector_error *error);

MSCONNECTOR_RUNTIME_INTERNAL int finish_companion_response_body(
    msconnector_runtime_transaction *transaction,
    msconnector_decision *decision,
    msconnector_error *error);

#endif
