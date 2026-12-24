/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_RUNTIME_H
#define MSCONNECTOR_RUNTIME_H

#include <stddef.h>
#include <stdint.h>
#include <stdatomic.h>

#include "msconnector/body_policy.h"
#include "msconnector/decision.h"
#include "msconnector/decision_action.h"
#include "msconnector/error.h"
#include "msconnector/options.h"
#include "msconnector/request.h"
#include "msconnector/request_mapper_contract.h"
#include "msconnector/response.h"
#include "msconnector/response_mapper_contract.h"
#include "msconnector/transaction_contract.h"

#ifdef __cplusplus
extern "C" {
#endif

/*
 * Connector-neutral, libmodsecurity-backed runtime used by external-service
 * and native-module adapters. Host API types deliberately do not cross this
 * boundary. The runtime owns its engine, rules and configuration strings;
 * request/response objects and body chunks are borrowed only for their
 * corresponding call. A transaction retains bounded metadata, never a host
 * request, response, or body pointer.
 *
 * After adapter setup, independent transactions may run concurrently against
 * the same runtime. Loaded engine/rules/configuration remain immutable; only
 * fallback ID allocation and the integrity-chained event sink share mutable
 * runtime state. The adapter must serialize every operation on a particular
 * transaction, including snapshots, finish and destruction, and transfer that
 * ownership explicitly when handing it to a response companion. A registry
 * session has one caller at a time. Concurrent calls on one transaction are
 * unsupported.
 *
 * Setup setters are called before admitting transactions. Runtime destruction
 * requires admission to have stopped, all transaction operations to have
 * returned, and every transaction/companion session to have been destroyed.
 * The runtime does not cancel or drain caller-owned native operations.
 */
typedef struct msconnector_runtime msconnector_runtime;
typedef struct msconnector_runtime_transaction msconnector_runtime_transaction;

/* A request-only adapter reserves space for a live native transaction before
 * issuing a pending capability. CLAIM releases pending capacity and the
 * observer session owns the live transaction until completion or expiry.
 * Pending and active transactions share bounded, stable-address storage.
 *
 * CAPACITY and ACTIVE_CAPACITY are the default pending and total limits of a
 * registry. The runtime keys response_companion_pending_limit and
 * response_companion_total_limit select other limits with
 * 1 <= pending <= total <= MAX_CAPACITY; the storage is sized for the maximum.
 * response_companion_ttl selects the capability lifetime in milliseconds. */
#define MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY \
    MSCONNECTOR_TRANSACTION_CORRELATION_CAPACITY
#define MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY 128U
#define MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY 1024U
#define MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_DEFAULT_TTL_MS 30000U
#define MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MIN_TTL_MS 1000U
#define MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_TTL_MS 600000U
#define MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_BYTES 32U
#define MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE \
    (MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_BYTES * 2U + 1U)
typedef struct msconnector_runtime_response_companion_entry {
    int occupied;
    int in_use;
    int transport_claimed;
    int trusted_preclaim_refreshed;
    uint64_t expires_at_ms;
    uint64_t preclaim_deadline_ms;
    uint64_t ttl_ms;
    msconnector_runtime_transaction *transaction;
    /* Immutable correlation for duplicate checks. The transaction owns the
     * full contract and can update it independently during P3/P4. */
    char canonical_transaction_id[MSCONNECTOR_TRANSACTION_CANONICAL_ID_SIZE];
    /* A server-generated, cryptographically random, single-claim capability.
     * It is never derived from a request ID and is used only by the private
     * response-observer transport; transaction/host IDs remain internal. */
    char response_handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE];
} msconnector_runtime_response_companion_entry;
typedef struct msconnector_runtime_response_companion_registry {
    atomic_flag lock;
    int shutting_down;
    /* Admission limits; set by init() or configure() while no entry is
     * occupied, so every occupied entry lies below total_limit. */
    size_t pending_limit;
    size_t total_limit;
    /* Admission-rejection diagnostics; guarded by `lock`. */
    uint64_t pending_limit_rejections;
    uint64_t total_limit_rejections;
    uint64_t last_exhaustion_log_ms;
    uint64_t suppressed_exhaustion_logs;
    int exhaustion_logged;
    msconnector_runtime_response_companion_entry entries[
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY];
} msconnector_runtime_response_companion_registry;

