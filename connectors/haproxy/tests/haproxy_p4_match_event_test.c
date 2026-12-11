/* SPDX-License-Identifier: Apache-2.0 */
/* Native API seam: exercise the real binding's P4 observation state machine.
 * Compile with function/data sections and --gc-sections; unrelated engine
 * entrypoints are discarded, and the three native observation APIs below
 * replace their transaction-local libModSecurity implementations. */
#include <assert.h>
#include <stdio.h>
#include <string.h>

#include "../src/haproxy_modsecurity_binding.c"

static int64_t native_ids[HAPROXY_P4_MATCH_CAPACITY + 1U];
static size_t native_count;
static size_t native_body_length;
static int native_short_read;

size_t msc_get_rules_messages_size(const Transaction *transaction) {
    assert(transaction != NULL);
    return native_count;
}

size_t msc_get_rules_messages_rule_ids(const Transaction *transaction,
        int64_t *ids, size_t capacity) {
    assert(transaction != NULL);
    size_t copied = native_count < capacity ? native_count : capacity;
    memcpy(ids, native_ids, copied * sizeof(*ids));
    return native_short_read && copied > 0U ? copied - 1U : copied;
}

size_t msc_get_response_body_length(Transaction *transaction) {
    assert(transaction != NULL);
    return native_body_length;
}

static haproxy_modsecurity_transaction healthy_owner(int companion) {
    haproxy_modsecurity_transaction owner;
    memset(&owner, 0, sizeof(owner));
    owner.transaction = (Transaction *)&native_count;
    owner.contract_initialized = 1;
    owner.contract.profile_id = companion ? MSCONNECTOR_PROFILE_HAPROXY_SPOE_SPOP :
        MSCONNECTOR_PROFILE_HAPROXY_HTX;
    owner.contract.last_completed_phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    owner.contract.active_phase = -1;
    owner.contract.completed_phase_mask = MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL;
    owner.contract.status = MSCONNECTOR_TRANSACTION_STATUS_COMPLETED;
    owner.contract.engine_decision = MSCONNECTOR_TRANSACTION_DECISION_ALLOW;
    owner.contract.response_status = 200;
    owner.contract.response_committed = 1;
    owner.response_body.processed = 1;
    owner.response_body.started = 1;
    owner.response_body.bytes_seen = 17U;
    owner.response_body.bytes_inspected = 17U;
    owner.response_companion.response_companion_claimed = companion;
    memcpy(owner.request_id, "native-owner-4", sizeof("native-owner-4"));
    native_count = 0U;
    native_body_length = 17U;
    native_short_read = 0;
    memset(native_ids, 0, sizeof(native_ids));
    return owner;
}

static void snapshot_before(haproxy_modsecurity_transaction *owner) {
    begin_native_p4_matches(owner);
}

static void snapshot_after(haproxy_modsecurity_transaction *owner) {
    complete_native_p4_matches(owner);
}

static haproxy_modsecurity_p4_event_result next_event(
        haproxy_modsecurity_transaction *owner, size_t index, msconnector_event *event,
        char rule_id[32], msconnector_error *error) {
    return haproxy_modsecurity_transaction_p4_match_event(owner, index, event,
        rule_id, 32U, error);
}

static void require_incomplete(haproxy_modsecurity_transaction *owner) {
    msconnector_event event;
    msconnector_error error;
    char rule_id[32];
    msconnector_error_init(&error);
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(owner, &error) == 1);
    assert(next_event(owner, 0U, &event, rule_id, &error) ==
        HAPROXY_MODSECURITY_P4_EVENT_INCOMPLETE);
    assert(strcmp(event.meta.event, "observation_incomplete") == 0);
    assert(strcmp(event.decision.reason, "native_phase4_matches_incomplete") == 0);
    assert(event.decision.status == MSCONNECTOR_STATUS_UNSUPPORTED);
    assert(event.decision.rule_id == NULL);
    assert(error.code == MSCONNECTOR_ERROR_NONE);
    assert(owner->contract.engine_decision == MSCONNECTOR_TRANSACTION_DECISION_ALLOW);
    assert(owner->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE);
    assert(owner->contract.status == MSCONNECTOR_TRANSACTION_STATUS_COMPLETED);
    assert(owner->contract.cleanup_started == 0);
    assert(owner->response_companion.response_companion_connection_aborted == 0);
    assert(strcmp(event.decision.requested_action, "allow") == 0);
    assert(strcmp(event.decision.action, "allow") == 0);
    assert(event.flags.connection_aborted == 0);
}

