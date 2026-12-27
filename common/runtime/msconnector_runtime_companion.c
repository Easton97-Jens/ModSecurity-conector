/* SPDX-License-Identifier: Apache-2.0 */
/* Common runtime module: response companion registry and opaque-handle sessions. */
#include "msconnector_runtime_internal.h"

static void response_companion_registry_lock(
    msconnector_runtime_response_companion_registry *registry) {
    while (atomic_flag_test_and_set_explicit(&registry->lock,
            memory_order_acquire)) {
        /* The registry has a fixed upper bound and never invokes a host
         * callback while waiting for this ownership lock. */
        (void)sched_yield();
    }
}
static void response_companion_registry_unlock(
    msconnector_runtime_response_companion_registry *registry) {
    atomic_flag_clear_explicit(&registry->lock, memory_order_release);
}
static void response_companion_clear_entry(
    msconnector_runtime_response_companion_entry *entry) {
    if (entry != NULL) {
        msconnector_secure_zero(entry, sizeof(*entry));
    }
}
static int response_companion_handle_is_valid(const char *handle) {
    if (handle == NULL) {
        return 0;
    }
    for (size_t index = 0U;
         index < MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE - 1U;
         ++index) {
        const unsigned char character = (unsigned char)handle[index];
        if (!((character >= (unsigned char)'0' && character <= (unsigned char)'9') ||
              (character >= (unsigned char)'a' && character <= (unsigned char)'f'))) {
            return 0;
        }
    }
    return handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE - 1U] == '\0';
}
static int response_companion_handle_matches(
    const char expected[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE],
    const char *actual) {
    unsigned char difference = 0U;

    if (expected == NULL || !response_companion_handle_is_valid(actual)) {
        return 0;
    }
    for (size_t index = 0U;
         index < MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE - 1U;
         ++index) {
        difference |= (unsigned char)expected[index] ^ (unsigned char)actual[index];
    }
    return difference == 0U;
}
static int response_companion_generate_handle(
    char handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE],
    msconnector_error *error) {
    static const char hexadecimal[] = "0123456789abcdef";
    unsigned char random_bytes[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_BYTES];
    size_t offset = 0U;

    if (handle == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response companion handle output is required", "runtime");
    }
    msconnector_secure_zero(handle,
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE);
#if defined(__linux__)
    while (offset < sizeof(random_bytes)) {
        const ssize_t read_count = getrandom(random_bytes + offset,
            sizeof(random_bytes) - offset, 0);
        if (read_count > 0) {
            offset += (size_t)read_count;
            continue;
        }
        if (read_count < 0 && errno == EINTR) {
            continue;
        }
        msconnector_secure_zero(random_bytes, sizeof(random_bytes));
        return runtime_error(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
            "secure opaque response handles require Linux getrandom", "runtime");
    }
#else
    (void)offset;
    return runtime_error(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
        "secure opaque response handles require an explicitly supported random source",
        "runtime");
#endif
    for (size_t index = 0U; index < sizeof(random_bytes); ++index) {
        handle[index * 2U] = hexadecimal[random_bytes[index] >> 4U];
        handle[index * 2U + 1U] = hexadecimal[random_bytes[index] & 0x0fU];
    }
    handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE - 1U] = '\0';
    msconnector_secure_zero(random_bytes, sizeof(random_bytes));
    return 1;
}
static void response_companion_destroy_detached_entry(
    msconnector_runtime_response_companion_entry *entry,
    int timeout) {
    msconnector_error ignored;

    if (entry == NULL || !entry->occupied) {
        return;
    }
    msconnector_error_init(&ignored);
    if (entry->transaction != NULL) {
        if (timeout) {
            (void)msconnector_runtime_transaction_timeout(entry->transaction, &ignored);
        }
        (void)msconnector_runtime_transaction_finish(entry->transaction, &ignored);
        entry->transaction->completion.response_companion_handed_off = 0;
        msconnector_runtime_transaction_destroy(&entry->transaction);
    }
    response_companion_clear_entry(entry);
}
/* Number of entries that can be occupied. configure() changes total_limit
 * only while the registry is empty and handoff() takes the first free entry
 * below it, so no entry at or above total_limit is ever occupied. An
 * uninitialized (zeroed) registry has no slots and rejects every handoff. */
static size_t response_companion_slots(
    const msconnector_runtime_response_companion_registry *registry) {
    return registry->total_limit < MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY ?
        registry->total_limit : MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY;
}
/* A registry lock protects only ownership metadata. Native engine processing
 * runs while the entry is leased (in_use), never while the bounded
 * registry lock is held. */
