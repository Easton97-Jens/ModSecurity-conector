/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Common Runtime concurrency harness (review item B1).
 *
 * Usage: runtime_concurrency_bench <runtime.conf> <max-threads> <transactions-per-thread>
 *
 * For every thread count from 1 to <max-threads>, each thread runs the same
 * number of complete transactions through the real Common Runtime and
 * libModSecurity on one shared runtime, after one unmeasured single-thread
 * warm-up round. The mix is one allowed request with a
 * response body, one P1 URI block and one P2 body block. One JSON line per
 * thread count reports errors and throughput. The process exits non-zero when
 * any transaction deviates from its expected decision.
 *
 * Throughput depends on the machine and is reported, not asserted. Build it
 * with -fsanitize=thread to check the shared runtime for data races.
 */
#define _POSIX_C_SOURCE 200809L

#include "common/runtime/msconnector_runtime.h"

#include <errno.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define MAX_THREADS 64U

typedef enum request_kind {
    REQUEST_ALLOWED = 0,
    REQUEST_URI_BLOCKED = 1,
    REQUEST_BODY_BLOCKED = 2,
    REQUEST_KIND_COUNT = 3
} request_kind;

typedef struct worker {
    pthread_t thread;
    msconnector_runtime *runtime;
    unsigned transactions;
    unsigned errors;
} worker;

/* A test-local profile keeps this Common harness independent of connector
 * code: every phase runs directly in the calling host thread. */
static const msconnector_transaction_profile bench_profile = {
    9001U, "common-concurrency-bench", "common", "common-concurrency-bench",
    MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL, 0U, 1, 1
};

static double now_seconds(void) {
    struct timespec value;

    if (clock_gettime(CLOCK_MONOTONIC, &value) != 0) {
        perror("clock_gettime");
        exit(2);
    }
    return (double)value.tv_sec + (double)value.tv_nsec / 1e9;
}

static int finish_allowed_response(msconnector_runtime_transaction *transaction,
                                   msconnector_decision *decision,
                                   msconnector_error *error) {
    static const msconnector_header headers[] = {
        {"Content-Type", 12U, "text/plain", 10U},
        {"Content-Length", 14U, "11", 2U},
    };
    static const unsigned char body[] = "hello world";
    msconnector_response response;

    memset(&response, 0, sizeof(response));
    response.status = 200;
    response.http_version = "HTTP/1.1";
    response.headers = headers;
    response.header_count = sizeof(headers) / sizeof(headers[0]);
    if (!msconnector_runtime_transaction_process_response_headers(
            transaction, &response, decision, error) || decision->disruptive) {
        return 0;
    }
    if (!msconnector_runtime_transaction_append_response_body_chunk(
            transaction, body, sizeof(body) - 1U, error)) {
        return 0;
    }
    return msconnector_runtime_transaction_finish_response_body(
               transaction, decision, error) && !decision->disruptive;
}

static int run_transaction(msconnector_runtime *runtime, request_kind kind) {
    static const char allowed_body[] = "a=1&b=two";
    static const char blocked_body[] = "q=select+name+from+users";
    const char *body = kind == REQUEST_BODY_BLOCKED ? blocked_body : allowed_body;
    const size_t body_size = strlen(body);
    char content_length[16];
    msconnector_header headers[4];
    msconnector_request request;
    msconnector_runtime_transaction *transaction = NULL;
    msconnector_decision decision;
    msconnector_error error;
    int ok;

    (void)snprintf(content_length, sizeof(content_length), "%zu", body_size);
    headers[0] = (msconnector_header){"Host", 4U, "localhost", 9U};
    headers[1] = (msconnector_header){"User-Agent", 10U, "concurrency-bench", 17U};
    headers[2] = (msconnector_header){"Content-Type", 12U,
        "application/x-www-form-urlencoded", 33U};
    headers[3] = (msconnector_header){"Content-Length", 14U, content_length,
        strlen(content_length)};
    memset(&request, 0, sizeof(request));
    request.method = "POST";
    request.uri = kind == REQUEST_URI_BLOCKED ? "/blocked" : "/form?x=1";
    request.http_version = "HTTP/1.1";
    request.hostname = "localhost";
    request.client = (msconnector_endpoint){"127.0.0.1", 40000};
    request.server = (msconnector_endpoint){"127.0.0.1", 8080};
    request.headers = headers;
    request.header_count = sizeof(headers) / sizeof(headers[0]);
    msconnector_error_init(&error);
    msconnector_decision_init(&decision);

    ok = msconnector_runtime_transaction_begin_request_stream(
        runtime, &request, NULL, &transaction, &decision, &error);
    if (ok && kind == REQUEST_URI_BLOCKED) {
        ok = decision.disruptive && decision.http_status == 403;
    } else if (ok) {
        ok = !decision.disruptive &&
             msconnector_runtime_transaction_append_request_body_chunk(
                 transaction, (const unsigned char *)body, body_size, &error) &&
             msconnector_runtime_transaction_finish_request_body(
                 transaction, &decision, &error);
        if (ok && kind == REQUEST_BODY_BLOCKED) {
            ok = decision.disruptive && decision.http_status == 403;
        } else if (ok) {
            ok = !decision.disruptive &&
                 finish_allowed_response(transaction, &decision, &error);
        }
    }
    if (ok) {
        ok = msconnector_runtime_transaction_finish(transaction, &error);
    }
    if (!ok) {
        (void)fprintf(stderr, "transaction kind %d failed: %s\n", (int)kind,
            error.message != NULL && error.message[0] != '\0' ?
                error.message : "unexpected decision");
    }
    msconnector_runtime_transaction_destroy(&transaction);
    return ok;
}

