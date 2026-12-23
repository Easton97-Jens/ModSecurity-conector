/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Common Runtime response companion capacity test (review item B5).
 *
 * Usage: runtime_companion_capacity_test <private-work-directory>
 *
 * Fills registries to their pending and total limits through the public
 * Runtime API and checks that each rejected handoff increments exactly one
 * rejection counter, keeps the live entries and writes one bounded diagnostic
 * line to stderr. It covers the default limits, limits selected with
 * msconnector_runtime_response_companion_registry_configure() including the
 * compiled maximum, and the runtime keys response_companion_pending_limit,
 * response_companion_total_limit and response_companion_ttl. The work
 * directory receives the runtime configurations, the rules file, the event log
 * and the captured stderr; the caller owns and removes it.
 */
#define _POSIX_C_SOURCE 200809L

#include "common/runtime/msconnector_runtime.h"

#include <errno.h>
#include <inttypes.h>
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

static void write_bytes(const char *path, const char *bytes, size_t size) {
    FILE *file = fopen(path, "wb");

    REQUIRE(file != NULL);
    REQUIRE(fwrite(bytes, 1U, size, file) == size);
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

/* Writes a runtime configuration with `extra` appended and creates the
 * runtime; returns 0 with the parser message in `error` when it is rejected. */
static int try_create_runtime(const char *directory, const char *extra,
    msconnector_runtime **runtime, char *error, size_t error_size) {
    char config_path[PATH_SIZE];
    char rules_path[PATH_SIZE];
    char event_path[PATH_SIZE];
    char config[3 * PATH_SIZE];

    *runtime = NULL;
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
        "event_path=%s\n%s", rules_path, event_path, extra);
    write_file(config_path, config);
    if (!msconnector_runtime_create("common", config_path, runtime, error, error_size)) {
        return 0;
    }
    REQUIRE(msconnector_runtime_set_transaction_profile(*runtime, &capacity_profile));
    return 1;
}