static int response_companion_registry_take_expired_locked(
    msconnector_runtime_response_companion_registry *registry,
    uint64_t now_ms,
    msconnector_runtime_response_companion_entry *out) {

    for (size_t index = 0U;
         index < response_companion_slots(registry); ++index) {
        msconnector_runtime_response_companion_entry *entry =
            &registry->entries[index];
        if (entry->occupied && !entry->in_use && entry->expires_at_ms <= now_ms) {
            *out = *entry;
            response_companion_clear_entry(entry);
            return 1;
        }
    }
    return 0;
}
static int response_companion_registry_detach_in_use(
    msconnector_runtime_response_companion_registry *registry,
    msconnector_runtime_response_companion_entry *entry,
    msconnector_runtime_response_companion_entry *detached) {
    int result = 0;

    if (registry == NULL || entry == NULL || detached == NULL) {
        return 0;
    }
    response_companion_registry_lock(registry);
    if (entry->occupied && entry->in_use) {
        *detached = *entry;
        response_companion_clear_entry(entry);
        result = 1;
    }
    response_companion_registry_unlock(registry);
    return result;
}
void msconnector_runtime_response_companion_registry_init(
    msconnector_runtime_response_companion_registry *registry) {
    if (registry != NULL) {
        memset(registry, 0, sizeof(*registry));
        registry->pending_limit = MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY;
        registry->total_limit = MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY;
        atomic_flag_clear_explicit(&registry->lock, memory_order_release);
    }
}
int msconnector_runtime_response_companion_registry_configure(
    msconnector_runtime_response_companion_registry *registry,
    size_t pending_limit,
    size_t total_limit,
    msconnector_error *error) {
    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (registry == NULL || pending_limit == 0U || pending_limit > total_limit ||
        total_limit > MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY) {
        return runtime_error(error, MSCONNECTOR_ERROR_INVALID_CONFIG,
            "response companion limits require 1 <= pending <= total <= 1024",
            "runtime");
    }
    response_companion_registry_lock(registry);
    if (registry->shutting_down) {
        response_companion_registry_unlock(registry);
        return runtime_error(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
            "response companion registry is shutting down", "runtime");
    }
    for (size_t index = 0U; index < response_companion_slots(registry); ++index) {
        if (registry->entries[index].occupied) {
            response_companion_registry_unlock(registry);
            return runtime_error(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
                "response companion limits may change only while the registry is empty",
                "runtime");
        }
    }
    registry->pending_limit = pending_limit;
    registry->total_limit = total_limit;
    response_companion_registry_unlock(registry);
    return 1;
}
#define RESPONSE_COMPANION_EXHAUSTION_LOG_INTERVAL_MS 1000U
typedef struct response_companion_exhaustion_report {
    int emit;
    int pending_limit;
    size_t pending;
    size_t occupied;
    size_t pending_capacity;
    size_t total_capacity;
    uint64_t pending_limit_rejections;
    uint64_t total_limit_rejections;
    uint64_t suppressed;
} response_companion_exhaustion_report;

/* Count one rejected handoff and decide, under the registry lock, whether
 * this rejection may write the rate-limited diagnostic line. */