/* A live claimed observer session owns its entry, which no longer consumes
 * pending capacity. Use only the session operations below. */
typedef struct msconnector_runtime_response_companion_session {
    msconnector_runtime_response_companion_registry *registry;
    msconnector_runtime_response_companion_entry *entry;
    int active;
} msconnector_runtime_response_companion_session;

/*
 * Body chunks are borrowed from the host.  The runtime never retains a chunk
 * pointer after append_*_body_chunk() returns.  Counters describe metadata
 * only and are safe to place in events or result records. For requests,
 * bytes_retained is the SDK-owned prefix and does not prove evaluation.
 * bytes_inspected remains zero (unknown/unproven): the C API cannot establish
 * whether retained bytes were inspected, even after successful P2/EOS.
 * Zero is not proof that inspection was disabled. Request arithmetic remains
 * bounded by SIZE_MAX and the configured request safety controls. Response
 * observations saturate at UINT64_MAX without imposing a delivery limit.
 * For responses,
 * bytes_inspected means bytes offered to the native engine; it does not expose
 * the engine-owned ProcessPartial inspection prefix.
 */
typedef struct msconnector_runtime_body_progress {
    uint64_t bytes_seen;
    uint64_t bytes_inspected;
    int truncated;
    int finished;
    msconnector_body_limit_outcome limit_outcome;
    /* Retained native request prefix; it remains independent of response
     * observation counters and never owns payload storage. */
    uint64_t bytes_retained;
} msconnector_runtime_body_progress;

/* A bounded, payload-free copy of the Common-owned transaction state. */
typedef struct msconnector_runtime_transaction_snapshot {
    msconnector_transaction_contract contract;
    msconnector_runtime_body_progress request_body;
    msconnector_runtime_body_progress response_body;
    int response_original_status;
    int response_headers_processed;
    int response_headers_sent;
    int response_body_started;
    int finished;
} msconnector_runtime_transaction_snapshot;

int msconnector_runtime_config_check(
    const char *connector_name,
    const char *config_path,
    char *error,
    size_t error_len);

/*
 * Verifies a canonical absolute private UDS directory's complete ancestor
 * chain. The supplied path must equal its realpath result. Each ancestor must
 * be owned by the effective UID or trusted UID 0; a group-/other-writable
 * ancestor also needs sticky protection for the child. Non-POSIX platforms
 * fail closed.
 */
int msconnector_runtime_private_directory_ancestors_are_safe(const char *path);

int msconnector_runtime_create(
    const char *connector_name,
    const char *config_path,
    msconnector_runtime **out,
    char *error,
    size_t error_len);

/* A bounded, payload-free copy of actual parsed/defaulted runtime values.
 * It is available only from a successfully created runtime. It contains no
 * borrowed pointers, paths, rule text, request metadata or native-loader
 * claim. It does not attest the engine's internal rules or Include closure. */
typedef struct msconnector_runtime_config_snapshot {
    unsigned int schema_version;
    int enabled;
    int use_error_log;
    msconnector_body_mode request_body_mode;
    msconnector_body_mode response_body_mode;
    enum msconnector_phase4_mode phase4_mode;
    int default_block_status;
    int default_error_status;
    size_t late_intervention_timeout_ms;
    size_t max_header_count;
    size_t max_header_name_size;
    size_t max_header_value_size;
    size_t max_total_header_bytes;
    size_t max_event_json_bytes;
    size_t response_companion_pending_limit;
    size_t response_companion_total_limit;
    uint64_t response_companion_ttl_ms;
} msconnector_runtime_config_snapshot;

/* Returns zero for a missing runtime/output and clears a supplied output on
 * failure. Call after adapter setup; the copy owns all its scalar values. */
int msconnector_runtime_config_snapshot_get(
    const msconnector_runtime *runtime,
    msconnector_runtime_config_snapshot *snapshot);

/*
 * Sets the bounded, connector-specific integration mode copied into every
 * Common decision event produced by this runtime. Call this during adapter
 * setup, before beginning transactions; the runtime copies the value and
 * never derives it from request metadata.
 */
int msconnector_runtime_set_event_integration_mode(
    msconnector_runtime *runtime,
    const char *integration_mode);