static void test_complete_ordered_matches(void) {
    haproxy_modsecurity_transaction owner = healthy_owner(0);
    msconnector_event event;
    msconnector_error error;
    char rule_id[32];
    msconnector_error_init(&error);
    native_ids[0] = 1001; native_ids[1] = 3001; native_count = 2U;
    snapshot_before(&owner);
    native_ids[2] = 4001; native_ids[3] = 4002; native_count = 4U;
    snapshot_after(&owner);
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 1);
    for (size_t index = 0U; index < 2U; ++index) {
        assert(next_event(&owner, index, &event, rule_id, &error) ==
            HAPROXY_MODSECURITY_P4_EVENT_MATCH);
        assert(strcmp(rule_id, index == 0U ? "4001" : "4002") == 0);
        assert(strcmp(event.meta.transaction_id, "native-owner-4") == 0);
        assert(strcmp(event.meta.integration_mode, "native-htx") == 0);
        assert(strcmp(event.decision.reason, "native_phase4_rule_match") == 0);
        assert(event.decision.phase == MSCONNECTOR_PHASE_RESPONSE_BODY);
        assert(event.flags.eos_seen == 1);
        assert(event.body.bytes_seen == 17U && event.body.bytes_inspected == 17U);
    }
    assert(next_event(&owner, 2U, &event, rule_id, &error) ==
        HAPROXY_MODSECURITY_P4_EVENT_COMPLETE);
    assert(strcmp(event.meta.event, "phase_complete") == 0);
    assert(strcmp(event.decision.reason, "native_phase4_matches_complete") == 0);
    assert(event.decision.rule_id == NULL);
    assert(next_event(&owner, 2U, &event, rule_id, &error) ==
        HAPROXY_MODSECURITY_P4_EVENT_ERROR);
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 2);
}

static void test_zero_matches_and_partial_body(void) {
    haproxy_modsecurity_transaction owner = healthy_owner(0);
    msconnector_event event;
    msconnector_error error;
    char rule_id[32];
    msconnector_error_init(&error);
    snapshot_before(&owner);
    native_body_length = 9U;
    snapshot_after(&owner);
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 1);
    assert(next_event(&owner, 0U, &event, rule_id, &error) ==
        HAPROXY_MODSECURITY_P4_EVENT_COMPLETE);
    assert(event.flags.body_truncated == 1 && event.body.bytes_inspected == 9U);
}

static void test_incomplete_snapshots(void) {
    haproxy_modsecurity_transaction owner = healthy_owner(0);
    require_incomplete(&owner); /* No snapshots are never a complete empty list. */
    owner = healthy_owner(0);
    native_count = HAPROXY_P4_MATCH_CAPACITY + 1U;
    snapshot_before(&owner); snapshot_after(&owner);
    require_incomplete(&owner);
    owner = healthy_owner(0);
    native_count = 1U; native_ids[0] = 3001;
    snapshot_before(&owner);
    native_ids[0] = 3999;
    snapshot_after(&owner);
    require_incomplete(&owner);
    owner = healthy_owner(0);
    snapshot_before(&owner);
    native_count = 1U; native_ids[0] = 4001; native_short_read = 1;
    snapshot_after(&owner);
    require_incomplete(&owner);
    owner = healthy_owner(0);
    snapshot_before(&owner);
    native_count = 1U; native_ids[0] = -1;
    snapshot_after(&owner);
    require_incomplete(&owner);
    owner = healthy_owner(0);
    snapshot_before(&owner); native_body_length = 18U; snapshot_after(&owner);
    require_incomplete(&owner);
}