static void response_companion_record_exhaustion_locked(
    msconnector_runtime_response_companion_registry *registry,
    uint64_t now_ms,
    size_t pending,
    size_t occupied,
    response_companion_exhaustion_report *report) {
    memset(report, 0, sizeof(*report));
    report->pending_limit = pending >= registry->pending_limit;
    report->pending_capacity = registry->pending_limit;
    report->total_capacity = registry->total_limit;
    if (report->pending_limit) {
        ++registry->pending_limit_rejections;
    } else {
        ++registry->total_limit_rejections;
    }
    report->pending = pending;
    report->occupied = occupied;
    report->pending_limit_rejections = registry->pending_limit_rejections;
    report->total_limit_rejections = registry->total_limit_rejections;
    if (registry->exhaustion_logged &&
        now_ms - registry->last_exhaustion_log_ms <
            RESPONSE_COMPANION_EXHAUSTION_LOG_INTERVAL_MS) {
        ++registry->suppressed_exhaustion_logs;
        return;
    }
    report->emit = 1;
    report->suppressed = registry->suppressed_exhaustion_logs;
    registry->suppressed_exhaustion_logs = 0U;
    registry->last_exhaustion_log_ms = now_ms;
    registry->exhaustion_logged = 1;
}
/* Written after the registry lock is released; it carries counts only. */
static void response_companion_log_exhaustion(
    const response_companion_exhaustion_report *report) {
    if (!report->emit) {
        return;
    }
    (void)fprintf(stderr,
        "msconnector warning: response companion capacity exhausted: "
        "limit=%s pending=%zu/%zu occupied=%zu/%zu "
        "pending_limit_rejections=%" PRIu64 " total_limit_rejections=%" PRIu64
        " suppressed=%" PRIu64 "\n",
        report->pending_limit ? "pending" : "total",
        report->pending, report->pending_capacity,
        report->occupied, report->total_capacity,
        report->pending_limit_rejections, report->total_limit_rejections,
        report->suppressed);
}
int msconnector_runtime_response_companion_registry_stats(
    msconnector_runtime_response_companion_registry *registry,
    msconnector_runtime_response_companion_stats *stats) {
    if (registry == NULL || stats == NULL) {
        return 0;
    }
    memset(stats, 0, sizeof(*stats));
    response_companion_registry_lock(registry);
    stats->pending_capacity = registry->pending_limit;
    stats->total_capacity = registry->total_limit;
    for (size_t index = 0U;
         index < response_companion_slots(registry); ++index) {
        const msconnector_runtime_response_companion_entry *entry =
            &registry->entries[index];
        if (entry->occupied) {
            ++stats->occupied;
            if (!entry->transport_claimed) {
                ++stats->pending;
            }
        }
    }
    stats->pending_limit_rejections = registry->pending_limit_rejections;
    stats->total_limit_rejections = registry->total_limit_rejections;
    response_companion_registry_unlock(registry);
    return 1;
}
int msconnector_runtime_response_companion_handoff_with_handle(
    msconnector_runtime_response_companion_registry *registry,
    msconnector_runtime_transaction *transaction,
    uint64_t ttl_ms,
    char handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE],
    msconnector_error *error) {
    const msconnector_transaction_profile *profile;
    size_t free_index = MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY;
    size_t pending_count = 0U;
    size_t occupied_count = 0U;
    uint64_t now_ms;
    char generated_handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE];

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (handle != NULL) {
        msconnector_secure_zero(handle,
            MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE);
    }
    if (registry == NULL || transaction == NULL || transaction->runtime == NULL ||
        ttl_ms == 0U || transaction->completion.finish_attempted || transaction->completion.finished ||
        transaction->completion.response_companion_handed_off || handle == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response companion handoff requires a live transaction and handle output",
            "runtime");
    }
    profile = transaction->runtime->profile;
    if (profile == NULL ||
        msconnector_transaction_profile_phase_route(profile,
            MSCONNECTOR_PHASE_RESPONSE_HEADERS) !=
            MSCONNECTOR_TRANSACTION_PHASE_ROUTE_COMPANION_REQUIRED ||
        msconnector_transaction_profile_phase_route(profile,
            MSCONNECTOR_PHASE_RESPONSE_BODY) !=
            MSCONNECTOR_TRANSACTION_PHASE_ROUTE_COMPANION_REQUIRED ||
        transaction->contract.active_phase >= 0 ||
        transaction->contract.completed_phase_mask !=
            (MSCONNECTOR_TRANSACTION_PHASE_MASK_P1 |
             MSCONNECTOR_TRANSACTION_PHASE_MASK_P2) ||
        transaction->contract.status !=
            MSCONNECTOR_TRANSACTION_STATUS_WAITING_FOR_NEXT_PHASE) {
        return runtime_error(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
            "response companion handoff requires completed P1 and P2", "runtime");
    }
    now_ms = transaction_now_ms();
    if (UINT64_MAX - now_ms < ttl_ms) {
        return runtime_error(error, MSCONNECTOR_ERROR_INVALID_CONFIG,
            "response companion TTL overflows the monotonic clock", "runtime");
    }
    if (!response_companion_generate_handle(generated_handle, error)) {
        return 0;
    }
    (void)msconnector_runtime_response_companion_expire(registry, now_ms);
    response_companion_registry_lock(registry);
    if (registry->shutting_down) {
        response_companion_registry_unlock(registry);
        msconnector_secure_zero(generated_handle, sizeof(generated_handle));
        return runtime_error(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
            "response companion registry is shutting down", "runtime");
    }
    for (size_t index = 0U;
         index < response_companion_slots(registry); ++index) {
        const msconnector_runtime_response_companion_entry *entry =
            &registry->entries[index];
        if (!entry->occupied) {
            if (free_index == MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY) {
                free_index = index;
            }
            continue;
        }
        ++occupied_count;
        if (!entry->transport_claimed) {
            ++pending_count;
        }
        if (strcmp(entry->canonical_transaction_id,
                transaction->contract.canonical_transaction_id) == 0) {
            response_companion_registry_unlock(registry);
            msconnector_secure_zero(generated_handle, sizeof(generated_handle));
            return runtime_error(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
                "response companion canonical transaction ID is already registered",
                "runtime");
        }
        if (response_companion_handle_matches(entry->response_handle, generated_handle)) {
            response_companion_registry_unlock(registry);
            msconnector_secure_zero(generated_handle, sizeof(generated_handle));
            return runtime_error(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
                "secure response companion handle collision", "runtime");
        }
    }
    /* Reserve a live entry before emitting Allow, so a valid pending
     * capability has space to become an active session. */
    if (pending_count >= registry->pending_limit ||
        free_index == MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY) {
        response_companion_exhaustion_report report;
        response_companion_record_exhaustion_locked(registry, now_ms,
            pending_count, occupied_count, &report);
        response_companion_registry_unlock(registry);
        msconnector_secure_zero(generated_handle, sizeof(generated_handle));
        response_companion_log_exhaustion(&report);
        return runtime_error(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
            "response companion registry capacity is exhausted", "runtime");
    }
    registry->entries[free_index].occupied = 1;
    registry->entries[free_index].ttl_ms = ttl_ms;
    registry->entries[free_index].preclaim_deadline_ms = now_ms + ttl_ms;
    registry->entries[free_index].expires_at_ms = now_ms +
        (ttl_ms < RESPONSE_COMPANION_PRECLAIM_TTL_MS ?
            ttl_ms : RESPONSE_COMPANION_PRECLAIM_TTL_MS);
    registry->entries[free_index].transaction = transaction;
    if (msconnector_transaction_contract_handoff_response_companion(
            &transaction->contract, now_ms) != MSCONNECTOR_TRANSACTION_TRANSITION_OK) {
        response_companion_clear_entry(&registry->entries[free_index]);
        response_companion_registry_unlock(registry);
        msconnector_secure_zero(generated_handle, sizeof(generated_handle));
        return runtime_error(error, MSCONNECTOR_ERROR_PHASE_SEQUENCE,
            "response companion handoff violates the shared contract", "runtime");
    }
    memcpy(registry->entries[free_index].canonical_transaction_id,
        transaction->contract.canonical_transaction_id,
        sizeof(registry->entries[free_index].canonical_transaction_id));
    memcpy(registry->entries[free_index].response_handle, generated_handle,
        sizeof(generated_handle));
    transaction->completion.response_companion_handed_off = 1;
    memcpy(handle, generated_handle, sizeof(generated_handle));
    response_companion_registry_unlock(registry);
    msconnector_secure_zero(generated_handle, sizeof(generated_handle));
    return 1;
}
int msconnector_runtime_response_companion_confirm_preclaim(
    msconnector_runtime_response_companion_registry *registry,
    const char *handle, msconnector_error *error) {
    int confirmed = 0;
    if (error != NULL) msconnector_error_init(error);
    if (registry == NULL || !response_companion_handle_is_valid(handle)) {
        return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_MISSING,
            "response companion capability is missing or invalid", "runtime");
    }
    response_companion_registry_lock(registry);
    const uint64_t now_ms = transaction_now_ms();
    if (!registry->shutting_down && now_ms != 0U) {
        for (size_t index = 0U;
             index < response_companion_slots(registry); ++index) {
            msconnector_runtime_response_companion_entry *entry = &registry->entries[index];
            if (!entry->occupied || !response_companion_handle_matches(
                    entry->response_handle, handle)) continue;
            if (!entry->in_use && !entry->transport_claimed &&
                !entry->trusted_preclaim_refreshed && entry->expires_at_ms > now_ms &&
                entry->preclaim_deadline_ms > now_ms && entry->transaction != NULL &&
                entry->transaction->contract.status ==
                    MSCONNECTOR_TRANSACTION_STATUS_HANDED_OFF) {
                entry->trusted_preclaim_refreshed = 1;
                entry->expires_at_ms = entry->preclaim_deadline_ms;
                confirmed = 1;
            }
            break;
        }
    }
    response_companion_registry_unlock(registry);
    return confirmed ? 1 : runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_MISSING,
        "response companion capability cannot be confirmed", "runtime");
}
int msconnector_runtime_response_companion_revoke_handle(
    msconnector_runtime_response_companion_registry *registry,
    const char *handle,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry detached;
    int revoked = 0;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (registry == NULL || !response_companion_handle_is_valid(handle)) {
        return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_MISSING,
            "response companion capability is missing or invalid", "runtime");
    }
    memset(&detached, 0, sizeof(detached));
    response_companion_registry_lock(registry);
    for (size_t index = 0U;
         index < response_companion_slots(registry); ++index) {
        msconnector_runtime_response_companion_entry *entry = &registry->entries[index];
        if (!entry->occupied || !response_companion_handle_matches(
                entry->response_handle, handle)) {
            continue;
        }
        if (!entry->in_use && !entry->transport_claimed) {
            detached = *entry;
            response_companion_clear_entry(entry);
            revoked = 1;
        }
        break;
    }
    response_companion_registry_unlock(registry);
    if (revoked) {
        response_companion_destroy_detached_entry(&detached, 1);
        return 1;
    }
    return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_MISSING,
        "response companion capability is unavailable", "runtime");
}
static int response_companion_claim_live_transaction(
    msconnector_runtime_response_companion_entry *entry,
    msconnector_error *error) {
    int result;

    if (entry == NULL || entry->transaction == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response companion transaction is unavailable", "runtime");
    }
    if (entry->transaction->contract.status !=
        MSCONNECTOR_TRANSACTION_STATUS_HANDED_OFF) {
        return 1;
    }
    result = msconnector_transaction_contract_claim_response_companion(
        &entry->transaction->contract, transaction_now_ms());
    return result == MSCONNECTOR_TRANSACTION_TRANSITION_OK ? 1 :
        contract_error(error, result,
            "response companion claim violates the shared contract");
}
/* A wire session owns its entry's in-use lease from opaque-handle CLAIM until
 * terminal cleanup. The registry never exposes the legacy transaction/host
 * tuple to a transport caller. */