/* Inject the immutable adapter-selected profile before the first
 * transaction. The runtime never resolves a profile from connector or mode
 * strings. NULL is rejected so an unset profile remains fail-closed. A
 * phase4_mode=strict runtime also rejects a profile without a source-proven
 * strict_post_commit_action; it must not start and later downgrade a late
 * disruptive decision to log_only. */
int msconnector_runtime_set_transaction_profile(
    msconnector_runtime *runtime,
    const msconnector_transaction_profile *profile);

void msconnector_runtime_destroy(msconnector_runtime **runtime);

void msconnector_runtime_request_contract(
    const msconnector_runtime *runtime,
    msconnector_request_mapper_contract *contract);

void msconnector_runtime_response_contract(
    const msconnector_runtime *runtime,
    msconnector_response_mapper_contract *contract);

msconnector_body_mode msconnector_runtime_request_body_mode(
    const msconnector_runtime *runtime);
msconnector_body_mode msconnector_runtime_response_body_mode(
    const msconnector_runtime *runtime);
/* Returns the parsed common policy mode so a connector does not need a
 * connector-local copy of Phase-4 configuration. */
enum msconnector_phase4_mode msconnector_runtime_phase4_mode(
    const msconnector_runtime *runtime);
size_t msconnector_runtime_total_header_limit(const msconnector_runtime *runtime);
size_t msconnector_runtime_header_count_limit(const msconnector_runtime *runtime);
/* A request-only service may write a sanitized Common error classification to
 * its host error log when this configured diagnostic is enabled.  It must
 * never log the request, response, or a body payload here. */
int msconnector_runtime_error_log_enabled(const msconnector_runtime *runtime);

/* The parsed budget is in milliseconds. A zero value disables it. Common
 * stores this adapter-facing value but does not own a host timer or a
 * cancellation primitive, so callers must not treat the getter as proof that
 * their transport enforces a deadline. */
size_t msconnector_runtime_late_intervention_timeout_ms(
    const msconnector_runtime *runtime);

/* Response companion limits and capability lifetime from the runtime keys
 * response_companion_pending_limit, response_companion_total_limit and
 * response_companion_ttl; the defaults when the keys are absent. A NULL
 * runtime yields the defaults. */
size_t msconnector_runtime_response_companion_pending_limit(
    const msconnector_runtime *runtime);
size_t msconnector_runtime_response_companion_total_limit(
    const msconnector_runtime *runtime);
uint64_t msconnector_runtime_response_companion_ttl_ms(
    const msconnector_runtime *runtime);

/*
 * Maps a concrete runtime error to the configured HTTP error policy while
 * preserving protocol-specific statuses such as body-limit and timeout
 * failures.
 */
int msconnector_runtime_error_http_status(
    const msconnector_runtime *runtime,
    msconnector_error_code code);

#define MSCONNECTOR_RUNTIME_PROVENANCE_TEXT_SIZE 129U

/* Trusted adapter metadata only: never map HTTP headers into this structure.
 * All three identifiers are nonempty ASCII tokens of at most 128 bytes.
 * The runtime deep-copies them before any native P1 callback. Reuse is true
 * only when the host independently knows this is the same live connection;
 * a tuple-derived correlation token alone cannot establish reuse. */
typedef struct msconnector_runtime_trusted_provenance {
    const char *run_id;
    const char *transport_case_id;
    const char *connection_id;
    int connection_reused;
} msconnector_runtime_trusted_provenance;

int msconnector_runtime_transaction_begin_with_trusted_provenance(
    msconnector_runtime *runtime, const msconnector_request *request,
    const char *host_request_id,
    const msconnector_runtime_trusted_provenance *provenance,
    msconnector_runtime_transaction **out, msconnector_decision *decision,
    msconnector_error *error);
int msconnector_runtime_transaction_begin_request_stream_with_trusted_provenance(
    msconnector_runtime *runtime, const msconnector_request *request,
    const char *host_request_id,
    const msconnector_runtime_trusted_provenance *provenance,
    msconnector_runtime_transaction **out, msconnector_decision *decision,
    msconnector_error *error);

/* Trusted operator run identity only, never HTTP headers. The nonempty ASCII
 * token is at most 128 bytes and is deep-copied before native P1. This API
 * supplies no transport-case or connection identity; those event fields remain
 * absent. Use the full provenance API when the adapter owns those facts. */