static void test_owner_and_emission_guards(void) {
    haproxy_modsecurity_transaction owner = healthy_owner(0);
    msconnector_event event;
    msconnector_error error;
    char rule_id[32];
    msconnector_error_init(&error);
    snapshot_before(&owner); snapshot_after(&owner);
    assert(next_event(&owner, 0U, &event, rule_id, &error) ==
        HAPROXY_MODSECURITY_P4_EVENT_ERROR);
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 1);
    assert(next_event(&owner, 1U, &event, rule_id, &error) ==
        HAPROXY_MODSECURITY_P4_EVENT_ERROR);
    owner = healthy_owner(1);
    owner.response_companion.response_companion_claimed = 0;
    snapshot_before(&owner); snapshot_after(&owner);
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 1);
    assert(next_event(&owner, 0U, &event, rule_id, &error) ==
        HAPROXY_MODSECURITY_P4_EVENT_ERROR); /* No claimed native companion owner. */
    owner = healthy_owner(0);
    owner.contract.cleanup_started = 1;
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 0);
    owner = healthy_owner(0);
    owner.contract.engine_decision = MSCONNECTOR_TRANSACTION_DECISION_BLOCK;
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 0);
}

static void test_native_companion_eos_without_outcome(void) {
    haproxy_modsecurity_transaction owner = healthy_owner(1);
    msconnector_event event;
    msconnector_error error;
    char rule_id[32];
    msconnector_error_init(&error);
    snapshot_before(&owner); native_ids[0] = 4001; native_count = 1U;
    snapshot_after(&owner);
    assert(owner.response_companion.outcome_recorded == 0);
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 1);
    for (size_t index = 0U; index < 2U; ++index) {
        assert(next_event(&owner, index, &event, rule_id, &error) ==
            (index == 0U ? HAPROXY_MODSECURITY_P4_EVENT_MATCH : HAPROXY_MODSECURITY_P4_EVENT_COMPLETE));
        assert(strcmp(event.meta.integration_mode, "spop-htx-response-companion") == 0);
        assert(strcmp(event.decision.requested_action, "allow") == 0);
        assert(event.decision.actual_action == NULL);
        assert(event.http.visible_http_status == 0);
        assert(strcmp(event.http.transport_result, "not_observable") == 0);
        assert(event.flags.connection_aborted == 0);
    }
    assert(owner.response_companion.outcome_recorded == 0);
}

static void test_actual_abort_is_preserved(void) {
    haproxy_modsecurity_transaction owner = healthy_owner(1);
    msconnector_event event;
    msconnector_error error;
    char rule_id[32];
    msconnector_error_init(&error);
    snapshot_before(&owner); native_ids[0] = 4001; native_count = 1U;
    snapshot_after(&owner);
    assert(haproxy_modsecurity_transaction_record_response_companion_outcome(&owner,
        MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION, "connection_aborted", 200, 1) == 0);
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 1);
    for (size_t index = 0U; index < 2U; ++index) {
        assert(next_event(&owner, index, &event, rule_id, &error) ==
            (index == 0U ? HAPROXY_MODSECURITY_P4_EVENT_MATCH : HAPROXY_MODSECURITY_P4_EVENT_COMPLETE));
        assert(strcmp(event.decision.requested_action, "allow") == 0);
        assert(strcmp(event.decision.action, "abort_connection") == 0);
        assert(strcmp(event.decision.actual_action, "abort_connection") == 0);
        assert(event.decision.status == MSCONNECTOR_STATUS_BLOCKED);
        assert(strcmp(event.http.transport_result, "connection_aborted") == 0);
        assert(event.http.visible_http_status == 200 && event.flags.connection_aborted == 1);
    }
    owner = healthy_owner(1);
    snapshot_before(&owner); native_count = HAPROXY_P4_MATCH_CAPACITY + 1U;
    snapshot_after(&owner);
    assert(haproxy_modsecurity_transaction_record_response_companion_outcome(&owner,
        MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION, "connection_aborted", 200, 1) == 0);
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 1);
    assert(next_event(&owner, 0U, &event, rule_id, &error) ==
        HAPROXY_MODSECURITY_P4_EVENT_INCOMPLETE);
    assert(event.decision.status == MSCONNECTOR_STATUS_UNSUPPORTED);
    assert(strcmp(event.decision.actual_action, "abort_connection") == 0);
    assert(event.flags.connection_aborted == 1);
}