static void *run_worker(void *argument) {
    worker *state = argument;

    for (unsigned index = 0U; index < state->transactions; ++index) {
        if (!run_transaction(state->runtime, (request_kind)(index % REQUEST_KIND_COUNT))) {
            ++state->errors;
        }
    }
    return NULL;
}

static unsigned parse_count(const char *text, unsigned maximum, const char *label) {
    char *end = NULL;
    unsigned long value;

    errno = 0;
    value = strtoul(text, &end, 10);
    if (errno != 0 || end == text || *end != '\0' || value == 0UL || value > maximum) {
        (void)fprintf(stderr, "invalid %s: %s (1..%u)\n", label, text, maximum);
        exit(2);
    }
    return (unsigned)value;
}

/* Run one measured round with `threads` workers; returns its error count and
 * stores the throughput in `rate`, or exits on a thread API failure. */
static unsigned run_round(msconnector_runtime *runtime, unsigned threads,
                          unsigned per_thread, double *rate) {
    worker workers[MAX_THREADS];
    unsigned errors = 0U;
    double started;
    double elapsed;

    memset(workers, 0, sizeof(workers));
    started = now_seconds();
    for (unsigned index = 0U; index < threads; ++index) {
        workers[index].runtime = runtime;
        workers[index].transactions = per_thread;
        if (pthread_create(&workers[index].thread, NULL, run_worker, &workers[index]) != 0) {
            (void)fprintf(stderr, "pthread_create failed\n");
            exit(2);
        }
    }
    for (unsigned index = 0U; index < threads; ++index) {
        if (pthread_join(workers[index].thread, NULL) != 0) {
            (void)fprintf(stderr, "pthread_join failed\n");
            exit(2);
        }
        errors += workers[index].errors;
    }
    elapsed = now_seconds() - started;
    *rate = elapsed > 0.0 ? (double)(threads * per_thread) / elapsed : 0.0;
    (void)printf("{\"threads\":%u,\"transactions\":%u,\"errors\":%u,"
        "\"seconds\":%.6f,\"transactions_per_second\":%.1f",
        threads, threads * per_thread, errors, elapsed, *rate);
    return errors;
}

static msconnector_runtime *create_runtime(const char *config_path) {
    msconnector_runtime *runtime = NULL;
    char error[512];

    if (!msconnector_runtime_create("common", config_path, &runtime, error, sizeof(error))) {
        (void)fprintf(stderr, "runtime create: %s\n", error);
        return NULL;
    }
    if (!msconnector_runtime_set_transaction_profile(runtime, &bench_profile)) {
        (void)fprintf(stderr, "runtime profile selection failed\n");
        msconnector_runtime_destroy(&runtime);
        return NULL;
    }
    return runtime;
}

int main(int argc, char **argv) {
    msconnector_runtime *runtime;
    worker warm_up;
    unsigned max_threads;
    unsigned per_thread;
    unsigned total_errors = 0U;
    double single_rate = 0.0;

    if (argc != 4) {
        (void)fprintf(stderr,
            "usage: %s <runtime.conf> <max-threads> <transactions-per-thread>\n", argv[0]);
        return 2;
    }
    max_threads = parse_count(argv[2], MAX_THREADS, "max-threads");
    per_thread = parse_count(argv[3], 1000000U, "transactions-per-thread");
    runtime = create_runtime(argv[1]);
    if (runtime == NULL) {
        return 2;
    }
    /* One unmeasured single-thread round warms rule, allocator and file
     * caches so that the one-thread baseline is not a cold start. */
    memset(&warm_up, 0, sizeof(warm_up));
    warm_up.runtime = runtime;
    warm_up.transactions = per_thread;
    (void)run_worker(&warm_up);
    total_errors += warm_up.errors;
    for (unsigned threads = 1U; threads <= max_threads; ++threads) {
        double rate = 0.0;

        total_errors += run_round(runtime, threads, per_thread, &rate);
        if (threads == 1U) {
            single_rate = rate;
        }
        (void)printf(",\"speedup\":%.2f}\n", single_rate > 0.0 ? rate / single_rate : 0.0);
        (void)fflush(stdout);
    }
    msconnector_runtime_destroy(&runtime);
    return total_errors == 0U ? 0 : 1;
}
