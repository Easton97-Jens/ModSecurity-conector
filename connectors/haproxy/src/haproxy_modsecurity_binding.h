/* SPDX-License-Identifier: Apache-2.0 */
#ifndef HAPROXY_MODSECURITY_BINDING_H
#define HAPROXY_MODSECURITY_BINDING_H

#include <stddef.h>
#include "msconnector/error.h"
#include "msconnector/config.h"
#include "msconnector/crs.h"
#include "msconnector/decision_action.h"
#include "msconnector/transaction_contract.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Validate a literal Location value without truncation or log-format parsing.
 * capacity includes the required terminator; the native decision owns its copy. */
static inline int haproxy_modsecurity_redirect_url_length(
    const char *value, size_t capacity, size_t *length) {
    if (value == NULL || length == NULL || capacity == 0U || value[0] == '\0') {
        return 0;
    }
    for (size_t index = 0U; index < capacity; ++index) {
        unsigned char byte = (unsigned char)value[index];
        if (byte == 0U) { *length = index; return 1; }
        if (byte < 0x20U || byte == 0x7fU) { return 0; }
    }
    return 0;
}

typedef struct haproxy_modsecurity_decision {
    int disruptive;
    int status;
    int body_limit;
    int phase;
    int rule_id;
    int anomaly_score;
    msconnector_transaction_error_class error_class;
    char action[32];
    char redirect_url[1024];
    char log_message[512];
} haproxy_modsecurity_decision;

typedef struct haproxy_modsecurity_header {
    const char *name;
    const char *value;
} haproxy_modsecurity_header;

typedef struct haproxy_modsecurity_request {
    const char *request_id;
    const char *client_ip;
    int client_port;
    const char *server_ip;
    int server_port;
    const char *method;
    const char *uri;
    /* Native API token: 1.0, 1.1 or 2.0; absent/unsupported fails admission. */
    const char *http_version;
    const haproxy_modsecurity_header *headers;
    unsigned int header_count;
    const unsigned char *body;
    unsigned int body_len;
    const char *rules_file;
} haproxy_modsecurity_request;

typedef struct haproxy_modsecurity_response {
    int status;
    const char *protocol;
    const haproxy_modsecurity_header *headers;
    unsigned int header_count;
    const unsigned char *body;
    unsigned int body_len;
} haproxy_modsecurity_response;

typedef struct haproxy_modsecurity_engine_config {
    msconnector_config common_config;
    msconnector_crs_config crs_config;
    const char *connector_info;
    const char *modsecurity_conf;
    const char *crs_root;
    const char *rules_file;
    const char *rules_dir;
} haproxy_modsecurity_engine_config;

typedef struct haproxy_modsecurity_engine haproxy_modsecurity_engine;
typedef struct haproxy_modsecurity_transaction haproxy_modsecurity_transaction;

const char *haproxy_modsecurity_binding_scope(void);
int haproxy_modsecurity_engine_create(
    const haproxy_modsecurity_engine_config *config,
    haproxy_modsecurity_engine **engine,
    haproxy_modsecurity_decision *decision);
void haproxy_modsecurity_engine_destroy(haproxy_modsecurity_engine *engine);
int haproxy_modsecurity_transaction_begin(
    haproxy_modsecurity_engine *engine,
    const haproxy_modsecurity_request *request,
    haproxy_modsecurity_decision *decision,
    haproxy_modsecurity_transaction **transaction);
/* Atomic P1/P2 finite authorization. Response phases and companion handoff
 * are deliberately unavailable; finish consumes the transaction exactly once. */
int haproxy_modsecurity_transaction_begin_request_authorization(
    haproxy_modsecurity_engine *engine,
    const haproxy_modsecurity_request *request,
    haproxy_modsecurity_decision *decision,
    haproxy_modsecurity_transaction **transaction);
/* Start a transaction through Phase 1 only.  Hosts that receive request data
 * incrementally must use this entry point followed by append_request_body_chunk
 * for each borrowed chunk and finish_request_body exactly once at request EOS.
 * The legacy transaction_begin() wrapper remains atomic for the SPOP path. */
int haproxy_modsecurity_transaction_begin_request(
    haproxy_modsecurity_engine *engine,
    const haproxy_modsecurity_request *request,
    haproxy_modsecurity_decision *decision,
    haproxy_modsecurity_transaction **transaction);