static void test_incompatible_host_outcome_is_not_healthy_allow(void) {
    const char *transports[] = {"connection_aborted", "unknown_host_token", "http_status"};
    const int visible_statuses[] = {200, 200, 502};
    for (size_t index = 0U; index < 3U; ++index) {
        haproxy_modsecurity_transaction owner = healthy_owner(1);
        msconnector_event event;
        msconnector_error error;
        char rule_id[32];
        msconnector_error_init(&error);
        snapshot_before(&owner); snapshot_after(&owner);
        assert(haproxy_modsecurity_transaction_record_response_companion_outcome(&owner,
            MSCONNECTOR_DECISION_ACTION_ALLOW, transports[index], visible_statuses[index], 0) == 0);
        assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 1);
        assert(next_event(&owner, 0U, &event, rule_id, &error) ==
            HAPROXY_MODSECURITY_P4_EVENT_COMPLETE);
        assert(event.decision.status == MSCONNECTOR_STATUS_UNSUPPORTED);
        assert(strcmp(event.decision.requested_action, "allow") == 0);
        assert(strcmp(event.decision.actual_action, "allow") == 0);
        assert(strcmp(event.http.transport_result, transports[index]) == 0);
        assert(event.http.visible_http_status == visible_statuses[index]);
        assert(event.flags.connection_aborted == 0);
        assert(error.code == MSCONNECTOR_ERROR_NONE);
        assert(owner.contract.engine_decision == MSCONNECTOR_TRANSACTION_DECISION_ALLOW);
        assert(owner.contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE);
    }
    haproxy_modsecurity_transaction owner = healthy_owner(1);
    msconnector_event event;
    msconnector_error error;
    char rule_id[32];
    msconnector_error_init(&error);
    snapshot_before(&owner); snapshot_after(&owner);
    assert(haproxy_modsecurity_transaction_record_response_companion_outcome(&owner,
        MSCONNECTOR_DECISION_ACTION_ALLOW, "http_status", 200, 0) == 0);
    assert(haproxy_modsecurity_transaction_begin_p4_match_events(&owner, &error) == 1);
    assert(next_event(&owner, 0U, &event, rule_id, &error) == HAPROXY_MODSECURITY_P4_EVENT_COMPLETE);
    assert(event.decision.status == MSCONNECTOR_STATUS_OK);
    assert(strcmp(event.decision.actual_action, "allow") == 0);
}

int main(void) {
#ifdef HAPROXY_HAVE_MSC_GET_RULES_MESSAGES_RULE_IDS
    test_complete_ordered_matches();
    test_zero_matches_and_partial_body();
    test_incomplete_snapshots();
    test_owner_and_emission_guards();
    test_native_companion_eos_without_outcome();
    test_actual_abort_is_preserved();
    test_incompatible_host_outcome_is_not_healthy_allow();
#else
    haproxy_modsecurity_transaction owner = healthy_owner(0);
    snapshot_before(&owner); snapshot_after(&owner);
    require_incomplete(&owner);
    /* Keep references so baseline compilation checks every test function. */
    (void)test_complete_ordered_matches;
    (void)test_zero_matches_and_partial_body;
    (void)test_incomplete_snapshots;
    (void)test_owner_and_emission_guards;
    (void)test_native_companion_eos_without_outcome;
    (void)test_actual_abort_is_preserved;
    (void)test_incompatible_host_outcome_is_not_healthy_allow;
#endif
    puts("HAProxy P4 native match observation tests: PASS");
    return 0;
}