int msconnector_runtime_transaction_begin_request_stream_with_trusted_run_id(
    msconnector_runtime *runtime, const msconnector_request *request,
    const char *host_request_id, const char *run_id,
    msconnector_runtime_transaction **out, msconnector_decision *decision,
    msconnector_error *error);

int msconnector_runtime_transaction_begin(
    msconnector_runtime *runtime,
    const msconnector_request *request,
    const char *host_request_id,
    msconnector_runtime_transaction **out,
    msconnector_decision *decision,
    msconnector_error *error);

/* Begin P1 and defer P2 EOS for this transaction, including buffered mode.
 * No body pointer is retained; none mode keeps its existing disabled semantics. */
int msconnector_runtime_transaction_begin_request_stream(
    msconnector_runtime *runtime,
    const msconnector_request *request,
    const char *host_request_id,
    msconnector_runtime_transaction **out,
    msconnector_decision *decision,
    msconnector_error *error);

/*
 * Explicit low-latency lifecycle operations.  Request/response headers are
 * processed once.  Body chunks are ingested incrementally and phase 2/4 is
 * finalized exactly once at end of stream.  libmodsecurity may evaluate body
 * rules during the finish call rather than on an individual chunk.
 */
int msconnector_runtime_transaction_append_request_body_chunk(
    msconnector_runtime_transaction *transaction,
    const unsigned char *data,
    size_t size,
    msconnector_error *error);

int msconnector_runtime_transaction_finish_request_body(
    msconnector_runtime_transaction *transaction,
    msconnector_decision *decision,
    msconnector_error *error);

int msconnector_runtime_transaction_process_response_headers(
    msconnector_runtime_transaction *transaction,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error);

int msconnector_runtime_transaction_append_response_body_chunk(
    msconnector_runtime_transaction *transaction,
    const unsigned char *data,
    size_t size,
    msconnector_error *error);

/* Nonzero once the engine rejected the response at an append, which happens
 * when SecResponseBodyLimit is reached with SecResponseBodyLimitAction Reject.
 * The rest of the body cannot change that result, so a host finishes the body
 * phase at once and does not deliver the remaining bytes. */
int msconnector_runtime_transaction_response_body_rejected(
    const msconnector_runtime_transaction *transaction);

int msconnector_runtime_transaction_finish_response_body(
    msconnector_runtime_transaction *transaction,
    msconnector_decision *decision,
    msconnector_error *error);

/*
 * Close a response lifecycle that deliberately has no decoded entity-body
 * input.  This is only valid with response_body_mode=none and never invokes
 * libmodsecurity's response-body processing or produces Phase-4 evidence.
 * A host must call it only after its real response stream has ended or has
 * been abandoned.
 */
int msconnector_runtime_transaction_finish_unobserved_response_body(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error);

/*
 * Close a native streaming or deferred-EOS transaction after the host has rejected its
 * incomplete request body before EOS. This records the logging phase exactly
 * once, but never processes or finalizes the request body, marks request-body
 * EOS, or produces a Phase-2 decision. It is only for a terminal host-side
 * rejection, not an alternative to the normal EOS-enforcing finish path.
 */
int msconnector_runtime_transaction_finish_host_rejected_request_body(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error);

/*
 * Hosts call this immediately before or after handing bytes to their next
 * filter.  It records only commit metadata; it cannot retroactively change a
 * response and does not retain any host buffer.
 */
/* Checked form used by all new adapters. It rejects a response commit before
 * P3 completed and a commit after the transaction reached a terminal state. */
int msconnector_runtime_transaction_set_response_commit_state_checked(
    msconnector_runtime_transaction *transaction,
    int headers_sent,
    int body_started,
    msconnector_error *error);

/* Compatibility wrapper. On an invalid transition it terminally marks the
 * canonical contract; new adapters must use the checked form above. */
void msconnector_runtime_transaction_set_response_commit_state(
    msconnector_runtime_transaction *transaction,
    int headers_sent,
    int body_started);

/*
 * Records a second, host-confirmed outcome for a disruptive engine decision.
 * The normal decision event is deliberately retained: it records what the
 * rule engine requested, while this call records what the host actually did
 * after applying (or intentionally downgrading) that request.  Call it only
 * after the host action has succeeded or the host has deliberately selected a
 * late log-only outcome.  `visible_http_status` is the status observable by
 * the client; it may be zero only for a transport-only connection abort or a
 * stream-local reset.  A stream reset must use actual action
 * `MSCONNECTOR_DECISION_ACTION_STREAM_RESET`, `transport_result="stream_reset"`,
 * and `connection_aborted=0`; it is not a substitute for a connection abort.
 * The runtime never retains `transport_result`.
 */
