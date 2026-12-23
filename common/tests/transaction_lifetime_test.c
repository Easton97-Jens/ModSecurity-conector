/* SPDX-License-Identifier: Apache-2.0 */
/* Regression checks for lifetimes and ordering: engine and rules set against
 * live transactions, the P1-P4 contract, the correlation registry and the MRC1
 * companion client. */

#define _POSIX_C_SOURCE 200809L

#ifdef NDEBUG
#error "The checks are asserts, so no build may disable them."
#endif
#include <assert.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#include <sys/socket.h>
#include <unistd.h>

#include "msconnector/modsecurity_engine.h"
#include "common/runtime/response_companion_client.h"

#define ALL_PHASES 4U

static const enum msconnector_phase phases[ALL_PHASES] = {
    MSCONNECTOR_PHASE_REQUEST_HEADERS, MSCONNECTOR_PHASE_REQUEST_BODY,
    MSCONNECTOR_PHASE_RESPONSE_HEADERS, MSCONNECTOR_PHASE_RESPONSE_BODY
};

typedef struct engine_probe {
    int inits;
    int cleanups;
    int rules_created;
    int rules_destroyed;
    int logged;
    atomic_int transactions_freed;
    atomic_int freed_after_rules;
} engine_probe;

static int probe_init(void *userdata, msconnector_error *error) {
    msconnector_error_init(error);
    ++((engine_probe *)userdata)->inits;
    return 1;
}
static void probe_cleanup(void *userdata) { ++((engine_probe *)userdata)->cleanups; }
static void *probe_create_rules(void *userdata, msconnector_error *error) {
    msconnector_error_init(error);
    ++((engine_probe *)userdata)->rules_created;
    return userdata;
}
static void probe_destroy_rules(void *userdata, void *rules) {
    (void)rules;
    ++((engine_probe *)userdata)->rules_destroyed;
}
static void *probe_new_transaction(void *userdata, void *rules, const char *id,
    msconnector_error *error) {
    (void)rules;
    (void)id;
    msconnector_error_init(error);
    return userdata;
}
static void probe_free_transaction(void *userdata, void *transaction) {
    engine_probe *probe = userdata;

    (void)transaction;
    (void)atomic_fetch_add(&probe->transactions_freed, 1);
    if (probe->rules_destroyed != 0) {
        atomic_store(&probe->freed_after_rules, 1);
    }
}
static int probe_response(void *userdata, void *transaction,
    const msconnector_response *response, msconnector_decision *decision,
    msconnector_error *error) {
    (void)userdata;
    (void)transaction;
    (void)response;
    msconnector_decision_init(decision);
    msconnector_error_init(error);
    return 1;
}
static int probe_logging(void *userdata, void *transaction, msconnector_error *error) {
    (void)transaction;
    msconnector_error_init(error);
    ++((engine_probe *)userdata)->logged;
    return 1;
}

static void open_engine(msconnector_modsecurity_engine *engine, engine_probe *probe) {
    msconnector_modsecurity_engine_ops ops;
    msconnector_error error;

    memset(probe, 0, sizeof(*probe));
    memset(&ops, 0, sizeof(ops));
    ops.userdata = probe;
    ops.init = probe_init;
    ops.cleanup = probe_cleanup;
    ops.create_rules_set = probe_create_rules;
    ops.destroy_rules_set = probe_destroy_rules;
    ops.new_transaction = probe_new_transaction;
    ops.free_transaction = probe_free_transaction;
    ops.process_response_headers = probe_response;
    ops.process_logging = probe_logging;
    msconnector_modsecurity_engine_init(engine, &ops);
    msconnector_error_init(&error);
    assert(msconnector_modsecurity_engine_start(engine, &error));
    assert(msconnector_modsecurity_engine_start(engine, &error));
    assert(probe->inits == 1);
    assert(msconnector_modsecurity_engine_create_rules(engine, &error));
}

