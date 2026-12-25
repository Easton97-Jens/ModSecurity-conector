/* SPDX-License-Identifier: Apache-2.0 */
/* Regression checks for the Common value contracts: decisions, interventions,
 * mappers, limits, log text, JSON events and the integrity chain. */

#ifdef NDEBUG
#error "The checks are asserts, so no build may disable them."
#endif
#include <assert.h>
#include <errno.h>
#include <limits.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "common/runtime/accept_retry.h"
#include "msconnector/config_parser.h"
#include "msconnector/decision.h"
#include "msconnector/directive_adapter.h"
#include "msconnector/dos_guard.h"
#include "msconnector/event_jsonl.h"
#include "msconnector/flow_guard.h"
#include "msconnector/generic_mapper.h"
#include "msconnector/headers.h"
#include "msconnector/integrity_event.h"
#include "msconnector/json_escape.h"
#include "msconnector/late_intervention.h"
#include "msconnector/limits.h"
#include "msconnector/log_sanitize.h"
#include "msconnector/memory.h"
#include "msconnector/request_helpers.h"
#include "msconnector/resource_limits.h"
#include "msconnector/rule_id.h"
#include "msconnector/rule_loader.h"
#include "msconnector/transaction_id.h"

#define HEADER(name, value) {name, sizeof(name) - 1U, value, sizeof(value) - 1U}

static void decisions_match_their_status(void) {
    msconnector_decision decision;
    msconnector_intervention intervention;

    assert(msconnector_intervention_redirect_status(301) == 301);
    assert(msconnector_intervention_redirect_status(308) == 308);
    for (int status = 299; status <= 400; ++status) {
        const int kept = (status >= 301 && status <= 303) || status == 307 ||
            status == 308;

        assert(msconnector_intervention_redirect_status(status) ==
            (kept ? status : 302));
    }

    msconnector_decision_set_redirect(&decision, 307, "/login", "900", "rule");
    assert(msconnector_decision_is_redirect(&decision) && decision.http_status == 307);
    /* An engine redirect without a target denies. A direct call is an error. */
    intervention = msconnector_intervention_make(1, 302, "", "redirect");
    assert(msconnector_decision_from_intervention(&decision, &intervention,
        MSCONNECTOR_PHASE_REQUEST_HEADERS, "900", "rule"));
    assert(msconnector_decision_is_deny(&decision) && decision.http_status >= 400);
    msconnector_decision_set_redirect(&decision, 302, "", "900", "rule");
    assert(!msconnector_decision_is_redirect(&decision) && decision.http_status == 500);
    msconnector_decision_set_redirect(&decision, 302, NULL, "900", "rule");
    assert(!msconnector_decision_is_redirect(&decision) && decision.disruptive == 1);
    msconnector_decision_set_redirect(NULL, 302, NULL, "900", "rule");

    msconnector_decision_set_error(&decision, 500, "failure");
    assert(decision.disruptive == 1 && msconnector_decision_is_disruptive(&decision));

    decision = msconnector_decision_block(200, "900", "rule");
    assert(msconnector_decision_is_deny(&decision) && decision.http_status >= 400);

    intervention = msconnector_intervention_make(1, 403, NULL, "deny");
    decision = msconnector_decision_make(MSCONNECTOR_STATUS_BLOCKED, intervention,
        "900", "rule");
    assert(msconnector_decision_is_deny(&decision));
}

static int map_request(const msconnector_header *headers, size_t count,
    const msconnector_request_mapper_contract *contract, msconnector_request *out) {
    msconnector_generic_request_source source;
    char error[96];

    memset(&source, 0, sizeof(source));
    source.method = "GET";
    source.uri = "/";
    source.client.address = "127.0.0.1";
    source.server.address = "127.0.0.1";
    source.headers = headers;
    source.header_count = count;
    return msconnector_generic_map_request(&source, contract, out, error,
        sizeof(error));
}