int msconnector_runtime_transaction_record_host_action(
    msconnector_runtime_transaction *transaction,
    const msconnector_decision *decision,
    msconnector_decision_action actual_action,
    int visible_http_status,
    const char *transport_result,
    int connection_aborted,
    msconnector_error *error);

/* Records a host-observed cancellation or an engine deadline expiry in the
 * same canonical state machine. The caller translates the resulting policy
 * into its protocol-specific action. */
int msconnector_runtime_transaction_cancel(
    msconnector_runtime_transaction *transaction,
    int upstream_disconnect,
    msconnector_error *error);
int msconnector_runtime_transaction_timeout(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error);

/* Records a typed non-engine terminal outcome without collapsing protocol,
 * connector, body-limit, client-cancel, and upstream-disconnect failures into
 * one host-specific cancellation path.  Adapters use this when they observe
 * a failure at their protocol boundary after a Common transaction exists. */
int msconnector_runtime_transaction_fail(
    msconnector_runtime_transaction *transaction,
    msconnector_transaction_error_class error_class,
    msconnector_error *error);

/* Records the action that actually reached the host boundary after a typed
 * terminal failure.  Unlike record_host_action(), this has no rule-engine
 * decision or rule correlation: it represents a bounded protocol/connector
 * failure, a body-limit rejection, or an observed connection abort. */
int msconnector_runtime_transaction_record_failure_host_action(
    msconnector_runtime_transaction *transaction,
    int visible_http_status,
    int connection_aborted,
    msconnector_error *error);

/*
 * Live response companion registry. `handoff()` transfers transaction
 * ownership on success, so the request service must not finish or destroy it.
 * The response observer invokes P3/P4 through this registry; no raw native
 * pointer is exposed and each lookup verifies transaction, connector, host,
 * TTL, and the companion-only profile route.
 */
void msconnector_runtime_response_companion_registry_init(
    msconnector_runtime_response_companion_registry *registry);
/* Selects the pending and total limits of an empty registry; init() selects
 * the defaults. Fails without a change unless
 * 1 <= pending_limit <= total_limit <= MAX_CAPACITY and no entry is occupied. */
int msconnector_runtime_response_companion_registry_configure(
    msconnector_runtime_response_companion_registry *registry,
    size_t pending_limit,
    size_t total_limit,
    msconnector_error *error);
/* Secure transport handoff. On success `handle` receives a 64-character
 * lower-case hexadecimal opaque capability plus NUL. The caller may pass the
 * handle only to its trusted local observer; it must never substitute a
 * client-supplied transaction or host identifier for this value. */
int msconnector_runtime_response_companion_handoff_with_handle(
    msconnector_runtime_response_companion_registry *registry,
    msconnector_runtime_transaction *transaction,
    uint64_t ttl_ms,
    char handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE],
    msconnector_error *error);
/* Revokes an unclaimed opaque capability after authorization delivery fails.
 * Claimed sessions are never detached through this path. */
int msconnector_runtime_response_companion_revoke_handle(
    msconnector_runtime_response_companion_registry *registry,
    const char *handle,
    msconnector_error *error);
/* Trusted in-process confirmation only: once, before initial preclaim expiry,
 * extend an unused capability to its original configured handoff deadline.
 * Does not claim/lease it or change ordinary transport preclaim limits. */
int msconnector_runtime_response_companion_confirm_preclaim(
    msconnector_runtime_response_companion_registry *registry,
    const char *handle, msconnector_error *error);
/* Claims an opaque transport capability exactly once and releases its pending
 * reservation. The session owns the live entry until release/cancel/expiry.
 * No transaction or host ID crosses this boundary. */
int msconnector_runtime_response_companion_claim_handle(
    msconnector_runtime_response_companion_registry *registry,
    const char *handle,
    msconnector_runtime_response_companion_session *session,
    msconnector_error *error);
int msconnector_runtime_response_companion_session_process_response_headers(
    msconnector_runtime_response_companion_session *session,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error);