static msconnector_runtime_response_companion_entry *
response_companion_session_acquire(
    msconnector_runtime_response_companion_session *session,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry detached;
    msconnector_runtime_response_companion_entry *entry;
    uint64_t now_ms;

    if (session == NULL || !session->active || session->registry == NULL ||
        session->entry == NULL) {
        (void)runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_MISSING,
            "response companion session is not active", "runtime");
        return NULL;
    }
    memset(&detached, 0, sizeof(detached));
    now_ms = transaction_now_ms();
    response_companion_registry_lock(session->registry);
    entry = session->entry;
    /* A shutdown request closes admission. The current owner still needs
     * access to release or cancel its lease so shutdown can be retried. */
    if (!entry->occupied || !entry->in_use || !entry->transport_claimed) {
        response_companion_registry_unlock(session->registry);
        session->active = 0;
        session->entry = NULL;
        (void)runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_MISSING,
            "response companion session is no longer available", "runtime");
        return NULL;
    }
    if (entry->expires_at_ms <= now_ms) {
        detached = *entry;
        response_companion_clear_entry(entry);
        session->active = 0;
        session->entry = NULL;
        response_companion_registry_unlock(session->registry);
        response_companion_destroy_detached_entry(&detached, 1);
        (void)runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_EXPIRED,
            "response companion session expired", "runtime");
        return NULL;
    }
    response_companion_registry_unlock(session->registry);
    return entry;
}
static int response_companion_session_expire_after_operation(
    msconnector_runtime_response_companion_session *session) {
    msconnector_runtime_response_companion_entry detached;
    msconnector_runtime_response_companion_entry *entry;
    int expired = 0;

    if (session == NULL || !session->active || session->registry == NULL ||
        session->entry == NULL) {
        return 0;
    }
    memset(&detached, 0, sizeof(detached));
    response_companion_registry_lock(session->registry);
    entry = session->entry;
    if (entry->occupied && entry->in_use && entry->transport_claimed &&
        entry->expires_at_ms <= transaction_now_ms()) {
        detached = *entry;
        response_companion_clear_entry(entry);
        session->active = 0;
        session->entry = NULL;
        expired = 1;
    }
    response_companion_registry_unlock(session->registry);
    if (expired) {
        response_companion_destroy_detached_entry(&detached, 1);
    }
    return expired;
}
int msconnector_runtime_response_companion_claim_handle(
    msconnector_runtime_response_companion_registry *registry,
    const char *handle,
    msconnector_runtime_response_companion_session *session,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry detached;
    uint64_t now_ms;
    int matched = 0;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (session != NULL) {
        memset(session, 0, sizeof(*session));
    }
    if (registry == NULL || session == NULL ||
        !response_companion_handle_is_valid(handle)) {
        return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_MISSING,
            "response companion capability is missing or invalid", "runtime");
    }
    now_ms = transaction_now_ms();
    (void)msconnector_runtime_response_companion_expire(registry, now_ms);
    memset(&detached, 0, sizeof(detached));
    response_companion_registry_lock(registry);
    if (registry->shutting_down) {
        response_companion_registry_unlock(registry);
        return runtime_error(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
            "response companion registry is shutting down", "runtime");
    }
    for (size_t index = 0U;
         index < response_companion_slots(registry);
         ++index) {
        msconnector_runtime_response_companion_entry *entry = &registry->entries[index];

        if (!entry->occupied || entry->in_use || entry->transport_claimed ||
            !response_companion_handle_matches(entry->response_handle, handle)) {
            continue;
        }
        /* A leased entry belongs to its active transport session even if its
         * TTL elapsed inside a native phase. Only that owner may terminate it;
         * another CLAIM must not detach/free a transaction still in use. */
        if (entry->expires_at_ms <= now_ms) {
            detached = *entry;
            response_companion_clear_entry(entry);
        } else {
            entry->in_use = 1;
            /* Transition out of the pending budget while holding the same
             * lock used by handoff. The live reservation stays with the session. */
            entry->transport_claimed = 1;
            entry->expires_at_ms = now_ms + entry->ttl_ms;
            session->registry = registry;
            session->entry = entry;
            session->active = 1;
            matched = 1;
        }
        break;
    }
    response_companion_registry_unlock(registry);
    if (detached.occupied) {
        response_companion_destroy_detached_entry(&detached, 1);
        return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_MISSING,
            "response companion capability is unavailable", "runtime");
    }
    if (!matched) {
        return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_MISSING,
            "response companion capability is unavailable", "runtime");
    }
    if (!response_companion_claim_live_transaction(session->entry, error)) {
        msconnector_secure_zero(&detached, sizeof(detached));
        if (response_companion_registry_detach_in_use(registry, session->entry,
                &detached)) {
            session->active = 0;
            session->entry = NULL;
            response_companion_destroy_detached_entry(&detached, 1);
        }
        return 0;
    }
    return 1;
}
int msconnector_runtime_response_companion_session_process_response_headers(
    msconnector_runtime_response_companion_session *session,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry =
        response_companion_session_acquire(session, error);
    int result = entry != NULL && process_companion_response_headers(
        entry->transaction, response, decision, error);

    if (entry != NULL && response_companion_session_expire_after_operation(session) &&
        result) {
        return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_EXPIRED,
            "response companion TTL expired during response headers", "runtime");
    }
    return result;
}
int msconnector_runtime_response_companion_session_append_response_body_chunk(
    msconnector_runtime_response_companion_session *session,
    const unsigned char *data,
    size_t size,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry =
        response_companion_session_acquire(session, error);
    int result = entry != NULL && append_companion_response_body_chunk(
        entry->transaction, data, size, error);

    if (entry != NULL && response_companion_session_expire_after_operation(session) &&
        result) {
        return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_EXPIRED,
            "response companion TTL expired during response body", "runtime");
    }
    return result;
}
int msconnector_runtime_response_companion_session_finish_response_body(
    msconnector_runtime_response_companion_session *session,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry =
        response_companion_session_acquire(session, error);
    int result = entry != NULL && finish_companion_response_body(
        entry->transaction, decision, error);

    if (entry != NULL && response_companion_session_expire_after_operation(session) &&
        result) {
        return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_EXPIRED,
            "response companion TTL expired at response end-of-stream", "runtime");
    }
    return result;
}
int msconnector_runtime_response_companion_session_set_response_commit_state(
    msconnector_runtime_response_companion_session *session,
    int headers_sent,
    int body_started,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry =
        response_companion_session_acquire(session, error);
    int result = entry != NULL &&
        msconnector_runtime_transaction_set_response_commit_state_checked(
            entry->transaction, headers_sent, body_started, error);

    if (entry != NULL && response_companion_session_expire_after_operation(session) &&
        result) {
        return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_EXPIRED,
            "response companion TTL expired at response commitment", "runtime");
    }
    return result;
}
int msconnector_runtime_response_companion_session_record_host_action(
    msconnector_runtime_response_companion_session *session,
    const msconnector_decision *decision,
    msconnector_decision_action actual_action,
    int visible_http_status,
    const char *transport_result,
    int connection_aborted,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry =
        response_companion_session_acquire(session, error);
    int result = entry != NULL && msconnector_runtime_transaction_record_host_action(
        entry->transaction, decision, actual_action, visible_http_status,
        transport_result, connection_aborted, error);

    if (entry != NULL && response_companion_session_expire_after_operation(session) &&
        result) {
        return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_EXPIRED,
            "response companion TTL expired while recording host action", "runtime");
    }
    return result;
}
int msconnector_runtime_response_companion_session_fail(
    msconnector_runtime_response_companion_session *session,
    msconnector_transaction_error_class error_class,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry =
        response_companion_session_acquire(session, error);
    msconnector_runtime_response_companion_entry detached;
    int result;

    if (entry == NULL || error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        return 0;
    }
    memset(&detached, 0, sizeof(detached));
    result = msconnector_transaction_contract_fail(&entry->transaction->contract,
        error_class, transaction_now_ms()) == MSCONNECTOR_TRANSACTION_TRANSITION_OK;
    if (!result && entry->transaction->contract.error_class !=
            MSCONNECTOR_TRANSACTION_ERROR_NONE) {
        /* A failed native callback already sealed the original cause. */
        result = 1;
    }
    if (result) {
        entry->transaction->request_blocked = 1;
        if (!emit_contract_terminal_event(entry->transaction, error)) {
            result = 0;
        }
    } else {
        (void)contract_error(error, MSCONNECTOR_TRANSACTION_TRANSITION_INVALID,
            "response companion failure violates the shared contract");
    }
    if (response_companion_registry_detach_in_use(session->registry, entry,
            &detached)) {
        session->active = 0;
        session->entry = NULL;
        response_companion_destroy_detached_entry(&detached, 0);
    }
    return result;
}
int msconnector_runtime_response_companion_session_cancel(
    msconnector_runtime_response_companion_session *session,
    int upstream_disconnect,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry =
        response_companion_session_acquire(session, error);
    msconnector_runtime_response_companion_entry detached;
    int result;

    if (entry == NULL) {
        return 0;
    }
    memset(&detached, 0, sizeof(detached));
    /* A disruptive decision is terminal before its host translation is
     * reported.  The observer's subsequent CANCEL is the deterministic
     * ownership-release acknowledgement, not a second business decision.
     * Treat it as successful cleanup so a valid P3 deny cannot be recast as
     * a protocol failure, then detach the exact claimed entry below. */
    if (entry->transaction->contract.status ==
        MSCONNECTOR_TRANSACTION_STATUS_TERMINAL) {
        result = 1;
    } else {
        result = msconnector_runtime_transaction_cancel(entry->transaction,
            upstream_disconnect, error);
    }
    if (response_companion_registry_detach_in_use(session->registry, entry,
            &detached)) {
        session->active = 0;
        session->entry = NULL;
        response_companion_destroy_detached_entry(&detached, 0);
    }
    return result;
}
int msconnector_runtime_response_companion_session_release(
    msconnector_runtime_response_companion_session *session,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry =
        response_companion_session_acquire(session, error);
    msconnector_runtime_response_companion_entry detached;
    int result;

    if (entry == NULL) {
        return 0;
    }
    memset(&detached, 0, sizeof(detached));
    result = msconnector_runtime_transaction_finish(entry->transaction, error);
    if (response_companion_registry_detach_in_use(session->registry, entry,
            &detached)) {
        session->active = 0;
        session->entry = NULL;
        response_companion_destroy_detached_entry(&detached, 0);
    }
    return result;
}
/*
 * The former tuple-keyed response companion entry points are deliberately
 * disabled.  Response observers must use the single-claim opaque-handle
 * session API above; retaining a transaction/connector/host lookup path would
 * allow a client-controlled identity to bypass the MRC1 capability boundary.
 */