static void mappers_fail_closed(void) {
    static const msconnector_header good[] = {HEADER("Host", "example.test")};
    static const msconnector_header split[] = {HEADER("X-Token", "safe\0hidden")};
    static msconnector_header many[MSCONNECTOR_MAX_HEADER_COUNT + 1U];
    msconnector_request_mapper_contract contract;
    msconnector_request request;

    msconnector_request_mapper_contract_init(&contract);
    assert(contract.max_header_count == MSCONNECTOR_MAX_HEADER_COUNT);
    assert(map_request(good, 1U, &contract, &request) == 1);
    assert(request.header_count == 1U);

    /* A rejected request leaves the output as it was. */
    memset(&request, 0, sizeof(request));
    assert(map_request(split, 1U, &contract, &request) != 1);
    assert(request.method == NULL && request.headers == NULL);
    assert(request.header_count == 0U);
    assert(!msconnector_headers_are_nul_free(split, 1U));

    for (size_t index = 0U; index < sizeof(many) / sizeof(many[0]); ++index) {
        many[index] = good[0];
    }
    assert(map_request(many, MSCONNECTOR_MAX_HEADER_COUNT, &contract, &request) == 1);
    assert(map_request(many, MSCONNECTOR_MAX_HEADER_COUNT + 1U, &contract, &request) != 1);
    contract.max_header_count = 0U;
    assert(map_request(good, 1U, &contract, &request) != 1);
    assert(map_request(NULL, 0U, &contract, &request) == 1);

    memset(&request, 0, sizeof(request));
    request.method = "GET";
    request.uri = "/";
    request.headers = split;
    request.header_count = 1U;
    assert(!msconnector_request_validate(&request));
}

static void limits_and_guards(void) {
    char hostname[MSCONNECTOR_MAX_HOSTNAME_LENGTH + 2U];
    const msconnector_directive_adapter_entry *first;
    const msconnector_directive_adapter_entry *second;
    msconnector_resource_limits limits;
    msconnector_allocator allocator;
    msconnector_flow_guard guard;
    msconnector_request request;
    msconnector_error error;
    unsigned long sequence = 0UL;
    void *block = NULL;
    void *other = NULL;

    memset(hostname, 'a', sizeof(hostname));
    hostname[sizeof(hostname) - 1U] = '\0';
    memset(&request, 0, sizeof(request));
    request.hostname = hostname;
    msconnector_resource_limits_init(&limits);
    msconnector_error_init(&error);
    assert(!msconnector_dos_guard_check_request(&request, &limits, &error));
    assert(error.code == MSCONNECTOR_ERROR_HEADER_TOO_LARGE);
    hostname[MSCONNECTOR_MAX_HOSTNAME_LENGTH - 1U] = '\0';
    msconnector_error_init(&error);
    assert(msconnector_dos_guard_check_request(&request, &limits, &error));

    first = msconnector_directive_adapter_at(0U);
    second = msconnector_directive_adapter_at(1U);
    assert(first != NULL && second != NULL && first != second);
    assert(first->canonical_name != second->canonical_name && first->spec != second->spec);

    msconnector_flow_guard_init(&guard, "tx");
    guard.sequence = ULONG_MAX;
    assert(msconnector_flow_guard_next_sequence(&guard, &sequence) ==
        MSCONNECTOR_FLOW_GUARD_SEQUENCE_EXHAUSTED);

    msconnector_allocator_init(&allocator, 64U);
    assert(msconnector_alloc_checked(&allocator, 32U, &block));
    msconnector_free_checked(&allocator, &block, 48U);
    assert(block == NULL && !msconnector_allocator_within_limit(&allocator));
    assert(!msconnector_alloc_checked(&allocator, 1U, &other) && other == NULL);

    assert(msconnector_protocol_kind_parse("H2") == MSCONNECTOR_PROTOCOL_HTTP_2);
    assert(msconnector_protocol_kind_parse("http/1.1") == MSCONNECTOR_PROTOCOL_HTTP_1_1);
    assert(msconnector_protocol_kind_parse("HTTP/1.0") == MSCONNECTOR_PROTOCOL_UNKNOWN);
    assert(msconnector_validate_content_type_token("application/json"));
    assert(!msconnector_validate_content_type_token("text/h\xc3\xa4ml"));
}

