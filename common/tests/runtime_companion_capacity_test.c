/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Common Runtime response companion capacity test (review item B5).
 *
 * Usage: runtime_companion_capacity_test <private-work-directory>
 *
 * Fills one registry to its pending limit and to its total limit through the
 * public Runtime API and checks that each rejected handoff increments exactly
 * one rejection counter, keeps the live entries and writes one bounded
 * diagnostic line to stderr. The work directory receives the runtime
 * configuration, the rules file, the event log and the captured stderr; the
 * caller owns and removes it.
 */
#define _POSIX_C_SOURCE 200809L

#include "common/runtime/msconnector_runtime.h"

#include <errno.h>
#include <fcntl.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define PATH_SIZE 4096U
#define TTL_MS UINT64_C(60000)

#define REQUIRE(condition) do { if (!(condition)) { \
    (void)fprintf(stderr, "%s:%d: requirement failed: %s\n", \
        __FILE__, __LINE__, #condition); \
    exit(1); } } while (0)

/* Formats into a char array; an output error or truncation fails the test. */
#define REQUIRE_FORMAT(buffer, ...) do { \
    int written_ = snprintf((buffer), sizeof(buffer), __VA_ARGS__); \
    REQUIRE(written_ > 0 && (size_t)written_ < sizeof(buffer)); } while (0)

/* A test-local profile keeps this Common test independent of connector code:
 * P1 and P2 run in the host thread, P3 and P4 require the companion. */
static const msconnector_transaction_profile capacity_profile = {
    9002U, "common-companion-capacity", "common", "common-companion-capacity",
    MSCONNECTOR_TRANSACTION_PHASE_MASK_P1 | MSCONNECTOR_TRANSACTION_PHASE_MASK_P2,
    MSCONNECTOR_TRANSACTION_PHASE_MASK_P3 | MSCONNECTOR_TRANSACTION_PHASE_MASK_P4,
    0, 1
};

static void write_file(const char *path, const char *text) {
    FILE *file = fopen(path, "w");

    REQUIRE(file != NULL);
    REQUIRE(fputs(text, file) != EOF);
    REQUIRE(fclose(file) == 0);
}

static void read_file(const char *path, char *contents, size_t capacity) {
    FILE *file = fopen(path, "r");
    size_t size;

    REQUIRE(file != NULL);
    size = fread(contents, 1U, capacity - 1U, file);
    REQUIRE(ferror(file) == 0);
    REQUIRE(fclose(file) == 0);
    contents[size] = '\0';
}

static msconnector_runtime *create_runtime(const char *directory) {
    char config_path[PATH_SIZE];
    char rules_path[PATH_SIZE];
    char event_path[PATH_SIZE];
    char config[3 * PATH_SIZE];
    char error[512];
    msconnector_runtime *runtime = NULL;

    REQUIRE_FORMAT(config_path, "%s/runtime.conf", directory);
    REQUIRE_FORMAT(rules_path, "%s/rules.conf", directory);
    REQUIRE_FORMAT(event_path, "%s/events.jsonl", directory);
    write_file(rules_path, "SecRuleEngine DetectionOnly\n");
    REQUIRE_FORMAT(config,
        "enabled=on\n"
        "rules_file=%s\n"
        "transaction_id_header=x-request-id\n"
        "request_body_mode=none\n"
        "response_body_mode=none\n"
        "phase4_mode=safe\n"
        "default_block_status=403\n"
        "default_error_status=500\n"
        "max_header_count=32\n"
        "max_header_name_size=128\n"
        "max_header_value_size=512\n"
        "max_total_header_bytes=4096\n"
        "max_event_json_bytes=16384\n"
        "event_path=%s\n", rules_path, event_path);
    write_file(config_path, config);
    if (!msconnector_runtime_create("common", config_path, &runtime, error, sizeof(error))) {
        (void)fprintf(stderr, "runtime create: %s\n", error);
        exit(1);
    }
    REQUIRE(msconnector_runtime_set_transaction_profile(runtime, &capacity_profile));
    return runtime;
}

