/* SPDX-License-Identifier: Apache-2.0 */
/* Real split SPOP owner task and writer, with controlled native EOS/RELEASE
 * seams. The included binding regression supplies real snapshot/getter code
 * and native message stubs. No OUTCOME is sent on the ordinary path. */
#define _POSIX_C_SOURCE 200809L
#define main haproxy_p4_binding_test_main_unused
#include "haproxy_p4_match_event_test.c"
#undef main

static unsigned int eos_calls, release_calls, outcome_calls, abort_calls;
static unsigned int event_write_calls;
static int fail_after_first_event;
static int seam_event_write(const msconnector_event *, FILE *, char *, size_t, msconnector_error *);
static int seam_eos(haproxy_modsecurity_transaction *, haproxy_modsecurity_decision *);
static int seam_release(haproxy_modsecurity_transaction *, haproxy_modsecurity_decision *);
static void seam_abort(haproxy_modsecurity_transaction *, msconnector_transaction_error_class);
static int seam_claim(haproxy_modsecurity_transaction *);
static int seam_headers(haproxy_modsecurity_transaction *, const haproxy_modsecurity_response *, haproxy_modsecurity_decision *);
static int seam_append(haproxy_modsecurity_transaction *, const unsigned char *, unsigned int, haproxy_modsecurity_decision *);
static int seam_commit(haproxy_modsecurity_transaction *, int, int);
static int seam_outcome(haproxy_modsecurity_transaction *, msconnector_decision_action, const char *, int, int);
static int seam_outcome_event(const haproxy_modsecurity_transaction *, const msconnector_decision *, msconnector_event *, msconnector_error *);
static int seam_error_event(const haproxy_modsecurity_decision *, const char *, char *, size_t, msconnector_error *);
static int seam_owner_error_event(haproxy_modsecurity_transaction *, haproxy_modsecurity_decision *, char *, size_t, msconnector_error *);

#define haproxy_modsecurity_transaction_finish_response_body seam_eos
#define haproxy_modsecurity_transaction_finish_with_decision seam_release
#define haproxy_modsecurity_transaction_abort_with_error seam_abort
#define haproxy_modsecurity_transaction_claim_response_companion seam_claim
#define haproxy_modsecurity_transaction_process_response_headers seam_headers
#define haproxy_modsecurity_transaction_append_response_body_chunk seam_append
#define haproxy_modsecurity_transaction_set_response_commit_state seam_commit
#define haproxy_modsecurity_transaction_record_response_companion_outcome seam_outcome
#define haproxy_modsecurity_transaction_response_event seam_outcome_event
#define haproxy_modsecurity_error_event_write_checked seam_error_event
#define haproxy_modsecurity_transaction_error_event_write_checked seam_owner_error_event
#define msconnector_event_write_jsonl_stream seam_event_write
#include "../src/haproxy_spop_runtime_native_bridge.c"
#undef msconnector_event_write_jsonl_stream
#undef haproxy_modsecurity_transaction_finish_response_body
#undef haproxy_modsecurity_transaction_finish_with_decision
#undef haproxy_modsecurity_transaction_abort_with_error
#undef haproxy_modsecurity_transaction_claim_response_companion
#undef haproxy_modsecurity_transaction_process_response_headers
#undef haproxy_modsecurity_transaction_append_response_body_chunk
#undef haproxy_modsecurity_transaction_set_response_commit_state
#undef haproxy_modsecurity_transaction_record_response_companion_outcome
#undef haproxy_modsecurity_transaction_response_event
#undef haproxy_modsecurity_error_event_write_checked
#undef haproxy_modsecurity_transaction_error_event_write_checked