static void engine_outlives_its_transactions(void) {
    msconnector_modsecurity_engine engine;
    msconnector_modsecurity_transaction first;
    msconnector_modsecurity_transaction second;
    msconnector_modsecurity_transaction late;
    msconnector_error error;
    engine_probe probe;

    open_engine(&engine, &probe);
    msconnector_error_init(&error);
    assert(msconnector_modsecurity_transaction_init(&first, &engine, "tx-1", &error));
    assert(msconnector_modsecurity_transaction_init(&second, &engine, "tx-2", &error));
    assert(msconnector_modsecurity_engine_live_transactions(&engine) == 2UL);

    assert(!msconnector_modsecurity_engine_create_rules(&engine, &error));
    assert(error.code == MSCONNECTOR_ERROR_PHASE_SEQUENCE && probe.rules_created == 1);
    msconnector_modsecurity_engine_destroy_rules(&engine);
    msconnector_modsecurity_engine_cleanup(&engine);
    msconnector_modsecurity_engine_cleanup(&engine);
    assert(probe.rules_destroyed == 0 && probe.cleanups == 0);
    msconnector_error_init(&error);
    assert(!msconnector_modsecurity_transaction_init(&late, &engine, "tx-3", &error));
    msconnector_modsecurity_transaction_cleanup(&late);
    assert(msconnector_modsecurity_engine_live_transactions(&engine) == 2UL);

    msconnector_modsecurity_transaction_cleanup(&first);
    msconnector_modsecurity_transaction_cleanup(&first);
    assert(probe.rules_destroyed == 0 && probe.cleanups == 0);
    assert(!msconnector_modsecurity_engine_is_closed(&engine));
    msconnector_modsecurity_transaction_cleanup(&second);
    assert(msconnector_modsecurity_engine_is_closed(&engine));
    assert(probe.transactions_freed == 2 && probe.freed_after_rules == 0);
    assert(probe.rules_destroyed == 1 && probe.cleanups == 1);
    msconnector_modsecurity_engine_cleanup(&engine);
    assert(probe.rules_destroyed == 1 && probe.cleanups == 1);
}

typedef struct engine_race {
    msconnector_modsecurity_engine engine;
    msconnector_modsecurity_transaction transactions[4];
    pthread_barrier_t start;
} engine_race;

typedef struct engine_race_slot {
    engine_race *race;
    size_t index;
} engine_race_slot;

static void *finish_transaction(void *opaque) {
    const engine_race_slot *slot = opaque;

    (void)pthread_barrier_wait(&slot->race->start);
    msconnector_modsecurity_transaction_cleanup(&slot->race->transactions[slot->index]);
    return NULL;
}

/* Whoever comes last tears down, and exactly once. */
static void engine_teardown_races_with_its_transactions(void) {
    static engine_race race;
    msconnector_error error;

    for (int round = 0; round < 200; ++round) {
        engine_race_slot slots[4];
        pthread_t threads[4];
        engine_probe probe;

        open_engine(&race.engine, &probe);
        msconnector_error_init(&error);
        assert(pthread_barrier_init(&race.start, NULL, 5U) == 0);
        for (size_t index = 0U; index < 4U; ++index) {
            slots[index] = (engine_race_slot){&race, index};
            assert(msconnector_modsecurity_transaction_init(
                &race.transactions[index], &race.engine, "tx", &error));
            assert(pthread_create(&threads[index], NULL, finish_transaction,
                &slots[index]) == 0);
        }
        (void)pthread_barrier_wait(&race.start);
        msconnector_modsecurity_engine_cleanup(&race.engine);
        for (size_t index = 0U; index < 4U; ++index) {
            assert(pthread_join(threads[index], NULL) == 0);
        }
        assert(pthread_barrier_destroy(&race.start) == 0);
        assert(msconnector_modsecurity_engine_is_closed(&race.engine));
        assert(probe.rules_destroyed == 1 && probe.cleanups == 1);
    }
}

static void engine_checks_route_and_order(void) {
    msconnector_modsecurity_engine engine;
    msconnector_modsecurity_transaction transaction;
    msconnector_decision decision;
    msconnector_response response;
    msconnector_error error;
    engine_probe probe;

    open_engine(&engine, &probe);
    memset(&response, 0, sizeof(response));
    msconnector_error_init(&error);
    assert(msconnector_modsecurity_transaction_init(&transaction, &engine, "tx", &error));

    /* Early logging fails, repeatedly, and leaves the transaction usable. */
    assert(!msconnector_modsecurity_process_logging(&transaction, &error));
    assert(!msconnector_modsecurity_process_logging(&transaction, &error));
    assert(probe.logged == 0);
    assert(!msconnector_transaction_contract_is_terminal(&transaction.state.contract));
    assert(msconnector_transaction_state_mark_phase(&transaction.state, phases[0]));
    assert(!msconnector_transaction_state_mark_phase(&transaction.state,
        MSCONNECTOR_PHASE_LOGGING));
    assert(msconnector_transaction_state_mark_phase(&transaction.state, phases[1]));

    msconnector_error_init(&error);
    assert(!msconnector_modsecurity_process_response_headers_companion(&transaction,
        &response, &decision, &error));
    assert(error.code == MSCONNECTOR_ERROR_UNSUPPORTED_PHASE);
    assert(msconnector_transaction_state_mark_phase(&transaction.state, phases[2]));
    assert(msconnector_transaction_state_mark_phase(&transaction.state, phases[3]));
    msconnector_error_init(&error);
    assert(msconnector_modsecurity_process_logging(&transaction, &error));
    assert(probe.logged == 1);
    msconnector_modsecurity_transaction_cleanup(&transaction);
    msconnector_modsecurity_engine_cleanup(&engine);
    assert(probe.rules_destroyed == 1 && probe.cleanups == 1);
}