static void rule_ids_come_from_the_engine(void) {
    static const int64_t ids[] = {901001, 942100};
    static const int64_t repeated[] = {942100, 942100};
    char out[32];

    assert(msconnector_rule_id_select_engine_id("[id \"942100\"] matched", ids, 2U,
        out, sizeof(out)) == 1);
    assert(strcmp(out, "942100") == 0);
    assert(msconnector_rule_id_select_engine_id("[id \"942100\"] [id \"901001\"]",
        ids, 2U, out, sizeof(out)) != 1);
    assert(out[0] == '\0');
    assert(msconnector_rule_id_select_engine_id("[id \"942100\"]", repeated, 2U,
        out, sizeof(out)) == 1);
    assert(msconnector_rule_id_select_engine_id("no record", ids, 2U, out,
        sizeof(out)) == 0);
}

static void log_text_stays_on_its_line(void) {
    static const struct { const char *input; const char *expected; } cases[] = {
        {"plain \xc3\x9f \xe2\x82\xac", "plain \xc3\x9f \xe2\x82\xac"},
        {"a\r\nb\x7f", "a  b "},
        {"\x9b[31m", " [31m"},
        {"x\xc2\x9by", "x  y"},
        {"x\xe2\x80\xaey", "x   y"},
        {"x\xe2\x80\xa8y", "x   y"},
        {"x\xe2\x81\xa6y", "x   y"},
        {"x\xd8\x9cy", "x  y"},
        {"latin \xe4", "latin \xe4"}
    };
    char out[64];
    int truncated;

    for (size_t index = 0U; index < sizeof(cases) / sizeof(cases[0]); ++index) {
        const size_t size = strlen(cases[index].input);

        assert(msconnector_sanitize_log_message(cases[index].input, size, out,
            sizeof(out), &truncated) == size);
        assert(!truncated && strcmp(out, cases[index].expected) == 0);
        assert(msconnector_header_sanitize_value_for_log(cases[index].input, size,
            out, sizeof(out), &truncated) == size);
        assert(strcmp(out, cases[index].expected) == 0);
    }
    assert(msconnector_sanitize_log_message("abcdef", 6U, out, 4U, &truncated) == 6U);
    assert(truncated && strcmp(out, "abc") == 0);
}

static void json_text_is_bounded(void) {
    char out[64];

    (void)msconnector_json_escape("a\x7f\xe2\x80\xa8\xe2\x80\xa9", out, sizeof(out));
    assert(strcmp(out, "a\\u007f\\u2028\\u2029") == 0);
    /* The byte 0xe4 is no character. It must not read like a valid U+00E4. */
    (void)msconnector_json_escape("\xe4|\xc3\xa4|\xc2\x9b", out, sizeof(out));
    assert(strcmp(out, "\\\\xe4|\xc3\xa4|\xc2\x9b") == 0);
    assert(msconnector_json_escaped_prefix_n("ab\"c", 4U, 3U) == 2U);
    assert(msconnector_json_escaped_prefix_n("ab\"c", 4U, 4U) == 3U);
    /* A valid character is kept or dropped as a whole. */
    assert(msconnector_json_escaped_prefix_n("ab\xe2\x82\xac", 5U, 4U) == 2U);
    assert(msconnector_json_escaped_prefix_n("ab\xe2\x82\xac", 5U, 5U) == 5U);
    assert(msconnector_json_escaped_prefix_n("ab\xe4", 3U, 6U) == 2U);
    assert(msconnector_json_escaped_prefix_n("ab\xe4", 3U, 7U) == 3U);
}

static void event_with_uri(msconnector_event *event, const char *uri) {
    msconnector_event_init(event);
    event->meta.connector = "common";
    event->meta.message_id = "MSCONN_EVENT_TEST";
    event->meta.event = "test_event";
    event->request.method = "GET";
    event->request.uri = uri;
}