/* Selects one explicit HAProxy host profile for a streaming transaction.
 * The generic begin_request() entry point remains the SPOE/SPOP compatibility
 * wrapper. HTX callers must select ``haproxy-htx`` so the shared contract
 * cannot silently inherit the SPOE/SPOP connector identity. */
int haproxy_modsecurity_transaction_begin_request_with_profile(
    haproxy_modsecurity_engine *engine,
    const haproxy_modsecurity_request *request,
    const char *profile_id,
    haproxy_modsecurity_decision *decision,
    haproxy_modsecurity_transaction **transaction);
/* Borrowed request chunks are never retained by the binding.  Phase 2 is
 * evaluated only by finish_request_body() at the host request EOS. */
int haproxy_modsecurity_transaction_append_request_body_chunk(
    haproxy_modsecurity_transaction *transaction,
    const unsigned char *body,
    unsigned int body_len,
    haproxy_modsecurity_decision *decision);
int haproxy_modsecurity_transaction_finish_request_body(
    haproxy_modsecurity_transaction *transaction,
    haproxy_modsecurity_decision *decision);
/* Borrowed metadata for a successfully completed native P2, before response
 * processing or companion handoff. No body bytes or host-supplied EOS/counters
 * are accepted. Inspected bytes come from the native retained P2 buffer;
 * native ProcessPartial remains Allow with a shorter count/body_truncated.
 * Returns 1 only for this live transaction's healthy Allow. */
int haproxy_modsecurity_transaction_request_body_event(
    const haproxy_modsecurity_transaction *transaction, msconnector_event *event,
    msconnector_error *error);
/* SPOE/SPOP owns the native ModSecurity transaction.  Its P3/P4 bridge must
 * explicitly move the Common contract into the response-companion state and
 * then claim it in that same owner process.  Direct HAProxy HTX transactions
 * must not call either function. */
int haproxy_modsecurity_transaction_handoff_response_companion(
    haproxy_modsecurity_transaction *transaction);
int haproxy_modsecurity_transaction_claim_response_companion(
    haproxy_modsecurity_transaction *transaction);
/* Borrowed transaction remains owned by the caller; do not query after finish. */
msconnector_transaction_error_class haproxy_modsecurity_transaction_error_class(
        const haproxy_modsecurity_transaction *transaction);

int haproxy_modsecurity_transaction_set_response_commit_state(
    haproxy_modsecurity_transaction *transaction,
    int headers_sent, int body_started);
int haproxy_modsecurity_transaction_record_response_companion_outcome(
    haproxy_modsecurity_transaction *transaction,
    msconnector_decision_action actual_action,
    const char *transport_result,
    int visible_http_status, int connection_aborted);
/* Reserve this owner's one event-emission attempt: 1 first, 2 already begun,
 * 0 invalid native state. An attempted/failed write is never replayed. */
int haproxy_modsecurity_transaction_begin_p4_match_events(
    haproxy_modsecurity_transaction *transaction, msconnector_error *error);
typedef enum haproxy_modsecurity_p4_event_result {
    HAPROXY_MODSECURITY_P4_EVENT_ERROR = 0,
    HAPROXY_MODSECURITY_P4_EVENT_MATCH = 1,
    HAPROXY_MODSECURITY_P4_EVENT_COMPLETE = 2,
    HAPROXY_MODSECURITY_P4_EVENT_INCOMPLETE = 3
} haproxy_modsecurity_p4_event_result;
/* Enumerate genuine new logged native rule IDs between first P4 input and
 * successful P4 EOS in order from zero. MATCH is followed by one COMPLETE
 * event, including zero-match snapshots. INCOMPLETE carries an explicit
 * observation event and never means exhaustion or a new product block.
 * ERROR is an invalid call or event construction failure. SPOP requires its
 * claimed owner, and normal native EOS observations precede any host OUTCOME.
 * Without OUTCOME, actual_action is absent and transport is not_observable.
 * Event pointers remain borrowed until finish. */
haproxy_modsecurity_p4_event_result haproxy_modsecurity_transaction_p4_match_event(
    haproxy_modsecurity_transaction *transaction, size_t index,
    msconnector_event *event, char *rule_id, size_t rule_id_size,
    msconnector_error *error);