static int seam_eos(haproxy_modsecurity_transaction *owner, haproxy_modsecurity_decision *decision) {
    assert(owner != NULL && owner->response_body.processed);
    assert(owner->response_companion.outcome_recorded == 0);
    ++eos_calls;
    memset(decision, 0, sizeof(*decision));
    decision->phase = 4; decision->status = 200;
    memcpy(decision->action, "pass", sizeof("pass"));
    return 0;
}
static int seam_release(haproxy_modsecurity_transaction *owner, haproxy_modsecurity_decision *decision) {
    assert(owner != NULL && owner->response_matches.emission_finished);
    assert(owner->response_companion.outcome_recorded == (outcome_calls != 0U));
    ++release_calls;
    memset(decision, 0, sizeof(*decision));
    return 0;
}
static void seam_abort(haproxy_modsecurity_transaction *owner, msconnector_transaction_error_class error) {
    assert(owner != NULL && error == MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR);
    ++abort_calls;
}
static int seam_claim(haproxy_modsecurity_transaction *owner) {
    (void)owner; assert(0 && "unexpected CLAIM"); return 1;
}
static int seam_headers(haproxy_modsecurity_transaction *owner, const haproxy_modsecurity_response *response,
        haproxy_modsecurity_decision *decision) {
    (void)owner; (void)response; (void)decision;
    assert(0 && "unexpected RESPONSE_HEADERS"); return 1;
}
static int seam_append(haproxy_modsecurity_transaction *owner, const unsigned char *body,
        unsigned int size, haproxy_modsecurity_decision *decision) {
    (void)owner; (void)body; (void)size; (void)decision;
    assert(0 && "unexpected BODY"); return 1;
}
static int seam_commit(haproxy_modsecurity_transaction *owner, int headers, int body) {
    (void)owner; (void)headers; (void)body;
    assert(0 && "unexpected COMMIT"); return 1;
}
static int seam_outcome(haproxy_modsecurity_transaction *owner, msconnector_decision_action action,
        const char *transport, int status, int aborted) {
    ++outcome_calls;
    return haproxy_modsecurity_transaction_record_response_companion_outcome(
        owner, action, transport, status, aborted);
}
static int seam_outcome_event(const haproxy_modsecurity_transaction *owner, const msconnector_decision *decision,
        msconnector_event *event, msconnector_error *error) {
    return haproxy_modsecurity_transaction_response_event(owner, decision, event, error);
}
static int seam_error_event(const haproxy_modsecurity_decision *decision, const char *id,
        char *line, size_t size, msconnector_error *error) {
    (void)decision; (void)id; (void)error;
    assert(size > 0U); line[0] = '\0'; return 1;
}
static int seam_owner_error_event(haproxy_modsecurity_transaction *owner, haproxy_modsecurity_decision *decision,
        char *line, size_t size, msconnector_error *error) {
    (void)owner; return seam_error_event(decision, "native-owner-4", line, size, error);
}

static int seam_event_write(const msconnector_event *event, FILE *stream,
        char *line, size_t size, msconnector_error *error) {
    int success = msconnector_event_write_jsonl_stream(event, stream, line, size, error);
    ++event_write_calls;
    if (success && fail_after_first_event && event_write_calls == 1U) {
        /* The first physical row is flushed to the regular file. Subsequent
         * writes use a broken pipe, exercising the real stream sink failure. */
        int descriptors[2];
        assert(pipe(descriptors) == 0);
        assert(close(descriptors[0]) == 0);
        assert(dup2(descriptors[1], fileno(stream)) == fileno(stream));
        assert(close(descriptors[1]) == 0);
    }
    return success;
}

static const char *test_directory;

static FILE *open_test_sink(int fail_sink) {
    if (fail_sink) {
        int descriptors[2];
        assert(pipe(descriptors) == 0);
        assert(close(descriptors[0]) == 0);
        FILE *stream = fdopen(descriptors[1], "w");
        assert(stream != NULL);
        return stream;
    }
    char path[4096];
    int rendered = snprintf(path, sizeof(path), "%s/spop-p4-eos-XXXXXX", test_directory);
    assert(rendered > 0 && (size_t)rendered < sizeof(path));
    int descriptor = mkstemp(path);
    assert(descriptor >= 0);
    assert(unlink(path) == 0);
    FILE *stream = fdopen(descriptor, "w+");
    assert(stream != NULL);
    return stream;
}