static msconnector_runtime_transaction *begin(msconnector_runtime *runtime, const char *id) {
    msconnector_runtime_transaction *transaction = NULL;
    msconnector_request request;
    msconnector_decision decision;
    msconnector_error error;

    memset(&request, 0, sizeof(request));
    request.method = "GET";
    request.uri = "/companion-capacity";
    request.http_version = "HTTP/1.1";
    request.client.address = "127.0.0.1";
    request.client.port = 12345;
    request.server.address = "127.0.0.1";
    request.server.port = 8080;
    msconnector_error_init(&error);
    msconnector_decision_init(&decision);
    REQUIRE(msconnector_runtime_transaction_begin(runtime, &request, id, &transaction,
        &decision, &error));
    REQUIRE(transaction != NULL);
    REQUIRE(decision.kind == MSCONNECTOR_DECISION_KIND_ALLOW);
    return transaction;
}

static void hand_off(msconnector_runtime *runtime,
    msconnector_runtime_response_companion_registry *registry, const char *id,
    char handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE]) {
    msconnector_runtime_transaction *transaction = begin(runtime, id);
    msconnector_error error;

    msconnector_error_init(&error);
    REQUIRE(msconnector_runtime_response_companion_handoff_with_handle(registry,
        transaction, TTL_MS, handle, &error));
}

/* A rejected handoff leaves the transaction with the caller and the live
 * entries untouched. */
static void hand_off_rejected(msconnector_runtime *runtime,
    msconnector_runtime_response_companion_registry *registry, const char *id) {
    msconnector_runtime_transaction *transaction = begin(runtime, id);
    msconnector_error error;
    char handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE];

    msconnector_error_init(&error);
    REQUIRE(!msconnector_runtime_response_companion_handoff_with_handle(registry,
        transaction, TTL_MS, handle, &error));
    REQUIRE(error.code == MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE);
    REQUIRE(msconnector_runtime_transaction_cancel(transaction, 0, &error));
    msconnector_runtime_transaction_destroy(&transaction);
}

static void expect_stats(msconnector_runtime_response_companion_registry *registry,
    size_t pending, size_t occupied, uint64_t pending_rejections,
    uint64_t total_rejections) {
    msconnector_runtime_response_companion_stats stats;

    REQUIRE(msconnector_runtime_response_companion_registry_stats(registry, &stats));
    REQUIRE(stats.pending_capacity == MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY);
    REQUIRE(stats.total_capacity == MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY);
    REQUIRE(stats.pending == pending);
    REQUIRE(stats.occupied == occupied);
    REQUIRE(stats.pending_limit_rejections == pending_rejections);
    REQUIRE(stats.total_limit_rejections == total_rejections);
}

static void fill_and_claim(msconnector_runtime *runtime,
    msconnector_runtime_response_companion_registry *registry, const char *prefix,
    msconnector_runtime_response_companion_session *sessions, size_t count) {
    char handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE];
    char id[64];
    msconnector_error error;

    for (size_t index = 0U; index < count; ++index) {
        REQUIRE_FORMAT(id, "%s-%zu", prefix, index);
        hand_off(runtime, registry, id, handle);
        memset(&sessions[index], 0, sizeof(sessions[index]));
        msconnector_error_init(&error);
        REQUIRE(msconnector_runtime_response_companion_claim_handle(registry, handle,
            &sessions[index], &error));
    }
}