#if 0
int msconnector_runtime_response_companion_process_response_headers(
    msconnector_runtime_response_companion_registry *registry,
    const char *transaction_id,
    const char *connector_id,
    const char *host_id,
    const msconnector_response *response,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry;
    msconnector_runtime_response_companion_entry expired;
    int result;

    if (registry == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response companion registry is required", "runtime");
    }
    memset(&expired, 0, sizeof(expired));
    (void)msconnector_runtime_response_companion_expire(registry, transaction_now_ms());
    entry = response_companion_registry_acquire(registry, transaction_id,
        connector_id, host_id, error);
    result = entry != NULL && response_companion_claim_live_transaction(entry, error) &&
        process_companion_response_headers(entry->transaction, response, decision, error);
    if (entry != NULL && response_companion_registry_release_or_expire_use(registry,
            entry, transaction_now_ms(), &expired)) {
        response_companion_destroy_detached_entry(&expired, 1);
        if (result) {
            return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_EXPIRED,
                "response companion TTL expired during response headers", "runtime");
        }
    }
    return result;
}
int msconnector_runtime_response_companion_append_response_body_chunk(
    msconnector_runtime_response_companion_registry *registry,
    const char *transaction_id,
    const char *connector_id,
    const char *host_id,
    const unsigned char *data,
    size_t size,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry;
    msconnector_runtime_response_companion_entry expired;
    int result;

    if (registry == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response companion registry is required", "runtime");
    }
    memset(&expired, 0, sizeof(expired));
    (void)msconnector_runtime_response_companion_expire(registry, transaction_now_ms());
    entry = response_companion_registry_acquire(registry, transaction_id,
        connector_id, host_id, error);
    result = entry != NULL && append_companion_response_body_chunk(entry->transaction,
        data, size, error);
    if (entry != NULL && response_companion_registry_release_or_expire_use(registry,
            entry, transaction_now_ms(), &expired)) {
        response_companion_destroy_detached_entry(&expired, 1);
        if (result) {
            return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_EXPIRED,
                "response companion TTL expired during response body", "runtime");
        }
    }
    return result;
}
int msconnector_runtime_response_companion_finish_response_body(
    msconnector_runtime_response_companion_registry *registry,
    const char *transaction_id,
    const char *connector_id,
    const char *host_id,
    msconnector_decision *decision,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry;
    msconnector_runtime_response_companion_entry expired;
    int result;

    if (registry == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response companion registry is required", "runtime");
    }
    memset(&expired, 0, sizeof(expired));
    (void)msconnector_runtime_response_companion_expire(registry, transaction_now_ms());
    entry = response_companion_registry_acquire(registry, transaction_id,
        connector_id, host_id, error);
    result = entry != NULL && finish_companion_response_body(entry->transaction,
        decision, error);
    if (entry != NULL && response_companion_registry_release_or_expire_use(registry,
            entry, transaction_now_ms(), &expired)) {
        response_companion_destroy_detached_entry(&expired, 1);
        if (result) {
            return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_EXPIRED,
                "response companion TTL expired at response end-of-stream", "runtime");
        }
    }
    return result;
}
int msconnector_runtime_response_companion_set_response_commit_state(
    msconnector_runtime_response_companion_registry *registry,
    const char *transaction_id,
    const char *connector_id,
    const char *host_id,
    int headers_sent,
    int body_started,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry;
    msconnector_runtime_response_companion_entry expired;
    int result;

    if (registry == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response companion registry is required", "runtime");
    }
    memset(&expired, 0, sizeof(expired));
    (void)msconnector_runtime_response_companion_expire(registry, transaction_now_ms());
    entry = response_companion_registry_acquire(registry, transaction_id,
        connector_id, host_id, error);
    result = entry != NULL && msconnector_runtime_transaction_set_response_commit_state_checked(
        entry->transaction, headers_sent, body_started, error);
    if (entry != NULL && response_companion_registry_release_or_expire_use(registry,
            entry, transaction_now_ms(), &expired)) {
        response_companion_destroy_detached_entry(&expired, 1);
        if (result) {
            return runtime_error(error, MSCONNECTOR_ERROR_CORRELATION_EXPIRED,
                "response companion TTL expired at response commitment", "runtime");
        }
    }
    return result;
}
int msconnector_runtime_response_companion_cancel(
    msconnector_runtime_response_companion_registry *registry,
    const char *transaction_id,
    const char *connector_id,
    const char *host_id,
    int upstream_disconnect,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry;
    msconnector_runtime_response_companion_entry detached;
    int result;

    if (registry == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response companion registry is required", "runtime");
    }
    memset(&detached, 0, sizeof(detached));
    (void)msconnector_runtime_response_companion_expire(registry, transaction_now_ms());
    entry = response_companion_registry_acquire(registry, transaction_id,
        connector_id, host_id, error);
    result = entry != NULL && msconnector_runtime_transaction_cancel(entry->transaction,
        upstream_disconnect, error);
    if (entry != NULL && response_companion_registry_detach_in_use(registry,
            entry, &detached)) {
        response_companion_destroy_detached_entry(&detached, 1);
    }
    return result;
}
int msconnector_runtime_response_companion_release(
    msconnector_runtime_response_companion_registry *registry,
    const char *transaction_id,
    const char *connector_id,
    const char *host_id,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry *entry;
    msconnector_runtime_response_companion_entry detached;
    int result;

    if (registry == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response companion registry is required", "runtime");
    }
    memset(&detached, 0, sizeof(detached));
    (void)msconnector_runtime_response_companion_expire(registry, transaction_now_ms());
    entry = response_companion_registry_acquire(registry, transaction_id,
        connector_id, host_id, error);
    if (entry == NULL) {
        return 0;
    }
    result = msconnector_runtime_transaction_finish(entry->transaction, error);
    if (response_companion_registry_detach_in_use(registry, entry,
            &detached)) {
        response_companion_destroy_detached_entry(&detached, 0);
    }
    return result;
}
#endif