static void long_uris_keep_their_event(void) {
    static const char marker[] = "?" MSCONNECTOR_EVENT_URI_REDACTION;
    static const char fill[] = {'a', '"', '\x01', '\xe4', '\x7f'};
    char uri[700];
    char bounded[MSCONNECTOR_EVENT_URI_SAFE_BUFFER_SIZE];
    char again[MSCONNECTOR_EVENT_URI_SAFE_BUFFER_SIZE];
    char line[2048];
    msconnector_event event;
    msconnector_event projected;
    int truncated;

    for (size_t index = 0U; index < sizeof(fill); ++index) {
        for (int with_query = 0; with_query < 2; ++with_query) {
            memset(uri, fill[index], sizeof(uri));
            uri[0] = '/';
            (void)snprintf(uri + 600U, sizeof(uri) - 600U, "%s",
                with_query ? "?token=secret" : "");
            event_with_uri(&event, uri);
            assert(msconnector_event_write_jsonl_line(&event, line, sizeof(line),
                &truncated));
            assert(truncated && strstr(line, "\"truncated\":true") != NULL);
            assert(strstr(line, "secret") == NULL);
            assert((strstr(line, marker) != NULL) == with_query);

            assert(msconnector_event_copy_with_bounded_uri(&event, &projected, bounded,
                sizeof(bounded)));
            assert(msconnector_json_escape(bounded, NULL, 0U) < sizeof(bounded));
            assert(projected.flags.redacted == with_query);
            /* The chain hashes exactly what the line shows. */
            assert(msconnector_integrity_event_hash(&event, 7U) ==
                msconnector_integrity_event_hash(&projected, 7U));
            event = projected;
            assert(msconnector_event_copy_with_bounded_uri(&event, &projected, again,
                sizeof(again)));
            assert(strcmp(bounded, again) == 0);
        }
    }

    /* Only the URI may be shortened. */
    event_with_uri(&event, "/");
    event.request.method = uri;
    assert(!msconnector_event_write_jsonl_line(&event, line, sizeof(line), &truncated));
    assert(truncated && line[0] == '\0');
}

static void line_limit_covers_the_written_line(void) {
    char message[200];
    char line[2048];
    char exact[2048];
    msconnector_event event;
    size_t size;
    int truncated;

    memset(message, 'm', sizeof(message));
    message[sizeof(message) - 1U] = '\0';
    event_with_uri(&event, "/");
    event.meta.message_id = MSCONN_EVENT_CLIENT_CANCEL;
    event.meta.message = message;
    assert(msconnector_event_write_jsonl_line(&event, line, sizeof(line), &truncated));
    assert(strstr(line, "\"status\":\"error\"") != NULL);
    assert(strstr(line, "\"level\":\"error\"") != NULL);
    assert(strstr(line, "\"event\":\"client_cancel\"") != NULL);
    size = strlen(line);
    assert(msconnector_event_write_jsonl_line(&event, exact, size + 1U, &truncated));
    assert(strcmp(line, exact) == 0);
    assert(!msconnector_event_write_jsonl_line(&event, exact, size, &truncated));
    assert(truncated && exact[0] == '\0');
}

static void chain_hashes_flags_as_booleans(void) {
    msconnector_event event;
    uint64_t expected;

    event_with_uri(&event, "/");
    event.flags.headers_sent = 1;
    event.protocol.connection_reused = 1;
    expected = msconnector_integrity_event_hash(&event, 0U);
    event.flags.headers_sent = -1;
    event.protocol.connection_reused = 2;
    assert(msconnector_integrity_event_hash(&event, 0U) == expected);
    event.flags.headers_sent = 0;
    assert(msconnector_integrity_event_hash(&event, 0U) != expected);
}

/* A backend that fails and reports an error only when `userdata` is set. */
static int reject_rules(void *userdata, void *rules_set, const char *rules,
    msconnector_error *error) {
    (void)rules_set;
    (void)rules;
    if (userdata != NULL) {
        msconnector_error_set(error, MSCONNECTOR_ERROR_RULE_PARSE_FAILED,
            "backend message", "backend");
    }
    return 0;
}

static void failed_rule_loads_report_an_error(void) {
    msconnector_rule_loader_backend backend = {NULL, reject_rules, reject_rules, NULL};
    msconnector_rule_loader loader;
    msconnector_error error;
    int reports = 1;

    msconnector_rule_loader_init(&loader, NULL, &backend);
    /* A stale error of an earlier call does not hide the failure. */
    msconnector_error_set(&error, MSCONNECTOR_ERROR_IO, "stale", "earlier");
    assert(!msconnector_rule_loader_add_inline(&loader, "SecRuleEngine On", &error));
    assert(error.code == MSCONNECTOR_ERROR_RULE_LOAD_FAILED);
    msconnector_error_init(&error);
    assert(!msconnector_rule_loader_add_file(&loader, "/rules.conf", &error));
    assert(error.code == MSCONNECTOR_ERROR_RULE_LOAD_FAILED);
    assert(!msconnector_rule_loader_add_file(&loader, "/rules.conf", NULL));

    backend.userdata = &reports;
    msconnector_rule_loader_init(&loader, NULL, &backend);
    assert(!msconnector_rule_loader_add_inline(&loader, "SecRuleEngine On", &error));
    assert(error.code == MSCONNECTOR_ERROR_RULE_PARSE_FAILED);
    assert(strcmp(error.message, "backend message") == 0);
}