/* Borrowed metadata snapshot, valid only during this owner call before finish.
 * Requires a validated, recorded response OUTCOME; native contract supplies
 * phase/rule/correlation/commit. Returns 0 for invalid input, 1 for an event,
 * and 2 for native P3 Allow (no event). Native P4 Allow returns a separate
 * host_outcome event. No ACK/RELEASE inference. */
int haproxy_modsecurity_transaction_response_event(
    const haproxy_modsecurity_transaction *transaction,
    const msconnector_decision *requested, msconnector_event *event,
    msconnector_error *error);
int haproxy_modsecurity_transaction_process_response_headers(
    haproxy_modsecurity_transaction *transaction,
    const haproxy_modsecurity_response *response,
    haproxy_modsecurity_decision *decision);
int haproxy_modsecurity_transaction_process_response_body(
    haproxy_modsecurity_transaction *transaction,
    const haproxy_modsecurity_response *response,
    haproxy_modsecurity_decision *decision);
/* Borrowed response chunks are never retained by the binding.  Phase 4 is
 * evaluated only by finish_response_body() at the host stream EOS. */
int haproxy_modsecurity_transaction_append_response_body_chunk(
    haproxy_modsecurity_transaction *transaction,
    const unsigned char *body,
    unsigned int body_len,
    haproxy_modsecurity_decision *decision);
int haproxy_modsecurity_transaction_finish_response_body(
    haproxy_modsecurity_transaction *transaction,
    haproxy_modsecurity_decision *decision);
/* Returns zero when the declared scope completed normally: P1--P4 for the
 * full lifecycle, P1/P2 only for explicit finite request authorization.
 * An incomplete, missing, or unclaimed companion phase is a terminal Common failure
 * before deterministic cleanup.  Existing callers may safely ignore the
 * return value, but new bridge code must propagate it as a fail-closed host
 * action. */
int haproxy_modsecurity_transaction_finish(
    haproxy_modsecurity_transaction *transaction);
int haproxy_modsecurity_transaction_finish_with_decision(
    haproxy_modsecurity_transaction *transaction,
    haproxy_modsecurity_decision *decision);
msconnector_transaction_error_class haproxy_modsecurity_transaction_error(
    const haproxy_modsecurity_transaction *transaction);
void haproxy_modsecurity_transaction_abort_with_error(
    haproxy_modsecurity_transaction *transaction,
    msconnector_transaction_error_class error_class);
/* Render metadata only; actual host action is absent until observed. */
int haproxy_modsecurity_error_event_write(
    const haproxy_modsecurity_decision *decision, const char *transaction_id,
    char *line, size_t line_size);
/* Checked serialization returns 1 for rendered output or an omitted duplicate/no-error
 * (empty line), and 0 with INTERNAL or EVENT_TOO_LARGE on failure. No sink I/O. */
int haproxy_modsecurity_error_event_write_checked(
    const haproxy_modsecurity_decision *decision, const char *transaction_id,
    char *line, size_t line_size, msconnector_error *error);
int haproxy_modsecurity_transaction_error_event_write_checked(
    haproxy_modsecurity_transaction *transaction,
    haproxy_modsecurity_decision *decision, char *line, size_t line_size,
    msconnector_error *error);
const char *haproxy_modsecurity_transaction_id(
    const haproxy_modsecurity_transaction *transaction);
int haproxy_modsecurity_transaction_error_event_write(
    haproxy_modsecurity_transaction *transaction,
    haproxy_modsecurity_decision *decision, char *line, size_t line_size);
void haproxy_modsecurity_transaction_abort(
    haproxy_modsecurity_transaction *transaction);
int haproxy_modsecurity_eval_request(
    const haproxy_modsecurity_request *request,
    haproxy_modsecurity_decision *decision);
int haproxy_modsecurity_phase1_header_eval(
    const char *method,
    const char *uri,
    const char *host,
    const char *test_header_value,
    haproxy_modsecurity_decision *decision);
int haproxy_modsecurity_crs_sqli_eval(
    const char *method,
    const char *uri,
    const char *host,
    const char *crs_preamble_file,
    haproxy_modsecurity_decision *decision);

#ifdef __cplusplus
}
#endif

#endif