static void contradictory_decisions_do_not_pass(void) {
    msconnector_decision decision;

    msconnector_decision_set_allow(&decision);
    assert(msconnector_transaction_decision_kind_from_engine(&decision) ==
        MSCONNECTOR_TRANSACTION_DECISION_ALLOW);
    decision.status = MSCONNECTOR_STATUS_BLOCKED;
    assert(msconnector_transaction_decision_kind_from_engine(&decision) ==
        MSCONNECTOR_TRANSACTION_DECISION_INVALID_ENGINE_RESPONSE);
    msconnector_decision_set_log_only(&decision, "late");
    assert(msconnector_transaction_decision_kind_from_engine(&decision) ==
        MSCONNECTOR_TRANSACTION_DECISION_LOG_ONLY);
    decision.status = MSCONNECTOR_STATUS_UNSUPPORTED;
    assert(msconnector_transaction_decision_kind_from_engine(&decision) ==
        MSCONNECTOR_TRANSACTION_DECISION_INVALID_ENGINE_RESPONSE);
}

static void metadata_is_all_or_nothing(void) {
    static char uri[MSCONNECTOR_TRANSACTION_CONTRACT_URI_SIZE + 1U];
    msconnector_transaction_contract contract;
    char rule_id[256];

    memset(uri, 'u', sizeof(uri));
    uri[sizeof(uri) - 1U] = '\0';
    memset(rule_id, '9', sizeof(rule_id));
    rule_id[sizeof(rule_id) - 1U] = '\0';
    assert(sizeof(contract.request_uri) < sizeof(uri));
    assert(sizeof(contract.rule_id) < sizeof(rule_id));
    assert(msconnector_transaction_contract_init(&contract, NULL, "tx", "common",
        "engine", MSCONNECTOR_TRANSACTION_MODE_SAFE, 1U) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    assert(msconnector_transaction_contract_record_request_metadata(&contract, "GET",
        "/index", "text/plain", 1U, 8U) == MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    assert(msconnector_transaction_contract_record_request_metadata(&contract, "POST",
        uri, NULL, 2U, 16U) == MSCONNECTOR_TRANSACTION_TRANSITION_INVALID);
    assert(strcmp(contract.request_method, "GET") == 0);
    assert(strcmp(contract.request_uri, "/index") == 0);
    assert(contract.request_header_count == 1U);
    assert(msconnector_transaction_contract_record_decision(&contract,
        MSCONNECTOR_TRANSACTION_DECISION_LOG_ONLY, "900", 2U) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    assert(msconnector_transaction_contract_record_decision(&contract,
        MSCONNECTOR_TRANSACTION_DECISION_LOG_ONLY, rule_id, 3U) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_INVALID);
    assert(strcmp(contract.rule_id, "900") == 0);
}

static msconnector_transaction_contract waiting_request(const char *connector,
    const char *host) {
    static const msconnector_transaction_profile profile = {
        .profile_id = 1U,
        .connector_id = "common",
        .host_adapter_id = "test",
        .direct_phase_mask = MSCONNECTOR_TRANSACTION_PHASE_MASK_P1 |
            MSCONNECTOR_TRANSACTION_PHASE_MASK_P2,
        .companion_phase_mask = MSCONNECTOR_TRANSACTION_PHASE_MASK_P3 |
            MSCONNECTOR_TRANSACTION_PHASE_MASK_P4
    };
    msconnector_transaction_contract contract;

    assert(msconnector_transaction_contract_init(&contract, &profile, "stream-1",
        connector, host, MSCONNECTOR_TRANSACTION_MODE_SAFE, 1U) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    for (size_t index = 0U; index < 2U; ++index) {
        assert(msconnector_transaction_contract_begin_phase(&contract, phases[index],
            2U) == MSCONNECTOR_TRANSACTION_TRANSITION_OK);
        assert(msconnector_transaction_contract_complete_phase(&contract,
            phases[index], 3U) == MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    }
    return contract;
}

static void registry_keeps_owners_apart(void) {
    static msconnector_transaction_correlation_registry registry;
    const msconnector_transaction_contract envoy = waiting_request("envoy", "h1");
    const msconnector_transaction_contract traefik = waiting_request("traefik", "h2");
    const msconnector_transaction_contract reused = waiting_request("envoy", "h1");
    msconnector_transaction_contract old;
    msconnector_transaction_contract current;

    msconnector_transaction_correlation_registry_init(&registry);
    assert(msconnector_transaction_correlation_register_request(&registry, &envoy,
        10U, 10U) == MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    assert(msconnector_transaction_correlation_register_request(&registry, &traefik,
        10U, 100U) == MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    assert(msconnector_transaction_correlation_claim_response(&registry, "stream-1",
        "envoy", "h1", 11U, &old) == MSCONNECTOR_TRANSACTION_TRANSITION_OK);

    /* A stranger learns no state and cannot expire the entry. */
    assert(msconnector_transaction_correlation_claim_response(&registry, "stream-1",
        "haproxy", "h3", 30U, &current) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_CORRELATION_MISMATCH);

    /* The host reuses the ID after the first entry expired. */
    assert(msconnector_transaction_correlation_register_request(&registry, &reused,
        30U, 50U) == MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    assert(msconnector_transaction_correlation_claim_response(&registry, "stream-1",
        "envoy", "h1", 31U, &current) == MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    assert(msconnector_transaction_contract_cancel(&old, 0, 32U) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    assert(msconnector_transaction_correlation_release(&registry, &old, 33U) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_CORRELATION_MISSING);
    assert(msconnector_transaction_contract_cancel(&current, 0, 34U) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK);
    assert(msconnector_transaction_correlation_release(&registry, &current, 35U) ==
        MSCONNECTOR_TRANSACTION_TRANSITION_OK);
}

typedef struct companion_reply {
    int socket_fd;
    unsigned char status_high;
    unsigned char status_low;
} companion_reply;

static void read_exact(int socket_fd, unsigned char *data, size_t size) {
    while (size > 0U) {
        const ssize_t count = read(socket_fd, data, size);

        assert(count > 0);
        data += count;
        size -= (size_t)count;
    }
}

/* Answer one COMMIT frame with a DENY decision and the given status. */
static void *answer_commit(void *opaque) {
    const companion_reply *reply = opaque;
    unsigned char frame[14];
    unsigned char result[24] = {'M', 'R', 'C', '1'};

    read_exact(reply->socket_fd, frame, sizeof(frame));
    assert(frame[12] == 1U && frame[13] == 0U);
    memcpy(result, frame, 5U);
    result[5] = 128U;
    result[11] = 12U;
    result[12] = frame[5];
    result[14] = MSCONNECTOR_DECISION_KIND_DENY;
    result[16] = reply->status_high;
    result[17] = reply->status_low;
    assert(write(reply->socket_fd, result, sizeof(result)) == (ssize_t)sizeof(result));
    return NULL;
}

static int commit_with_status(int headers_sent, int status) {
    msconnector_response_companion_client client;
    msconnector_response_companion_result result;
    msconnector_error error;
    companion_reply reply;
    pthread_t server;
    int sockets[2];
    int ok;

    assert(socketpair(AF_UNIX, SOCK_STREAM, 0, sockets) == 0);
    memset(&client, 0, sizeof(client));
    memset(&result, 0, sizeof(result));
    msconnector_error_init(&error);
    client.socket_fd = sockets[0];
    client.timeout_ms = 5000U;
    client.opened = 1;
    client.claimed = 1;
    client.response_headers = 1;
    reply = (companion_reply){sockets[1], (unsigned char)(status >> 8),
        (unsigned char)(status & 0xff)};
    if (headers_sent == 1) {
        assert(pthread_create(&server, NULL, answer_commit, &reply) == 0);
    }
    ok = msconnector_response_companion_client_commit(&client, headers_sent, 0,
        &result, &error);
    if (headers_sent == 1) {
        assert(pthread_join(server, NULL) == 0);
    } else {
        unsigned char byte;
        /* Nothing may reach the wire. */
        assert(recv(sockets[1], &byte, 1U, MSG_DONTWAIT) < 0);
    }
    msconnector_response_companion_result_destroy(&result);
    if (client.socket_fd == sockets[0]) {
        (void)close(sockets[0]);
    }
    (void)close(sockets[1]);
    return ok;
}

static void companion_client_checks_values(void) {
    msconnector_response_companion_client client;
    msconnector_response_companion_result result;
    msconnector_error error;

    assert(commit_with_status(-1, 403) == 0);
    assert(commit_with_status(0, 403) == 0);
    assert(commit_with_status(2, 403) == 0);
    assert(commit_with_status(1, 403) == 1);
    assert(commit_with_status(1, 200) == 0);

    memset(&client, 0, sizeof(client));
    memset(&result, 0, sizeof(result));
    msconnector_error_init(&error);
    assert(!msconnector_response_companion_client_claim(&client, "00", &result, &error));
    assert(error.code == MSCONNECTOR_ERROR_PHASE_SEQUENCE);
}

int main(void) {
    engine_outlives_its_transactions();
    engine_teardown_races_with_its_transactions();
    engine_checks_route_and_order();
    contradictory_decisions_do_not_pass();
    metadata_is_all_or_nothing();
    registry_keeps_owners_apart();
    companion_client_checks_values();
    printf("transaction lifetime and ordering: PASS\n");
    return 0;
}