int msconnector_runtime_response_companion_session_append_response_body_chunk(
    msconnector_runtime_response_companion_session *session,
    const unsigned char *data,
    size_t size,
    msconnector_error *error);
int msconnector_runtime_response_companion_session_finish_response_body(
    msconnector_runtime_response_companion_session *session,
    msconnector_decision *decision,
    msconnector_error *error);
int msconnector_runtime_response_companion_session_set_response_commit_state(
    msconnector_runtime_response_companion_session *session,
    int headers_sent,
    int body_started,
    msconnector_error *error);
int msconnector_runtime_response_companion_session_record_host_action(
    msconnector_runtime_response_companion_session *session,
    const msconnector_decision *decision,
    msconnector_decision_action actual_action,
    int visible_http_status,
    const char *transport_result,
    int connection_aborted,
    msconnector_error *error);
/* Fails the claimed transaction with a precise canonical error class and
 * releases its lease. This is used for malformed/invalid observer protocol
 * input; a peer disconnect instead uses session_cancel(). */
int msconnector_runtime_response_companion_session_fail(
    msconnector_runtime_response_companion_session *session,
    msconnector_transaction_error_class error_class,
    msconnector_error *error);
int msconnector_runtime_response_companion_session_cancel(
    msconnector_runtime_response_companion_session *session,
    int upstream_disconnect,
    msconnector_error *error);
int msconnector_runtime_response_companion_session_release(
    msconnector_runtime_response_companion_session *session,
    msconnector_error *error);
size_t msconnector_runtime_response_companion_expire(
    msconnector_runtime_response_companion_registry *registry,
    uint64_t now_ms);
/* Stop accepting new companion operations and deterministically release all
 * entries after the response observer has quiesced. A nonzero in-use entry is
 * reported as an error rather than being freed while a native call may still
 * access it. */
int msconnector_runtime_response_companion_registry_shutdown(
    msconnector_runtime_response_companion_registry *registry,
    msconnector_error *error);

/* Point-in-time occupancy and cumulative admission rejections of one
 * registry. `occupied` counts pending and claimed entries against
 * `total_capacity`; `pending` counts unclaimed handoffs against
 * `pending_capacity`. Each rejected handoff increments exactly one counter.
 * When a handoff is rejected, the runtime also writes at most one
 * `msconnector warning: response companion capacity exhausted` line per
 * second to stderr and reports the suppressed count in the next line. */
typedef struct msconnector_runtime_response_companion_stats {
    size_t pending;
    size_t occupied;
    size_t pending_capacity;
    size_t total_capacity;
    uint64_t pending_limit_rejections;
    uint64_t total_limit_rejections;
} msconnector_runtime_response_companion_stats;
int msconnector_runtime_response_companion_registry_stats(
    msconnector_runtime_response_companion_registry *registry,
    msconnector_runtime_response_companion_stats *stats);

void msconnector_runtime_transaction_request_body_progress(
    const msconnector_runtime_transaction *transaction,
    msconnector_runtime_body_progress *progress);

void msconnector_runtime_transaction_response_body_progress(
    const msconnector_runtime_transaction *transaction,
    msconnector_runtime_body_progress *progress);

int msconnector_runtime_transaction_snapshot_get(
    const msconnector_runtime_transaction *transaction,
    msconnector_runtime_transaction_snapshot *snapshot);

/* Finish and clean up a transaction, then return a bounded, payload-free
 * snapshot of the final cleaned state.  The transaction pointer is consumed
 * only on success.  On failure the caller retains ownership and must use the
 * normal destroy path; this prevents evidence publication from claiming a
 * cleanup that did not complete. */
int msconnector_runtime_transaction_finalize_and_snapshot(
    msconnector_runtime_transaction **transaction,
    msconnector_runtime_transaction_snapshot *snapshot,
    msconnector_error *error);

/* Buffered compatibility helper. Prefer the explicit header/chunk/finish API
 * for full-lifecycle paths. */
int msconnector_runtime_transaction_process_response(
    msconnector_runtime_transaction *transaction,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error);

int msconnector_runtime_transaction_finish(
    msconnector_runtime_transaction *transaction,
    msconnector_error *error);

const char *msconnector_runtime_transaction_id(
    const msconnector_runtime_transaction *transaction);

void msconnector_runtime_transaction_destroy(
    msconnector_runtime_transaction **transaction);

#ifdef __cplusplus
}
#endif

#endif