/* Runs one rejected handoff with stderr redirected to `path`. */
static void hand_off_rejected_capturing_stderr(msconnector_runtime *runtime,
    msconnector_runtime_response_companion_registry *registry, const char *id,
    const char *path) {
    int capture_fd;
    int saved_fd;

    capture_fd = open(path, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
    REQUIRE(capture_fd >= 0);
    REQUIRE(fflush(stderr) == 0);
    saved_fd = dup(STDERR_FILENO);
    REQUIRE(saved_fd >= 0);
    REQUIRE(dup2(capture_fd, STDERR_FILENO) == STDERR_FILENO);
    REQUIRE(close(capture_fd) == 0);
    hand_off_rejected(runtime, registry, id);
    REQUIRE(fflush(stderr) == 0);
    REQUIRE(dup2(saved_fd, STDERR_FILENO) == STDERR_FILENO);
    REQUIRE(close(saved_fd) == 0);
}

int main(int argc, char **argv) {
    msconnector_runtime_response_companion_registry registry;
    static msconnector_runtime_response_companion_session
        sessions[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY];
    msconnector_runtime *runtime;
    msconnector_error error;
    char handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE];
    char id[64];
    char stderr_path[PATH_SIZE];
    char captured[4096];
    char expected[512];
    const size_t pending_capacity = MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY;
    const size_t total_capacity = MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY;

    if (argc != 2 || argv[1][0] != '/') {
        (void)fprintf(stderr, "usage: %s <absolute-private-work-directory>\n", argv[0]);
        return 2;
    }
    REQUIRE(total_capacity > pending_capacity);
    runtime = create_runtime(argv[1]);
    msconnector_runtime_response_companion_registry_init(&registry);
    REQUIRE(!msconnector_runtime_response_companion_registry_stats(NULL, NULL));
    expect_stats(&registry, 0U, 0U, 0U, 0U);

    /* Pending limit: unclaimed handoffs fill their reservation first. */
    for (size_t index = 0U; index < pending_capacity; ++index) {
        REQUIRE_FORMAT(id, "pending-%zu", index);
        hand_off(runtime, &registry, id, handle);
    }
    expect_stats(&registry, pending_capacity, pending_capacity, 0U, 0U);
    REQUIRE_FORMAT(stderr_path, "%s/stderr.log", argv[1]);
    hand_off_rejected_capturing_stderr(runtime, &registry, "pending-overflow", stderr_path);
    expect_stats(&registry, pending_capacity, pending_capacity, 1U, 0U);

    /* The first rejection of a registry is never rate-limited; the line
     * carries counts only, no transaction identifier or handle. */
    read_file(stderr_path, captured, sizeof(captured));
    REQUIRE_FORMAT(expected,
        "msconnector warning: response companion capacity exhausted: "
        "limit=pending pending=%zu/%zu occupied=%zu/%zu "
        "pending_limit_rejections=1 total_limit_rejections=0 suppressed=0\n",
        pending_capacity, pending_capacity, pending_capacity, total_capacity);
    REQUIRE(strcmp(captured, expected) == 0);

    /* Expiry reclaims every pending entry; the counters are cumulative. */
    REQUIRE(msconnector_runtime_response_companion_expire(&registry, UINT64_MAX) ==
        pending_capacity);
    expect_stats(&registry, 0U, 0U, 1U, 0U);

    /* Total limit: claimed sessions release their pending reservation but
     * keep a live entry, so the registry fills with no pending handoff. */
    fill_and_claim(runtime, &registry, "claimed-a", sessions, pending_capacity);
    expect_stats(&registry, 0U, pending_capacity, 1U, 0U);
    fill_and_claim(runtime, &registry, "claimed-b", &sessions[pending_capacity],
        total_capacity - pending_capacity);
    expect_stats(&registry, 0U, total_capacity, 1U, 0U);
    hand_off_rejected(runtime, &registry, "total-overflow");
    expect_stats(&registry, 0U, total_capacity, 1U, 1U);

    for (size_t index = 0U; index < total_capacity; ++index) {
        msconnector_error_init(&error);
        REQUIRE(msconnector_runtime_response_companion_session_cancel(&sessions[index], 0,
            &error));
    }
    expect_stats(&registry, 0U, 0U, 1U, 1U);
    msconnector_error_init(&error);
    REQUIRE(msconnector_runtime_response_companion_registry_shutdown(&registry, &error));
    msconnector_runtime_destroy(&runtime);
    (void)printf("runtime companion capacity: PASS (pending=%zu total=%zu)\n",
        pending_capacity, total_capacity);
    return 0;
}