static void test_eos_release_route(int fail_sink, int with_outcome, int partial_sink) {
    haproxy_modsecurity_transaction owner = healthy_owner(1);
    agent_state *state = calloc(1U, sizeof(*state));
    spop_bridge_task_context *context = calloc(1U, sizeof(*context));
    assert(state != NULL && context != NULL);
    snapshot_before(&owner); native_count = 1U; native_ids[0] = 4001; snapshot_after(&owner);
    eos_calls = release_calls = outcome_calls = abort_calls = event_write_calls = 0U;
    fail_after_first_event = partial_sink;
    assert(pthread_mutex_init(&state->decision_log_lock, NULL) == 0);
    state->decision_log_lock_initialized = 1;
    state->decision_log = open_test_sink(fail_sink);
    assert(state->decision_log != NULL);
    FILE *retained_sink = NULL;
    if (partial_sink) {
        int descriptor = dup(fileno(state->decision_log));
        assert(descriptor >= 0);
        retained_sink = fdopen(descriptor, "r");
        assert(retained_sink != NULL);
    }
    context->state = state; context->transaction = &owner;
    context->command.operation = HAPROXY_SPOP_RESPONSE_COMPANION_RESPONSE_EOS;
    run_spop_bridge_task(context);
    assert(eos_calls == 1U && outcome_calls == 0U && release_calls == 0U);
    assert(owner.response_companion.outcome_recorded == 0);
    if (fail_sink || partial_sink) {
        assert(context->success == 0);
        assert(state->decision_log_error.code == MSCONNECTOR_ERROR_IO);
        assert(context->error.code == MSCONNECTOR_ERROR_IO);
        if (partial_sink) {
            char line[8192];
            rewind(retained_sink);
            assert(fgets(line, sizeof(line), retained_sink) != NULL);
            assert(strstr(line, "native_phase4_rule_match") != NULL);
            assert(strstr(line, "native_phase4_matches_complete") == NULL);
            assert(fgets(line, sizeof(line), retained_sink) == NULL);
            assert(event_write_calls == 2U);
        }
    } else {
        assert(context->success == 1 && context->transaction_consumed == 0);
        assert(state->decision_log_error.code == MSCONNECTOR_ERROR_NONE);
        assert(owner.response_matches.emission_finished == 1);
        rewind(state->decision_log);
        char line[8192]; unsigned int rows = 0U;
        while (fgets(line, sizeof(line), state->decision_log) != NULL) {
            assert(strstr(line, "\"transaction_id\":\"native-owner-4\"") != NULL);
            assert(strstr(line, "\"actual_action\":\"\"") != NULL);
            assert(strstr(line, "\"transport_result\":\"not_observable\"") != NULL);
            assert(strstr(line, "host_outcome") == NULL);
#ifdef HAPROXY_HAVE_MSC_GET_RULES_MESSAGES_RULE_IDS
            assert(strstr(line, rows == 0U ? "native_phase4_rule_match" :
                "native_phase4_matches_complete") != NULL);
#else
            assert(strstr(line, "native_phase4_matches_incomplete") != NULL);
#endif
            ++rows;
        }
#ifdef HAPROXY_HAVE_MSC_GET_RULES_MESSAGES_RULE_IDS
        assert(rows == 2U);
#else
        assert(rows == 1U);
#endif
        assert(fseek(state->decision_log, 0L, SEEK_END) == 0);
        unsigned int emitted = event_write_calls;
        assert(spop_bridge_p4_match_events_write(context) == 1);
        assert(event_write_calls == emitted); /* Completed native set is never replayed. */
        if (with_outcome) {
            msconnector_decision_set_allow(&context->outcome_decision);
            context->outcome_decision.phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
            context->command.operation = HAPROXY_SPOP_RESPONSE_COMPANION_OUTCOME;
            context->command.decision = &context->outcome_decision;
            context->command.action = MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION;
            context->command.transport_result = "connection_aborted";
            context->command.visible_http_status = 200;
            context->command.connection_aborted = 1;
            run_spop_bridge_task(context);
            assert(context->success == 1 && context->transaction_consumed == 0);
            assert(outcome_calls == 1U && event_write_calls == emitted + 1U);
            assert(owner.response_companion.outcome_recorded == 1);
            rewind(state->decision_log);
            unsigned int native_rows = 0U, outcome_rows = 0U;
            while (fgets(line, sizeof(line), state->decision_log) != NULL) {
                assert(strstr(line, "\"transaction_id\":\"native-owner-4\"") != NULL);
                if (strstr(line, "\"event\":\"host_outcome\"") != NULL) {
                    ++outcome_rows;
                    assert(strstr(line, "native_phase4_host_outcome") != NULL);
                    assert(strstr(line, "\"actual_action\":\"abort_connection\"") != NULL);
                    assert(strstr(line, "\"transport_result\":\"connection_aborted\"") != NULL);
                    assert(strstr(line, "\"visible_http_status\":200") != NULL);
                    assert(strstr(line, "\"connection_aborted\":true") != NULL);
                } else {
                    ++native_rows;
                    assert(strstr(line, "\"transport_result\":\"not_observable\"") != NULL);
                }
            }
            assert(native_rows == rows && outcome_rows == 1U);
            assert(fseek(state->decision_log, 0L, SEEK_END) == 0);
        }
    }
    unsigned int rows_before_release = event_write_calls;
    context->command.operation = HAPROXY_SPOP_RESPONSE_COMPANION_RELEASE;
    run_spop_bridge_task(context);
    assert(context->transaction_consumed == 1);
    assert(outcome_calls == (with_outcome ? 1U : 0U));
    assert(event_write_calls == rows_before_release);
    if (fail_sink || partial_sink) {
        assert(context->success == 0 && release_calls == 0U && abort_calls == 1U);
        assert(state->decision_log_error.code == MSCONNECTOR_ERROR_IO);
    } else {
        assert(context->success == 1 && release_calls == 1U && abort_calls == 0U);
    }
    if (retained_sink != NULL) { assert(fclose(retained_sink) == 0); }
    (void)fclose(state->decision_log);
    assert(pthread_mutex_destroy(&state->decision_log_lock) == 0);
    free(context); free(state);
}