size_t msconnector_runtime_response_companion_expire(
    msconnector_runtime_response_companion_registry *registry,
    uint64_t now_ms) {
    size_t expired = 0U;
    msconnector_runtime_response_companion_entry detached;

    if (registry == NULL) {
        return 0U;
    }
    for (;;) {
        memset(&detached, 0, sizeof(detached));
        response_companion_registry_lock(registry);
        if (!response_companion_registry_take_expired_locked(registry, now_ms,
                &detached)) {
            response_companion_registry_unlock(registry);
            break;
        }
        response_companion_registry_unlock(registry);
        response_companion_destroy_detached_entry(&detached, 1);
        ++expired;
    }
    return expired;
}
int msconnector_runtime_response_companion_registry_shutdown(
    msconnector_runtime_response_companion_registry *registry,
    msconnector_error *error) {
    msconnector_runtime_response_companion_entry detached;

    if (error != NULL) {
        msconnector_error_init(error);
    }
    if (registry == NULL) {
        return runtime_error(error, MSCONNECTOR_ERROR_INTERNAL,
            "response companion registry is required", "runtime");
    }
    response_companion_registry_lock(registry);
    registry->shutting_down = 1;
    for (size_t index = 0U;
         index < response_companion_slots(registry); ++index) {
        if (registry->entries[index].occupied && registry->entries[index].in_use) {
            response_companion_registry_unlock(registry);
            return runtime_error(error, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE,
                "response observer must quiesce before companion shutdown", "runtime");
        }
    }
    response_companion_registry_unlock(registry);

    for (;;) {
        int found = 0;

        memset(&detached, 0, sizeof(detached));
        response_companion_registry_lock(registry);
        found = response_companion_registry_take_expired_locked(registry,
            UINT64_MAX, &detached);
        response_companion_registry_unlock(registry);
        if (!found) {
            return 1;
        }
        response_companion_destroy_detached_entry(&detached, 0);
    }
}