static void request_ids_are_safe_in_file_names(void) {
    static const char *const kept[] = {"no-crs-tx-0001", "a.b_c-1",
        "Root=1-67891233-abcdef", "tenant:42", "ab+cd=="};
    static const char *const replaced[] = {"a/b", "../../x", "a b", "a\"b",
        "a\\b", "a%b", "a;b", "", " a", "a\n"};
    msconnector_transaction_id_context context;
    msconnector_transaction_id_result result;
    msconnector_config config;
    msconnector_request request;
    msconnector_header header;
    msconnector_error error;

    memset(&context, 0, sizeof(context));
    memset(&request, 0, sizeof(request));
    memset(&header, 0, sizeof(header));
    header.name = "x-request-id";
    header.name_size = strlen(header.name);
    request.headers = &header;
    request.header_count = 1U;
    context.request = &request;
    context.header_name = "x-request-id";
    context.fallback_id = "generated-1";
    for (size_t index = 0U; index < sizeof(kept) / sizeof(kept[0]); ++index) {
        header.value = kept[index];
        header.value_size = strlen(kept[index]);
        assert(msconnector_transaction_id_resolve(&context, &result, &error));
        assert(result.source == MSCONNECTOR_TRANSACTION_ID_SOURCE_HEADER);
        assert(strcmp(result.value, kept[index]) == 0);
    }
    for (size_t index = 0U; index < sizeof(replaced) / sizeof(replaced[0]); ++index) {
        header.value = replaced[index];
        header.value_size = strlen(replaced[index]);
        assert(msconnector_transaction_id_resolve(&context, &result, &error));
        assert(result.source == MSCONNECTOR_TRANSACTION_ID_SOURCE_FALLBACK);
        assert(strcmp(result.value, "generated-1") == 0);
        context.host_request_id = replaced[index];
        assert(msconnector_transaction_id_resolve(&context, &result, &error));
        assert(result.source == MSCONNECTOR_TRANSACTION_ID_SOURCE_FALLBACK);
        context.host_request_id = NULL;
    }
    /* The operator owns a configured ID, so an invalid one stays an error. */
    memset(&config, 0, sizeof(config));
    context.config = &config;
    config.transaction_id = "a\nb";
    assert(!msconnector_transaction_id_resolve(&context, &result, &error));
}

static void accept_errors_are_classified(void) {
    unsigned int count = 0U;

    assert(msconnector_accept_error_is_shortage(EMFILE));
    assert(msconnector_accept_error_is_shortage(ENFILE));
    assert(!msconnector_accept_error_is_shortage(ECONNABORTED));
    assert(msconnector_accept_error_is_transient(EMFILE));
    assert(msconnector_accept_error_is_transient(ECONNABORTED));
    assert(msconnector_accept_error_is_transient(EINTR));
    assert(!msconnector_accept_error_is_transient(EBADF));
    assert(!msconnector_accept_error_is_transient(EINVAL));
    assert(msconnector_accept_shortage_should_log(&count));
    for (int index = 1; index < 50; ++index) {
        assert(!msconnector_accept_shortage_should_log(&count));
    }
    assert(msconnector_accept_shortage_should_log(&count));
}

int main(void) {
    decisions_match_their_status();
    mappers_fail_closed();
    limits_and_guards();
    rule_ids_come_from_the_engine();
    log_text_stays_on_its_line();
    json_text_is_bounded();
    long_uris_keep_their_event();
    line_limit_covers_the_written_line();
    chain_hashes_flags_as_booleans();
    failed_rule_loads_report_an_error();
    request_ids_are_safe_in_file_names();
    accept_errors_are_classified();
    printf("common value contracts: PASS\n");
    return 0;
}