/* EOS succeeds, then the separate host OUTCOME hits a physical sink failure.
 * The native match rows remain valid originals; no host-outcome success row
 * or replay can be inferred from recording the host action in the owner. */
static void test_outcome_sink_failure(void) {
    haproxy_modsecurity_transaction owner = healthy_owner(1);
    agent_state *state = calloc(1U, sizeof(*state));
    spop_bridge_task_context *context = calloc(1U, sizeof(*context));
    assert(state != NULL && context != NULL);
    snapshot_before(&owner); native_count = 1U; native_ids[0] = 4001; snapshot_after(&owner);
    eos_calls = release_calls = outcome_calls = abort_calls = event_write_calls = 0U;
    fail_after_first_event = 0;
    assert(pthread_mutex_init(&state->decision_log_lock, NULL) == 0);
    state->decision_log_lock_initialized = 1;
    state->decision_log = open_test_sink(0);
    context->state = state; context->transaction = &owner;
    context->command.operation = HAPROXY_SPOP_RESPONSE_COMPANION_RESPONSE_EOS;
    run_spop_bridge_task(context);
    assert(context->success == 1 && context->transaction_consumed == 0);
    assert(eos_calls == 1U && outcome_calls == 0U && release_calls == 0U);
    assert(owner.response_matches.emission_finished == 1);
    assert(state->decision_log_error.code == MSCONNECTOR_ERROR_NONE);
    unsigned int emitted = event_write_calls;
#ifdef HAPROXY_HAVE_MSC_GET_RULES_MESSAGES_RULE_IDS
    assert(emitted == 2U);
#else
    assert(emitted == 1U);
#endif

    int retained_descriptor = dup(fileno(state->decision_log));
    assert(retained_descriptor >= 0);
    FILE *retained_sink = fdopen(retained_descriptor, "r");
    assert(retained_sink != NULL);
    int descriptors[2];
    assert(pipe(descriptors) == 0);
    assert(close(descriptors[0]) == 0);
    assert(dup2(descriptors[1], fileno(state->decision_log)) ==
        fileno(state->decision_log));
    assert(close(descriptors[1]) == 0);

    msconnector_decision_set_allow(&context->outcome_decision);
    context->outcome_decision.phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    context->command.operation = HAPROXY_SPOP_RESPONSE_COMPANION_OUTCOME;
    context->command.decision = &context->outcome_decision;
    context->command.action = MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION;
    context->command.transport_result = "connection_aborted";
    context->command.visible_http_status = 200;
    context->command.connection_aborted = 1;
    run_spop_bridge_task(context);
    assert(context->success == 0 && context->transaction_consumed == 0);
    assert(context->error.code == MSCONNECTOR_ERROR_IO);
    assert(state->decision_log_error.code == MSCONNECTOR_ERROR_IO);
    assert(outcome_calls == 1U && event_write_calls == emitted + 1U);
    assert(owner.response_companion.outcome_recorded == 1);

    /* A retry stops at the sticky sink guard, before recording or writing. */
    run_spop_bridge_task(context);
    assert(context->success == 0 && context->error.code == MSCONNECTOR_ERROR_IO);
    assert(outcome_calls == 1U && event_write_calls == emitted + 1U);
    context->command.operation = HAPROXY_SPOP_RESPONSE_COMPANION_RELEASE;
    run_spop_bridge_task(context);
    assert(context->success == 0 && context->transaction_consumed == 1);
    assert(context->error.code == MSCONNECTOR_ERROR_IO);
    assert(state->decision_log_error.code == MSCONNECTOR_ERROR_IO);
    assert(release_calls == 0U && abort_calls == 1U);
    assert(outcome_calls == 1U && event_write_calls == emitted + 1U);

    rewind(retained_sink);
    char line[8192];
    unsigned int rows = 0U;
    while (fgets(line, sizeof(line), retained_sink) != NULL) {
        assert(strstr(line, "\"transaction_id\":\"native-owner-4\"") != NULL);
        assert(strstr(line, "host_outcome") == NULL);
        assert(strstr(line, "\"actual_action\":\"\"") != NULL);
        assert(strstr(line, "\"transport_result\":\"not_observable\"") != NULL);
#ifdef HAPROXY_HAVE_MSC_GET_RULES_MESSAGES_RULE_IDS
        assert(strstr(line, rows == 0U ? "native_phase4_rule_match" :
            "native_phase4_matches_complete") != NULL);
#else
        assert(strstr(line, "native_phase4_matches_incomplete") != NULL);
#endif
        ++rows;
    }
    assert(rows == emitted);
    assert(fclose(retained_sink) == 0);
    (void)fclose(state->decision_log);
    assert(pthread_mutex_destroy(&state->decision_log_lock) == 0);
    free(context); free(state);
}

int main(int argc, char **argv) {
    assert(argc == 2 && argv[1][0] == '/');
    test_directory = argv[1];
    void (*previous_sigpipe)(int) = signal(SIGPIPE, SIG_IGN);
    assert(previous_sigpipe != SIG_ERR);
    test_eos_release_route(0, 0, 0);
    test_eos_release_route(0, 1, 0);
    test_eos_release_route(1, 0, 0);
    test_outcome_sink_failure();
#ifdef HAPROXY_HAVE_MSC_GET_RULES_MESSAGES_RULE_IDS
    test_eos_release_route(0, 0, 1);
#endif
    assert(signal(SIGPIPE, previous_sigpipe) != SIG_ERR);
    puts("HAProxy SPOP EOS -> native observation -> RELEASE tests: PASS");
    return 0;
}