static msconnector_runtime *create_runtime(const char *directory, const char *extra) {
    char error[512];
    msconnector_runtime *runtime = NULL;

    if (!try_create_runtime(directory, extra, &runtime, error, sizeof(error))) {
        (void)fprintf(stderr, "runtime create: %s\n", error);
        exit(1);
    }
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

/* A request body with request_body_mode=none fails after the native
 * transaction started. The decision must not point into that transaction. */
static void failed_begin_returns_its_own_decision(msconnector_runtime *runtime) {
    msconnector_runtime_transaction *transaction = NULL;
    msconnector_request request;
    msconnector_decision decision;
    msconnector_error error;

    memset(&request, 0, sizeof(request));
    request.method = "POST";
    request.uri = "/begin-failure";
    request.http_version = "HTTP/1.1";
    request.client.address = "127.0.0.1";
    request.client.port = 12345;
    request.server.address = "127.0.0.1";
    request.server.port = 8080;
    request.body.data = (const unsigned char *)"x";
    request.body.size = 1U;
    msconnector_decision_init(&decision);
    REQUIRE(!msconnector_runtime_transaction_begin(runtime, &request,
        "begin-failure", &transaction, &decision, &error));
    REQUIRE(transaction == NULL);
    REQUIRE(error.code == MSCONNECTOR_ERROR_UNSUPPORTED_PHASE);
    REQUIRE(decision.kind == MSCONNECTOR_DECISION_KIND_ERROR);
    REQUIRE(strcmp(decision.reason, "transaction begin failed") == 0);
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
    REQUIRE(stats.pending_capacity == registry->pending_limit);
    REQUIRE(stats.total_capacity == registry->total_limit);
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

/* Compares the captured line with the counts and limits in `state`. */
static void expect_warning(const char *path, const char *limit,
    const msconnector_runtime_response_companion_stats *state) {
    char captured[4096];
    char expected[512];

    read_file(path, captured, sizeof(captured));
    REQUIRE_FORMAT(expected,
        "msconnector warning: response companion capacity exhausted: "
        "limit=%s pending=%zu/%zu occupied=%zu/%zu "
        "pending_limit_rejections=%" PRIu64 " total_limit_rejections=%" PRIu64
        " suppressed=0\n", limit, state->pending, state->pending_capacity,
        state->occupied, state->total_capacity, state->pending_limit_rejections,
        state->total_limit_rejections);
    REQUIRE(strcmp(captured, expected) == 0);
}

static void cancel_sessions(msconnector_runtime_response_companion_session *sessions,
    size_t count) {
    msconnector_error error;

    for (size_t index = 0U; index < count; ++index) {
        msconnector_error_init(&error);
        REQUIRE(msconnector_runtime_response_companion_session_cancel(&sessions[index], 0,
            &error));
    }
}

/* Fills `registry` to its pending limit, then to its total limit, and checks
 * each rejection. `tag` keeps transaction IDs and capture files distinct. */
static void fill_to_limits(msconnector_runtime *runtime,
    msconnector_runtime_response_companion_registry *registry,
    msconnector_runtime_response_companion_session *sessions,
    const char *directory, const char *tag) {
    const size_t pending_capacity = registry->pending_limit;
    const size_t total_capacity = registry->total_limit;
    char handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE];
    char id[64];
    char prefix[64];
    char stderr_path[PATH_SIZE];

    expect_stats(registry, 0U, 0U, 0U, 0U);

    /* Pending limit: unclaimed handoffs fill their reservation first. */
    for (size_t index = 0U; index < pending_capacity; ++index) {
        REQUIRE_FORMAT(id, "%s-pending-%zu", tag, index);
        hand_off(runtime, registry, id, handle);
    }
    expect_stats(registry, pending_capacity, pending_capacity, 0U, 0U);
    REQUIRE_FORMAT(stderr_path, "%s/%s-stderr.log", directory, tag);
    REQUIRE_FORMAT(id, "%s-pending-overflow", tag);
    hand_off_rejected_capturing_stderr(runtime, registry, id, stderr_path);
    expect_stats(registry, pending_capacity, pending_capacity, 1U, 0U);

    /* The first rejection of a registry is never rate-limited; the line
     * carries counts and limits only, no transaction identifier or handle. */
    {
        const msconnector_runtime_response_companion_stats expected = {
            .pending_capacity = pending_capacity,
            .total_capacity = total_capacity,
            .pending = pending_capacity,
            .occupied = pending_capacity,
            .pending_limit_rejections = 1U,
            .total_limit_rejections = 0U,
        };
        expect_warning(stderr_path, "pending", &expected);
    }

    /* Expiry reclaims every pending entry; the counters are cumulative. */
    REQUIRE(msconnector_runtime_response_companion_expire(registry, UINT64_MAX) ==
        pending_capacity);
    expect_stats(registry, 0U, 0U, 1U, 0U);

    /* Total limit: claimed sessions release their pending reservation but
     * keep a live entry, so the registry fills with no pending handoff. */
    REQUIRE_FORMAT(prefix, "%s-claimed-a", tag);
    fill_and_claim(runtime, registry, prefix, sessions, pending_capacity);
    expect_stats(registry, 0U, pending_capacity, 1U, 0U);
    REQUIRE_FORMAT(prefix, "%s-claimed-b", tag);
    fill_and_claim(runtime, registry, prefix, &sessions[pending_capacity],
        total_capacity - pending_capacity);
    expect_stats(registry, 0U, total_capacity, 1U, 0U);
    /* Captured but not compared: whether this line is rate-limited depends
     * on the time since the first rejection. */
    REQUIRE_FORMAT(stderr_path, "%s/%s-total-stderr.log", directory, tag);
    REQUIRE_FORMAT(id, "%s-total-overflow", tag);
    hand_off_rejected_capturing_stderr(runtime, registry, id, stderr_path);
    expect_stats(registry, 0U, total_capacity, 1U, 1U);

    cancel_sessions(sessions, total_capacity);
    expect_stats(registry, 0U, 0U, 1U, 1U);
}

static void expect_configure_rejected(
    msconnector_runtime_response_companion_registry *registry,
    size_t pending_limit, size_t total_limit, msconnector_error_code code) {
    msconnector_error error;
    const size_t previous_pending = registry->pending_limit;
    const size_t previous_total = registry->total_limit;

    REQUIRE(!msconnector_runtime_response_companion_registry_configure(registry,
        pending_limit, total_limit, &error));
    REQUIRE(error.code == code);
    REQUIRE(registry->pending_limit == previous_pending);
    REQUIRE(registry->total_limit == previous_total);
}

/* configure() accepts 1 <= pending <= total <= maximum on an empty registry
 * only and leaves the limits unchanged otherwise. */
static void check_configure_rules(msconnector_runtime *runtime,
    msconnector_runtime_response_companion_registry *registry) {
    const size_t maximum = MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY;
    char handle[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_HANDLE_SIZE];
    msconnector_error error;

    msconnector_runtime_response_companion_registry_init(registry);
    REQUIRE(registry->pending_limit == MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY);
    REQUIRE(registry->total_limit == MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY);
    REQUIRE(!msconnector_runtime_response_companion_registry_configure(NULL, 1U, 1U,
        &error));
    REQUIRE(error.code == MSCONNECTOR_ERROR_INVALID_CONFIG);
    expect_configure_rejected(registry, 0U, 1U, MSCONNECTOR_ERROR_INVALID_CONFIG);
    expect_configure_rejected(registry, 3U, 2U, MSCONNECTOR_ERROR_INVALID_CONFIG);
    expect_configure_rejected(registry, 1U, maximum + 1U, MSCONNECTOR_ERROR_INVALID_CONFIG);
    REQUIRE(msconnector_runtime_response_companion_registry_configure(registry, 1U, 1U,
        &error));
    REQUIRE(msconnector_runtime_response_companion_registry_configure(registry, maximum,
        maximum, &error));
    REQUIRE(msconnector_runtime_response_companion_registry_configure(registry, 2U, 4U,
        &error));

    /* An occupied registry keeps its limits. */
    hand_off(runtime, registry, "configure-occupied", handle);
    expect_configure_rejected(registry, 1U, 2U, MSCONNECTOR_ERROR_PHASE_SEQUENCE);
    REQUIRE(msconnector_runtime_response_companion_expire(registry, UINT64_MAX) == 1U);
    REQUIRE(msconnector_runtime_response_companion_registry_configure(registry, 1U, 2U,
        &error));

    /* A registry that is shutting down accepts no new limits. */
    msconnector_error_init(&error);
    REQUIRE(msconnector_runtime_response_companion_registry_shutdown(registry, &error));
    expect_configure_rejected(registry, 1U, 1U, MSCONNECTOR_ERROR_RUNTIME_UNAVAILABLE);
}

static void expect_runtime_rejected(const char *directory, const char *extra,
    const char *message) {
    msconnector_runtime *runtime = NULL;
    char error[512];

    REQUIRE(!try_create_runtime(directory, extra, &runtime, error, sizeof(error)));
    REQUIRE(runtime == NULL);
    if (strstr(error, message) == NULL) {
        (void)fprintf(stderr, "unexpected runtime error for %s: %s\n", extra, error);
        exit(1);
    }
}

/* A snapshot describes the already created Runtime, even after the source
 * file is replaced. Neither caller edits nor failed creation yield stale
 * values from an earlier successful snapshot. */
static void check_runtime_config_snapshot(const char *directory) {
    msconnector_runtime *runtime = create_runtime(directory, "");
    msconnector_runtime_config_snapshot observed;
    msconnector_runtime_config_snapshot again;
    msconnector_runtime_config_snapshot zero;
    char config_path[PATH_SIZE];
    char error[512];

    memset(&zero, 0, sizeof(zero));
    REQUIRE(msconnector_runtime_config_snapshot_get(runtime, &observed));
    REQUIRE(observed.schema_version == 1U);
    REQUIRE(observed.enabled == 1);
    REQUIRE(observed.use_error_log == msconnector_runtime_error_log_enabled(runtime));
    REQUIRE(observed.phase4_mode == MSCONNECTOR_PHASE4_MODE_SAFE);
    REQUIRE(observed.request_body_mode == MSCONNECTOR_BODY_MODE_NONE);
    REQUIRE(observed.response_body_mode == MSCONNECTOR_BODY_MODE_NONE);
    REQUIRE(observed.default_block_status == 403);
    REQUIRE(observed.default_error_status == 500);
    REQUIRE(observed.max_header_count == 32U);
    REQUIRE(observed.max_header_name_size == 128U);
    REQUIRE(observed.max_header_value_size == 512U);
    REQUIRE(observed.max_total_header_bytes == 4096U);
    REQUIRE(observed.max_event_json_bytes == 16384U);
    REQUIRE(observed.response_companion_pending_limit == 64U);
    REQUIRE(observed.response_companion_total_limit == 128U);
    REQUIRE(observed.response_companion_ttl_ms == UINT64_C(30000));
    REQUIRE_FORMAT(config_path, "%s/runtime.conf", directory);
    write_file(config_path, "this is no longer a valid runtime configuration\n");
    REQUIRE(msconnector_runtime_config_snapshot_get(runtime, &again));
    REQUIRE(memcmp(&observed, &again, sizeof(observed)) == 0);
    observed.max_header_count = 1U;
    REQUIRE(msconnector_runtime_config_snapshot_get(runtime, &again));
    REQUIRE(again.max_header_count == 32U);
    REQUIRE(!msconnector_runtime_config_snapshot_get(runtime, NULL));
    msconnector_runtime_destroy(&runtime);
    REQUIRE(!msconnector_runtime_config_snapshot_get(runtime, &again));
    REQUIRE(memcmp(&again, &zero, sizeof(again)) == 0);
    REQUIRE(!try_create_runtime(directory, "unknown_snapshot_key=on\n", &runtime,
        error, sizeof(error)));
    REQUIRE(runtime == NULL);
    memset(&again, 0x7f, sizeof(again));
    REQUIRE(!msconnector_runtime_config_snapshot_get(runtime, &again));
    REQUIRE(memcmp(&again, &zero, sizeof(again)) == 0);
}

/* The runtime keys select the limits and TTL within their bounds; the
 * defaults apply without them. */
/* A control character must not reach an error message that quotes the line,
 * and an embedded NUL must not hide the rest of a line. */
static void check_config_control_characters(const char *directory) {
    static const char nul_line[] = "enabled=on\n# text\0enabled=off\n";
    static const char nul_last_line[] = "enabled=on\0off";
    const char *const message = "contains a control character";
    msconnector_runtime *runtime;
    char path[PATH_SIZE];
    char error[512];

    expect_runtime_rejected(directory, "key\033[31m=1\n", message);
    expect_runtime_rejected(directory, "key\rforged=1\n", message);
    expect_runtime_rejected(directory, "key\177=1\n", message);
    REQUIRE_FORMAT(path, "%s/control.conf", directory);
    write_bytes(path, nul_line, sizeof(nul_line) - 1U);
    REQUIRE(!msconnector_runtime_create("common", path, &runtime, error, sizeof(error)));
    REQUIRE(strstr(error, "configuration line 2 contains a control character") != NULL);
    write_bytes(path, nul_last_line, sizeof(nul_last_line) - 1U);
    REQUIRE(!msconnector_runtime_create("common", path, &runtime, error, sizeof(error)));
    REQUIRE(strstr(error, "configuration line 1 contains a control character") != NULL);
    /* Tabs and both line endings stay valid, also without a final newline. */
    runtime = create_runtime(directory, "#\ttext\r\n\n\tuse_error_log = on\r\n# end");
    msconnector_runtime_destroy(&runtime);
}

static void check_runtime_keys(const char *directory) {
    msconnector_runtime *runtime;

    REQUIRE(msconnector_runtime_response_companion_pending_limit(NULL) ==
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY);
    REQUIRE(msconnector_runtime_response_companion_total_limit(NULL) ==
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY);
    REQUIRE(msconnector_runtime_response_companion_ttl_ms(NULL) ==
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_DEFAULT_TTL_MS);

    runtime = create_runtime(directory, "");
    REQUIRE(msconnector_runtime_response_companion_pending_limit(runtime) == 64U);
    REQUIRE(msconnector_runtime_response_companion_total_limit(runtime) == 128U);
    REQUIRE(msconnector_runtime_response_companion_ttl_ms(runtime) == UINT64_C(30000));
    msconnector_runtime_destroy(&runtime);

    runtime = create_runtime(directory,
        "response_companion_pending_limit=1024\n"
        "response_companion_total_limit=1024\n"
        "response_companion_ttl=600000\n");
    REQUIRE(msconnector_runtime_response_companion_pending_limit(runtime) == 1024U);
    REQUIRE(msconnector_runtime_response_companion_total_limit(runtime) == 1024U);
    REQUIRE(msconnector_runtime_response_companion_ttl_ms(runtime) == UINT64_C(600000));
    msconnector_runtime_destroy(&runtime);

    runtime = create_runtime(directory,
        "response_companion_total_limit=5\n"
        "response_companion_pending_limit=1\n"
        "response_companion_ttl=1000\n");
    REQUIRE(msconnector_runtime_response_companion_pending_limit(runtime) == 1U);
    REQUIRE(msconnector_runtime_response_companion_total_limit(runtime) == 5U);
    REQUIRE(msconnector_runtime_response_companion_ttl_ms(runtime) == UINT64_C(1000));
    msconnector_runtime_destroy(&runtime);

    expect_runtime_rejected(directory, "response_companion_pending_limit=0\n",
        "response_companion_pending_limit must be between 1 and 1024");
    expect_runtime_rejected(directory, "response_companion_pending_limit=x\n",
        "response_companion_pending_limit must be between 1 and 1024");
    expect_runtime_rejected(directory, "response_companion_total_limit=1025\n",
        "response_companion_total_limit must be between 1 and 1024");
    expect_runtime_rejected(directory, "response_companion_ttl=999\n",
        "response_companion_ttl must be between 1000 and 600000 milliseconds");
    expect_runtime_rejected(directory, "response_companion_ttl=600001\n",
        "response_companion_ttl must be between 1000 and 600000 milliseconds");
    /* Pending above the default total, in either key order. */
    expect_runtime_rejected(directory, "response_companion_pending_limit=129\n",
        "response_companion_pending_limit must not exceed response_companion_total_limit");
    expect_runtime_rejected(directory,
        "response_companion_total_limit=4\nresponse_companion_pending_limit=5\n",
        "response_companion_pending_limit must not exceed response_companion_total_limit");
}

int main(int argc, char **argv) {
    static msconnector_runtime_response_companion_registry registry;
    static msconnector_runtime_response_companion_session
        sessions[MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY];
    const size_t maximum = MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_MAX_CAPACITY;
    msconnector_runtime *runtime;
    msconnector_error error;

    if (argc != 2 || argv[1][0] != '/') {
        (void)fprintf(stderr, "usage: %s <absolute-private-work-directory>\n", argv[0]);
        return 2;
    }
    REQUIRE(MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY >
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY);
    REQUIRE(maximum >= MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY);
    runtime = create_runtime(argv[1], "");
    REQUIRE(!msconnector_runtime_response_companion_registry_stats(NULL, NULL));
    failed_begin_returns_its_own_decision(runtime);

    /* Default limits. */
    msconnector_runtime_response_companion_registry_init(&registry);
    fill_to_limits(runtime, &registry, sessions, argv[1], "default");
    msconnector_error_init(&error);
    REQUIRE(msconnector_runtime_response_companion_registry_shutdown(&registry, &error));

    /* Small configured limits. */
    msconnector_runtime_response_companion_registry_init(&registry);
    REQUIRE(msconnector_runtime_response_companion_registry_configure(&registry, 3U, 5U,
        &error));
    fill_to_limits(runtime, &registry, sessions, argv[1], "small");
    REQUIRE(msconnector_runtime_response_companion_registry_shutdown(&registry, &error));

    /* The compiled maximum fills the whole storage; the sanitizer build
     * reports any access past it. */
    msconnector_runtime_response_companion_registry_init(&registry);
    REQUIRE(msconnector_runtime_response_companion_registry_configure(&registry,
        maximum / 2U, maximum, &error));
    fill_to_limits(runtime, &registry, sessions, argv[1], "maximum");
    REQUIRE(msconnector_runtime_response_companion_registry_shutdown(&registry, &error));

    check_configure_rules(runtime, &registry);
    msconnector_runtime_destroy(&runtime);
    check_runtime_config_snapshot(argv[1]);
    check_runtime_keys(argv[1]);
    check_config_control_characters(argv[1]);
    (void)printf("runtime companion capacity: PASS (default pending=%u total=%u; "
        "configured 3/5 and %zu/%zu; runtime keys)\n",
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_CAPACITY,
        MSCONNECTOR_RUNTIME_RESPONSE_COMPANION_ACTIVE_CAPACITY, maximum / 2U, maximum);
    return 0;
}
