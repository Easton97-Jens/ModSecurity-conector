/* SPDX-License-Identifier: Apache-2.0 */
#include "msconnector/event.h"
#include "msconnector/http_status.h"
#include "msconnector/json_escape.h"
#include "msconnector/limits.h"
#include "msconnector/transaction_state.h"
#include <inttypes.h>
#include <stdio.h>
#include <string.h>

#define EVENT_TEXT_SIZE MSCONNECTOR_EVENT_URI_SAFE_BUFFER_SIZE
#define EVENT_TEXT_INPUT_SIZE MSCONNECTOR_MAX_JSON_FIELD_LENGTH
#define EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE 64U
#define EVENT_TRANSPORT_PROVENANCE_MAX_LENGTH \
    (EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE - 1U)
#define EVENT_JSON_TRUE "true"
#define EVENT_JSON_FALSE "false"

static const char *json_bool(int value) {
    return value ? EVENT_JSON_TRUE : EVENT_JSON_FALSE;
}


enum msconnector_event_json_text_index {
    EVENT_JSON_TIMESTAMP = 0,
    EVENT_JSON_LEVEL,
    EVENT_JSON_MESSAGE_ID,
    EVENT_JSON_MESSAGE,
    EVENT_JSON_EVENT_NAME,
    EVENT_JSON_CONNECTOR,
    EVENT_JSON_INTEGRATION_MODE,
    EVENT_JSON_RUN_ID,
    EVENT_JSON_TRANSPORT_CASE_ID,
    EVENT_JSON_TRANSACTION_ID,
    EVENT_JSON_PHASE,
    EVENT_JSON_STATUS,
    EVENT_JSON_ACTION,
    EVENT_JSON_REQUESTED_ACTION,
    EVENT_JSON_ACTUAL_ACTION,
    EVENT_JSON_TRANSPORT_RESULT,
    EVENT_JSON_REQUESTED_PROTOCOL,
    EVENT_JSON_DOWNSTREAM_PROTOCOL,
    EVENT_JSON_UPSTREAM_PROTOCOL,
    EVENT_JSON_NEGOTIATED_PROTOCOL,
    EVENT_JSON_TRANSPORT,
    EVENT_JSON_ALPN,
    EVENT_JSON_STREAM_ID,
    EVENT_JSON_CONNECTION_ID,
    EVENT_JSON_QUIC_VERSION,
    EVENT_JSON_STREAM_RESET_CODE,
    EVENT_JSON_HTTP_REASON_PHRASE,
    EVENT_JSON_HTTP_DEFAULT_MESSAGE,
    EVENT_JSON_RULE_ID,
    EVENT_JSON_REASON,
    EVENT_JSON_METHOD,
    EVENT_JSON_URI,
    EVENT_JSON_CLIENT_IP,
    EVENT_JSON_CONTENT_TYPE,
    EVENT_JSON_BODY_LIMIT_OUTCOME,
    EVENT_JSON_LATE_INTERVENTION_MODE,
    EVENT_JSON_TEXT_COUNT
};

enum msconnector_event_json_status_index {
    EVENT_JSON_HTTP_STATUS = 0,
    EVENT_JSON_ORIGINAL_HTTP_STATUS,
    EVENT_JSON_VISIBLE_HTTP_STATUS,
    EVENT_JSON_STATUS_COUNT
};

enum msconnector_event_json_flag_index {
    EVENT_JSON_LATE_INTERVENTION = 0,
    EVENT_JSON_RESPONSE_STARTED,
    EVENT_JSON_RESPONSE_COMMITTED,
    EVENT_JSON_HEADERS_SENT,
    EVENT_JSON_BODY_STARTED,
    EVENT_JSON_BODY_TRUNCATED,
    EVENT_JSON_CONNECTION_ABORTED,
    EVENT_JSON_CLIENT_DISCONNECTED,
    EVENT_JSON_UPSTREAM_DISCONNECTED,
    EVENT_JSON_CANCELLED,
    EVENT_JSON_EOS_SEEN,
    EVENT_JSON_REDACTED,
    EVENT_JSON_TRUNCATED,
    EVENT_JSON_CONNECTION_REUSED,
    EVENT_JSON_QUIC_CONNECTION_ID_PRESENT,
    EVENT_JSON_FALLBACK_USED,
    EVENT_JSON_STREAM_RESET,
    EVENT_JSON_FLAG_COUNT
};

enum msconnector_event_protocol_text_index {
    EVENT_PROTOCOL_REQUESTED_PROTOCOL = 0,
    EVENT_PROTOCOL_DOWNSTREAM_PROTOCOL,
    EVENT_PROTOCOL_UPSTREAM_PROTOCOL,
    EVENT_PROTOCOL_NEGOTIATED_PROTOCOL,
    EVENT_PROTOCOL_TRANSPORT,
    EVENT_PROTOCOL_ALPN,
    EVENT_PROTOCOL_STREAM_ID,
    EVENT_PROTOCOL_CONNECTION_ID,
    EVENT_PROTOCOL_QUIC_VERSION,
    EVENT_PROTOCOL_STREAM_RESET_CODE,
    EVENT_PROTOCOL_RESET_BY,
    EVENT_PROTOCOL_RESET_CODE,
    EVENT_PROTOCOL_TIMEOUT_STAGE,
    EVENT_PROTOCOL_WRITE_RESULT,
    EVENT_PROTOCOL_CLEANUP_REASON,
    EVENT_PROTOCOL_TEXT_COUNT
};

enum msconnector_event_protocol_flag_index {
    EVENT_PROTOCOL_CONNECTION_REUSED = 0,
    EVENT_PROTOCOL_QUIC_CONNECTION_ID_PRESENT,
    EVENT_PROTOCOL_FALLBACK_USED,
    EVENT_PROTOCOL_STREAM_RESET,
    EVENT_PROTOCOL_FLAG_COUNT
};

static const char *const event_protocol_text_names[EVENT_PROTOCOL_TEXT_COUNT] = {
    "requested_protocol",
    "downstream_protocol",
    "upstream_protocol",
    "negotiated_protocol",
    "transport",
    "alpn",
    "stream_id",
    "connection_id",
    "quic_version",
    "stream_reset_code",
    "reset_by",
    "reset_code",
    "timeout_stage",
    "write_result",
    "cleanup_reason"
};

static const char *const event_protocol_flag_names[EVENT_PROTOCOL_FLAG_COUNT] = {
    "connection_reused",
    "quic_connection_id_present",
    "fallback_used",
    "stream_reset"
};

typedef struct msconnector_event_json_parts {
    const char *text[EVENT_JSON_TEXT_COUNT];
    int statuses[EVENT_JSON_STATUS_COUNT];
    const char *flags[EVENT_JSON_FLAG_COUNT];
    const char *body_limit_outcome_json;
    const char *late_intervention_mode_json;
    const char *provenance_json;
    unsigned long sequence;
    uint64_t body_bytes_seen;
    uint64_t body_bytes_inspected;
    uint64_t previous_hash;
    uint64_t event_hash;
} msconnector_event_json_parts;

static int format_event_json(
    char *dst,
    size_t dst_size,
    const msconnector_event_json_parts *parts) {
    return snprintf(
        dst,
        dst_size,
        "{\"timestamp\":\"%s\",\"level\":\"%s\",\"message_id\":\"%s\",\"message\":\"%s\",\"event\":\"%s\",\"connector\":\"%s\",\"integration_mode\":\"%s\"%s,\"transaction_id\":\"%s\",\"phase\":\"%s\",\"status\":\"%s\",\"action\":\"%s\",\"requested_action\":\"%s\",\"actual_action\":\"%s\",\"http_status\":%d,\"original_http_status\":%d,\"visible_http_status\":%d,\"transport_result\":\"%s\",\"http_reason_phrase\":\"%s\",\"http_default_message\":\"%s\",\"rule_id\":\"%s\",\"reason\":\"%s\",\"method\":\"%s\",\"uri\":\"%s\",\"client_ip\":\"%s\",\"content_type\":\"%s\",\"body_bytes_seen\":%" PRIu64 ",\"body_bytes_inspected\":%" PRIu64 "%s,\"late_intervention\":%s%s,\"response_started\":%s,\"response_committed\":%s,\"headers_sent\":%s,\"body_started\":%s,\"body_truncated\":%s,\"connection_aborted\":%s,\"client_disconnected\":%s,\"upstream_disconnected\":%s,\"cancelled\":%s,\"eos_seen\":%s,\"redacted\":%s,\"truncated\":%s,\"sequence\":%lu,\"previous_event_hash\":%" PRIu64 ",\"event_hash\":%" PRIu64 "}",
        parts->text[EVENT_JSON_TIMESTAMP],
        parts->text[EVENT_JSON_LEVEL],
        parts->text[EVENT_JSON_MESSAGE_ID],
        parts->text[EVENT_JSON_MESSAGE],
        parts->text[EVENT_JSON_EVENT_NAME],
        parts->text[EVENT_JSON_CONNECTOR],
        parts->text[EVENT_JSON_INTEGRATION_MODE],
        parts->provenance_json,
        parts->text[EVENT_JSON_TRANSACTION_ID],
        parts->text[EVENT_JSON_PHASE],
        parts->text[EVENT_JSON_STATUS],
        parts->text[EVENT_JSON_ACTION],
        parts->text[EVENT_JSON_REQUESTED_ACTION],
        parts->text[EVENT_JSON_ACTUAL_ACTION],
        parts->statuses[EVENT_JSON_HTTP_STATUS],
        parts->statuses[EVENT_JSON_ORIGINAL_HTTP_STATUS],
        parts->statuses[EVENT_JSON_VISIBLE_HTTP_STATUS],
        parts->text[EVENT_JSON_TRANSPORT_RESULT],
        parts->text[EVENT_JSON_HTTP_REASON_PHRASE],
        parts->text[EVENT_JSON_HTTP_DEFAULT_MESSAGE],
        parts->text[EVENT_JSON_RULE_ID],
        parts->text[EVENT_JSON_REASON],
        parts->text[EVENT_JSON_METHOD],
        parts->text[EVENT_JSON_URI],
        parts->text[EVENT_JSON_CLIENT_IP],
        parts->text[EVENT_JSON_CONTENT_TYPE],
        parts->body_bytes_seen,
        parts->body_bytes_inspected,
        parts->body_limit_outcome_json,
        parts->flags[EVENT_JSON_LATE_INTERVENTION],
        parts->late_intervention_mode_json,
        parts->flags[EVENT_JSON_RESPONSE_STARTED],
        parts->flags[EVENT_JSON_RESPONSE_COMMITTED],
        parts->flags[EVENT_JSON_HEADERS_SENT],
        parts->flags[EVENT_JSON_BODY_STARTED],
        parts->flags[EVENT_JSON_BODY_TRUNCATED],
        parts->flags[EVENT_JSON_CONNECTION_ABORTED],
        parts->flags[EVENT_JSON_CLIENT_DISCONNECTED],
        parts->flags[EVENT_JSON_UPSTREAM_DISCONNECTED],
        parts->flags[EVENT_JSON_CANCELLED],
        parts->flags[EVENT_JSON_EOS_SEEN],
        parts->flags[EVENT_JSON_REDACTED],
        parts->flags[EVENT_JSON_TRUNCATED],
        parts->sequence,
        parts->previous_hash,
        parts->event_hash);
}


static size_t bounded_c_string_size(const char *src, size_t maximum) {
    size_t size = 0U;
    if (src == NULL) {
        return 0U;
    }
    while (size < maximum && src[size] != '\0') {
        ++size;
    }
    return size;
}

static void escape_field(const char *src, char *dst, size_t dst_size, int *truncated) {
    const size_t source_size = bounded_c_string_size(src, EVENT_TEXT_INPUT_SIZE);
    const size_t needed = msconnector_json_escape_n(
        src, source_size, dst, dst_size);
    if ((dst_size == 0 || needed >= dst_size) && truncated != 0) {
        *truncated = 1;
    }
    if (source_size == EVENT_TEXT_INPUT_SIZE && truncated != 0) {
        *truncated = 1;
    }
}

typedef struct msconnector_event_field_bound {
    const char *value;
    size_t destination_size;
} msconnector_event_field_bound;

static int event_field_is_lossless(const char *value, size_t destination_size) {
    const size_t source_size = bounded_c_string_size(value, EVENT_TEXT_INPUT_SIZE);
    const size_t escaped_size = msconnector_json_escape_n(value, source_size,
        NULL, 0U);

    /* The JSON escaper represents malformed bytes as \u00XX without loss. */
    return source_size < EVENT_TEXT_INPUT_SIZE && destination_size > 0U &&
        escaped_size < destination_size;
}

static int event_fields_are_lossless(const msconnector_event *event) {
    const msconnector_event_field_bound fields[] = {
        {event->meta.timestamp, EVENT_TEXT_SIZE},
        {event->meta.level, 32U},
        {event->meta.message_id, EVENT_TEXT_SIZE},
        {event->meta.message, EVENT_TEXT_SIZE},
        {event->meta.event, EVENT_TEXT_SIZE},
        {event->meta.connector, EVENT_TEXT_SIZE},
        {event->meta.integration_mode, EVENT_TEXT_SIZE},
        {event->meta.run_id, EVENT_TEXT_SIZE},
        {event->meta.transport_case_id, EVENT_TEXT_SIZE},
        {event->meta.transaction_id, EVENT_TEXT_SIZE},
        {event->decision.action, 64U},
        {event->decision.requested_action, 64U},
        {event->decision.actual_action, 64U},
        {event->http.transport_result, 64U},
        {event->protocol.requested_protocol, 32U},
        {event->protocol.downstream_protocol, 32U},
        {event->protocol.upstream_protocol, 32U},
        {event->protocol.negotiated_protocol, 32U},
        {event->protocol.transport, 32U},
        {event->protocol.alpn, 32U},
        {event->protocol.stream_id, EVENT_TEXT_SIZE},
        {event->protocol.connection_id, EVENT_TEXT_SIZE},
        {event->protocol.quic_version, 64U},
        {event->protocol.stream_reset_code, EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE},
        {event->protocol.reset_by, EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE},
        {event->protocol.reset_code, EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE},
        {event->http.http_reason_phrase, EVENT_TEXT_SIZE},
        {event->http.http_default_message, EVENT_TEXT_SIZE},
        {event->decision.rule_id, EVENT_TEXT_SIZE},
        {event->decision.reason, EVENT_TEXT_SIZE},
        {event->request.method, 64U},
        {event->request.client_ip, 64U},
        {event->body.content_type, EVENT_TEXT_SIZE},
        {event->body.limit_outcome, EVENT_TEXT_SIZE},
        {event->flags.late_intervention_mode, 32U},
        {event->flags.timeout_stage, EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE},
        {event->flags.write_result, EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE},
        {event->flags.cleanup_reason, EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE}
    };

    for (size_t index = 0U; index < sizeof(fields) / sizeof(fields[0]); ++index) {
        if (!event_field_is_lossless(fields[index].value,
                fields[index].destination_size)) {
            return 0;
        }
    }
    return 1;
}

static int is_nonreversible_quic_connection_id(const char *value);
static int is_bounded_transport_value(const char *value);
static int is_bounded_transport_case_id(const char *value);
typedef struct msconnector_event_protocol_values {
    const char *text[EVENT_PROTOCOL_TEXT_COUNT];
    int flags[EVENT_PROTOCOL_FLAG_COUNT];
} msconnector_event_protocol_values;

typedef struct msconnector_safe_event_provenance {
    const char *run_id;
    const char *transport_case_id;
    msconnector_event_protocol_values protocol;
} msconnector_safe_event_provenance;

static void append_event_provenance(
    char *dst,
    size_t dst_size,
    const char *run_id,
    const char *transport_case_id,
    const char *const values[EVENT_PROTOCOL_TEXT_COUNT],
    const int flags[EVENT_PROTOCOL_FLAG_COUNT],
    int *was_truncated);

typedef struct msconnector_event_protocol_buffers {
    char *connection_id;
    const char *negotiated_protocol;
    const char *downstream_protocol;
    const char *transport;
    char *reset_by;
    char *reset_code;
    char *timeout_stage;
    char *write_result;
    char *cleanup_reason;
    int *was_truncated;
} msconnector_event_protocol_buffers;

static void sanitize_event_protocol_fields(
    const msconnector_event_protocol_buffers *buffers) {
    if ((strcmp(buffers->negotiated_protocol, "h3") == 0 ||
            strcmp(buffers->downstream_protocol, "h3") == 0 ||
            strcmp(buffers->transport, "quic_udp") == 0) &&
        buffers->connection_id[0] != '\0' &&
        !is_nonreversible_quic_connection_id(buffers->connection_id)) {
        buffers->connection_id[0] = '\0';
    }
    if (!is_bounded_transport_value(buffers->reset_by) ||
        !is_bounded_transport_value(buffers->reset_code) ||
        !is_bounded_transport_value(buffers->timeout_stage) ||
        !is_bounded_transport_value(buffers->write_result) ||
        !is_bounded_transport_value(buffers->cleanup_reason)) {
        buffers->reset_by[0] = '\0';
        buffers->reset_code[0] = '\0';
        buffers->timeout_stage[0] = '\0';
        buffers->write_result[0] = '\0';
        buffers->cleanup_reason[0] = '\0';
        *buffers->was_truncated = 1;
    }
}

int msconnector_event_is_serializable(const msconnector_event *event) {
    return event != NULL && event_fields_are_lossless(event) &&
        msconnector_event_transport_provenance_is_valid(event) &&
        (event->meta.transport_case_id == NULL ||
            event->meta.transport_case_id[0] == '\0' ||
            is_bounded_transport_case_id(event->meta.transport_case_id));
}

static void append_safe_event_provenance(
    char *provenance_json,
    size_t provenance_size,
    const msconnector_safe_event_provenance *input,
    int *was_truncated) {
    msconnector_event_protocol_values safe_protocol = input->protocol;
    const char *safe_connection_id = safe_protocol.text[
        EVENT_PROTOCOL_CONNECTION_ID];
    const char *safe_reset_by = safe_protocol.text[EVENT_PROTOCOL_RESET_BY];
    const char *safe_reset_code = safe_protocol.text[EVENT_PROTOCOL_RESET_CODE];
    const char *safe_timeout_stage = safe_protocol.text[
        EVENT_PROTOCOL_TIMEOUT_STAGE];
    const char *safe_write_result = safe_protocol.text[
        EVENT_PROTOCOL_WRITE_RESULT];
    const char *safe_cleanup_reason = safe_protocol.text[
        EVENT_PROTOCOL_CLEANUP_REASON];

    if ((strcmp(safe_protocol.text[EVENT_PROTOCOL_NEGOTIATED_PROTOCOL], "h3") == 0 ||
            strcmp(safe_protocol.text[EVENT_PROTOCOL_DOWNSTREAM_PROTOCOL], "h3") == 0 ||
            strcmp(safe_protocol.text[EVENT_PROTOCOL_TRANSPORT], "quic_udp") == 0) &&
        !is_nonreversible_quic_connection_id(safe_connection_id)) {
        safe_connection_id = NULL;
    }
    if (!is_bounded_transport_value(safe_reset_by)) {
        safe_reset_by = NULL;
    }
    if (!is_bounded_transport_value(safe_reset_code)) {
        safe_reset_code = NULL;
    }
    if (!is_bounded_transport_value(safe_timeout_stage)) {
        safe_timeout_stage = NULL;
    }
    if (!is_bounded_transport_value(safe_write_result)) {
        safe_write_result = NULL;
    }
    if (!is_bounded_transport_value(safe_cleanup_reason)) {
        safe_cleanup_reason = NULL;
    }
    safe_protocol.text[EVENT_PROTOCOL_CONNECTION_ID] = safe_connection_id;
    safe_protocol.text[EVENT_PROTOCOL_RESET_BY] = safe_reset_by;
    safe_protocol.text[EVENT_PROTOCOL_RESET_CODE] = safe_reset_code;
    safe_protocol.text[EVENT_PROTOCOL_TIMEOUT_STAGE] = safe_timeout_stage;
    safe_protocol.text[EVENT_PROTOCOL_WRITE_RESULT] = safe_write_result;
    safe_protocol.text[EVENT_PROTOCOL_CLEANUP_REASON] = safe_cleanup_reason;

    append_event_provenance(provenance_json, provenance_size,
        input->run_id, input->transport_case_id, safe_protocol.text,
        safe_protocol.flags, was_truncated);
}

static int event_uri_query_is_redacted(
    const char *uri,
    size_t *input_size,
    size_t *query_offset) {
    size_t size;

    if (input_size != NULL) {
        *input_size = 0U;
    }
    if (query_offset != NULL) {
        *query_offset = 0U;
    }
    if (uri == NULL) {
        return 0;
    }
    size = bounded_c_string_size(uri, EVENT_TEXT_INPUT_SIZE);
    if (input_size != NULL) {
        *input_size = size;
    }
    for (size_t index = 0U; index < size; ++index) {
        if (uri[index] == '?' &&
            (index + 1U < size || size == EVENT_TEXT_INPUT_SIZE)) {
            if (query_offset != NULL) {
                *query_offset = index;
            }
            return 1;
        }
    }
    return 0;
}

int msconnector_event_uri_query_redacted(const char *uri) {
    return event_uri_query_is_redacted(uri, NULL, NULL);
}

int msconnector_event_uri_redact_query_ex(
        const char *uri,
        char *dst,
        size_t dst_size,
        int *truncated) {
    static const char replacement[] = MSCONNECTOR_EVENT_URI_REDACTION;
    size_t input_size;
    size_t query_offset;
    size_t safe_length;
    size_t copied;
    int redacted;

    if (truncated != NULL) {
        *truncated = 0;
    }
    if (dst != NULL && dst_size > 0U) {
        dst[0] = '\0';
    }
    redacted = event_uri_query_is_redacted(uri, &input_size, &query_offset);
    if (uri == NULL) {
        return 0;
    }
    safe_length = redacted
        ? query_offset + 1U + sizeof(replacement) - 1U
        : input_size;
    if (dst == NULL || dst_size == 0U) {
        if ((safe_length > 0U || input_size == EVENT_TEXT_INPUT_SIZE) &&
                truncated != NULL) {
            *truncated = 1;
        }
        return redacted;
    }
    copied = safe_length < dst_size ? safe_length : dst_size - 1U;
    if (redacted) {
        const size_t prefix_length = query_offset + 1U;
        const size_t prefix_copied = prefix_length < copied
            ? prefix_length : copied;
        memmove(dst, uri, prefix_copied);
        if (prefix_copied < copied) {
            memcpy(dst + prefix_copied, replacement, copied - prefix_copied);
        }
    } else {
        memmove(dst, uri, copied);
    }
    dst[copied] = '\0';
    if ((safe_length >= dst_size ||
            (!redacted && input_size == EVENT_TEXT_INPUT_SIZE)) &&
            truncated != NULL) {
        *truncated = 1;
    }
    return redacted;
}

int msconnector_event_uri_redact_query(const char *uri, char *dst, size_t dst_size) {
    return msconnector_event_uri_redact_query_ex(uri, dst, dst_size, NULL);
}

int msconnector_event_uri_bound(
    const char *uri,
    char *dst,
    size_t dst_size,
    int *truncated) {
    static const char marker[] = "?" MSCONNECTOR_EVENT_URI_REDACTION;
    size_t input_size;
    size_t query_offset;
    size_t path_size;
    size_t available;
    size_t kept;
    int redacted;

    if (truncated != NULL) {
        *truncated = 0;
    }
    if (dst == NULL || dst_size < MSCONNECTOR_EVENT_URI_SAFE_BUFFER_SIZE) {
        if (dst != NULL && dst_size > 0U) {
            dst[0] = '\0';
        }
        if (truncated != NULL) {
            *truncated = 1;
        }
        return 0;
    }
    if (uri == NULL) {
        dst[0] = '\0';
        return 0;
    }
    redacted = event_uri_query_is_redacted(uri, &input_size, &query_offset);
    path_size = redacted ? query_offset : input_size;
    available = dst_size - 1U - (redacted ? sizeof(marker) - 1U : 0U);
    kept = msconnector_json_escaped_prefix_n(uri, path_size, available);
    memmove(dst, uri, kept);
    if (redacted) {
        memcpy(dst + kept, marker, sizeof(marker));
    } else {
        dst[kept] = '\0';
    }
    if (truncated != NULL && (kept < path_size ||
            (!redacted && input_size == EVENT_TEXT_INPUT_SIZE))) {
        *truncated = 1;
    }
    return redacted;
}

int msconnector_event_copy_with_bounded_uri(
    const msconnector_event *source,
    msconnector_event *projected,
    char *uri,
    size_t uri_size) {
    int truncated = 0;
    int redacted;

    if (source == NULL || projected == NULL || uri == NULL ||
        uri_size < MSCONNECTOR_EVENT_URI_SAFE_BUFFER_SIZE) {
        return 0;
    }
    *projected = *source;
    redacted = msconnector_event_uri_bound(source->request.uri, uri, uri_size,
        &truncated);
    projected->request.uri = uri;
    projected->flags.redacted = source->flags.redacted != 0 || redacted != 0;
    projected->flags.truncated = source->flags.truncated != 0 || truncated != 0;
    return 1;
}

static int event_redacted_for_serialization(
    const msconnector_event *event,
    int uri_redacted) {
    return event != NULL && (event->flags.redacted != 0 || uri_redacted != 0);
}

/* Callers supply bounded JSON-escaped text produced by escape_field(). */
static int append_escaped_protocol_string(
    char *dst,
    size_t dst_size,
    size_t *offset,
    const char *name,
    const char *value) {
    int written;
    if (dst == NULL || offset == NULL || name == NULL || value == NULL || value[0] == '\0') {
        return 1;
    }
    if (*offset >= dst_size) {
        return 0;
    }
    written = snprintf(dst + *offset, dst_size - *offset,
        ",\"%s\":\"%s\"", name, value);
    if (written < 0 || (size_t)written >= dst_size - *offset) {
        /* Never leave a partial member behind the last complete one. */
        dst[*offset] = '\0';
        return 0;
    }
    *offset += (size_t)written;
    return 1;
}

static int append_protocol_bool(
    char *dst,
    size_t dst_size,
    size_t *offset,
    const char *name,
    int value) {
    int written;
    if (dst == NULL || offset == NULL || name == NULL || *offset >= dst_size) {
        return 0;
    }
    written = snprintf(dst + *offset, dst_size - *offset, ",\"%s\":%s", name, json_bool(value));
    if (written < 0 || (size_t)written >= dst_size - *offset) {
        dst[*offset] = '\0';
        return 0;
    }
    *offset += (size_t)written;
    return 1;
}

static int protocol_metadata_present(
    const char *const values[EVENT_PROTOCOL_TEXT_COUNT],
    const int flags[EVENT_PROTOCOL_FLAG_COUNT]) {
    size_t index;

    for (index = 0U; index < EVENT_PROTOCOL_TEXT_COUNT; ++index) {
        if (values[index] != NULL && values[index][0] != '\0') {
            return 1;
        }
    }
    for (index = 0U; index < EVENT_PROTOCOL_FLAG_COUNT; ++index) {
        if (flags[index] != 0) {
            return 1;
        }
    }
    return 0;
}

static int append_protocol_metadata(
    char *dst,
    size_t dst_size,
    size_t *offset,
    const char *const values[EVENT_PROTOCOL_TEXT_COUNT],
    const int flags[EVENT_PROTOCOL_FLAG_COUNT]) {
    size_t index;

    for (index = 0U; index < EVENT_PROTOCOL_TEXT_COUNT; ++index) {
        if (!append_escaped_protocol_string(dst, dst_size, offset,
                event_protocol_text_names[index], values[index])) {
            return 0;
        }
    }
    for (index = 0U; index < EVENT_PROTOCOL_FLAG_COUNT; ++index) {
        if (!append_protocol_bool(dst, dst_size, offset,
                event_protocol_flag_names[index], flags[index])) {
            return 0;
        }
    }
    return 1;
}

static void append_event_provenance(
    char *dst,
    size_t dst_size,
    const char *run_id,
    const char *transport_case_id,
    const char *const values[EVENT_PROTOCOL_TEXT_COUNT],
    const int flags[EVENT_PROTOCOL_FLAG_COUNT],
    int *was_truncated) {
    size_t offset = 0U;

    dst[0] = '\0';
    if (!append_escaped_protocol_string(dst, dst_size, &offset,
            "run_id", run_id)) {
        *was_truncated = 1;
    }
    if (!append_escaped_protocol_string(dst, dst_size, &offset,
            "transport_case_id", transport_case_id)) {
        *was_truncated = 1;
    }
    if (!protocol_metadata_present(values, flags)) {
        return;
    }
    if (!append_protocol_metadata(dst, dst_size, &offset, values, flags)) {
        *was_truncated = 1;
        dst[0] = '\0';
    }
}

static void format_optional_json_field(
    char *destination,
    size_t destination_size,
    const char *field_name,
    const char *field_value,
    int *truncated) {
    int written;

    destination[0] = '\0';
    if (field_value[0] == '\0') {
        return;
    }
    written = snprintf(destination, destination_size,
        ",\"%s\":\"%s\"", field_name, field_value);
    if (written < 0 || (size_t)written >= destination_size) {
        destination[0] = '\0';
        *truncated = 1;
    }
}

static int is_nonreversible_quic_connection_id(const char *value) {
    size_t length;
    if (value == NULL || strncmp(value, "sha256:", 7U) != 0) {
        return 0;
    }
    length = strlen(value + 7U);
    if (length < 16U || length > 64U) {
        return 0;
    }
    for (size_t index = 7U; value[index] != '\0'; ++index) {
        if (!((value[index] >= '0' && value[index] <= '9') ||
                (value[index] >= 'a' && value[index] <= 'f'))) {
            return 0;
        }
    }
    return 1;
}

static int is_bounded_transport_token(
    const char *value,
    int allow_empty,
    size_t maximum_length) {
    size_t length = 0U;
    if (value == NULL || value[0] == '\0') {
        return allow_empty != 0;
    }
    while (value[length] != '\0') {
        char character;
        if (length >= maximum_length) {
            return 0;
        }
        character = value[length];
        if (!((character >= 'a' && character <= 'z') ||
                (character >= 'A' && character <= 'Z') ||
                (character >= '0' && character <= '9') ||
                character == ':' || character == '.' || character == '_' ||
                character == '-')) {
            return 0;
        }
        ++length;
    }
    return 1;
}

static int is_bounded_transport_case_id(const char *value) {
    return is_bounded_transport_token(value, 0, 128U);
}

static int is_bounded_transport_value(const char *value) {
    return is_bounded_transport_token(value, 1,
        EVENT_TRANSPORT_PROVENANCE_MAX_LENGTH);
}

int msconnector_event_transport_case_id_is_valid(const char *value) {
    return is_bounded_transport_case_id(value);
}

const char *msconnector_event_safe_connection_id(const msconnector_event *event) {
    const char *value = event == NULL ? NULL : event->protocol.connection_id;

    if (value == NULL) {
        return NULL;
    }
    if ((event->protocol.negotiated_protocol != NULL &&
            strcmp(event->protocol.negotiated_protocol, "h3") == 0) ||
        (event->protocol.downstream_protocol != NULL &&
            strcmp(event->protocol.downstream_protocol, "h3") == 0) ||
        (event->protocol.transport != NULL &&
            strcmp(event->protocol.transport, "quic_udp") == 0)) {
        return is_nonreversible_quic_connection_id(value) ? value : NULL;
    }
    return value;
}

int msconnector_event_transport_provenance_is_valid(const msconnector_event *event) {
    return event != NULL &&
        is_bounded_transport_value(event->protocol.stream_reset_code) &&
        is_bounded_transport_value(event->protocol.reset_by) &&
        is_bounded_transport_value(event->protocol.reset_code) &&
        is_bounded_transport_value(event->flags.timeout_stage) &&
        is_bounded_transport_value(event->flags.write_result) &&
        is_bounded_transport_value(event->flags.cleanup_reason);
}

const char *msconnector_event_default_message(const char *message_id) {
    if (message_id == 0) {
        return "";
    }
    if (strcmp(message_id, MSCONN_EVENT_REQUEST_BLOCKED) == 0) {
        return "Request blocked by ModSecurity rule.";
    }
    if (strcmp(message_id, MSCONN_EVENT_RESPONSE_BLOCKED) == 0) {
        return "Response blocked by ModSecurity rule.";
    }
    if (strcmp(message_id, MSCONN_EVENT_BODY_LIMIT) == 0) {
        return "Body inspection limit exceeded.";
    }
    if (strcmp(message_id, MSCONN_EVENT_PHASE4_LATE_INTERVENTION) == 0) {
        return "Phase 4 intervention occurred after response output started.";
    }
    if (strcmp(message_id, MSCONN_EVENT_PHASE4_HARD_ABORT_AFTER_200) == 0) {
        return "Response already started with HTTP 200; Phase 4 requested a block; connection was aborted.";
    }
    if (strcmp(message_id, MSCONN_EVENT_UNSUPPORTED_CAPABILITY) == 0) {
        return "Requested capability is not implemented.";
    }
    if (strcmp(message_id, MSCONN_EVENT_INTERNAL_ERROR) == 0) {
        return "Internal connector error.";
    }
    if (strcmp(message_id, MSCONN_EVENT_CONFIG_ERROR) == 0) {
        return "Connector configuration error.";
    }
    if (strcmp(message_id, MSCONN_EVENT_RULE_PARSE_ERROR) == 0) {
        return "ModSecurity rule parsing failed.";
    }
    if (strcmp(message_id, MSCONN_EVENT_ENGINE_TIMEOUT) == 0) {
        return "ModSecurity engine processing timed out.";
    }
    if (strcmp(message_id, MSCONN_EVENT_ENGINE_UNAVAILABLE) == 0) {
        return "ModSecurity engine is unavailable.";
    }
    if (strcmp(message_id, MSCONN_EVENT_INVALID_ENGINE_RESPONSE) == 0) {
        return "ModSecurity produced an invalid decision.";
    }
    if (strcmp(message_id, MSCONN_EVENT_CONNECTOR_ERROR) == 0) {
        return "Connector processing failed.";
    }
    if (strcmp(message_id, MSCONN_EVENT_PROTOCOL_ERROR) == 0) {
        return "Connector protocol processing failed.";
    }
    if (strcmp(message_id, MSCONN_EVENT_CLIENT_CANCEL) == 0) {
        return "Client cancelled the transaction.";
    }
    if (strcmp(message_id, MSCONN_EVENT_UPSTREAM_DISCONNECT) == 0) {
        return "Upstream disconnected during the transaction.";
    }
    return "";
}

const char *msconnector_event_default_level(const char *message_id) {
    if (message_id == 0) {
        return "info";
    }
    if (strcmp(message_id, MSCONN_EVENT_PHASE4_HARD_ABORT_AFTER_200) == 0 ||
        strcmp(message_id, MSCONN_EVENT_INTERNAL_ERROR) == 0 ||
        strcmp(message_id, MSCONN_EVENT_CONFIG_ERROR) == 0 ||
        strcmp(message_id, MSCONN_EVENT_RULE_PARSE_ERROR) == 0 ||
        strcmp(message_id, MSCONN_EVENT_ENGINE_TIMEOUT) == 0 ||
        strcmp(message_id, MSCONN_EVENT_ENGINE_UNAVAILABLE) == 0 ||
        strcmp(message_id, MSCONN_EVENT_INVALID_ENGINE_RESPONSE) == 0 ||
        strcmp(message_id, MSCONN_EVENT_CONNECTOR_ERROR) == 0 ||
        strcmp(message_id, MSCONN_EVENT_PROTOCOL_ERROR) == 0 ||
        strcmp(message_id, MSCONN_EVENT_CLIENT_CANCEL) == 0 ||
        strcmp(message_id, MSCONN_EVENT_UPSTREAM_DISCONNECT) == 0) {
        /* Both transport losses are published with status `error`. */
        return "error";
    }
    if (strcmp(message_id, MSCONN_EVENT_REQUEST_BLOCKED) == 0 ||
        strcmp(message_id, MSCONN_EVENT_RESPONSE_BLOCKED) == 0 ||
        strcmp(message_id, MSCONN_EVENT_BODY_LIMIT) == 0 ||
        strcmp(message_id, MSCONN_EVENT_PHASE4_LATE_INTERVENTION) == 0 ||
        strcmp(message_id, MSCONN_EVENT_UNSUPPORTED_CAPABILITY) == 0) {
        return "warn";
    }
    return "info";
}

void msconnector_event_init(msconnector_event *event) {
    if (event == 0) {
        return;
    }

    event->meta.timestamp = 0;
    event->meta.level = "info";
    event->meta.message_id = 0;
    event->meta.message = 0;
    event->meta.event = 0;
    event->meta.connector = 0;
    event->meta.integration_mode = 0;
    event->meta.run_id = 0;
    event->meta.transport_case_id = 0;
    event->meta.transaction_id = 0;
    event->decision.phase = MSCONNECTOR_PHASE_CONNECTION;
    event->decision.status = MSCONNECTOR_STATUS_OK;
    event->decision.action = 0;
    event->decision.requested_action = 0;
    event->decision.actual_action = 0;
    event->http.http_status = 0;
    event->http.original_http_status = 0;
    event->http.visible_http_status = 0;
    event->http.transport_result = 0;
    event->http.http_reason_phrase = 0;
    event->http.http_default_message = 0;
    event->protocol.requested_protocol = 0;
    event->protocol.downstream_protocol = 0;
    event->protocol.upstream_protocol = 0;
    event->protocol.negotiated_protocol = 0;
    event->protocol.transport = 0;
    event->protocol.alpn = 0;
    event->protocol.stream_id = 0;
    event->protocol.connection_id = 0;
    event->protocol.quic_version = 0;
    event->protocol.stream_reset_code = 0;
    event->protocol.reset_by = 0;
    event->protocol.reset_code = 0;
    event->protocol.connection_reused = 0;
    event->protocol.quic_connection_id_present = 0;
    event->protocol.fallback_used = 0;
    event->protocol.stream_reset = 0;
    event->decision.rule_id = 0;
    event->decision.reason = 0;
    event->request.method = 0;
    event->request.uri = 0;
    event->request.client_ip = 0;
    event->flags.late_intervention = 0;
    event->flags.late_intervention_mode = 0;
    event->flags.response_started = 0;
    event->flags.response_committed = 0;
    event->flags.headers_sent = 0;
    event->flags.body_started = 0;
    event->flags.body_truncated = 0;
    event->flags.connection_aborted = 0;
    event->flags.client_disconnected = 0;
    event->flags.upstream_disconnected = 0;
    event->flags.cancelled = 0;
    event->flags.eos_seen = 0;
    event->flags.timeout_stage = 0;
    event->flags.write_result = 0;
    event->flags.cleanup_reason = 0;
    event->flags.redacted = 0;
    event->flags.truncated = 0;
    event->body.content_type = 0;
    event->body.limit_outcome = 0;
    event->body.bytes_seen = 0U;
    event->body.bytes_inspected = 0U;
    event->integrity.sequence = 0UL;
    event->integrity.previous_hash = 0U;
    event->integrity.event_hash = 0U;
}

const char *msconnector_event_status_name(const msconnector_event *event) {
    if (event == 0) {
        return msconnector_status_name(MSCONNECTOR_STATUS_ERROR);
    }

    return msconnector_status_name(event->decision.status);
}

static int initialize_event_json_output(
    const msconnector_event *event,
    char *dst,
    size_t dst_size,
    int *truncated) {
    if (truncated != 0) {
        *truncated = 0;
    }
    if (dst != 0 && dst_size > 0) {
        dst[0] = '\0';
    }
    if (event == 0 || dst == 0 || dst_size == 0) {
        return 0;
    }
    if (!msconnector_event_is_serializable(event)) {
        if (truncated != 0) {
            *truncated = 1;
        }
        return 0;
    }
    return 1;
}

static int write_event_json_parts(
    char *dst,
    size_t dst_size,
    msconnector_event_json_parts *parts,
    int was_truncated,
    int serialization_truncated,
    int *truncated) {
    const int required = format_event_json(0, 0, parts);
    int written;

    if (required < 0 || (size_t)required >= dst_size) {
        dst[0] = '\0';
        if (truncated != 0) {
            *truncated = 1;
        }
        return 0;
    }

    parts->flags[EVENT_JSON_TRUNCATED] = json_bool(was_truncated);
    written = format_event_json(dst, dst_size, parts);
    if (written < 0 || (size_t)written >= dst_size) {
        dst[0] = '\0';
        if (truncated != 0) {
            *truncated = 1;
        }
        return 0;
    }
    if (truncated != 0) {
        *truncated = was_truncated;
    }
    /* Authenticated source truncation remains valid evidence; only loss
     * introduced while serializing makes the writer report failure. */
    was_truncated = serialization_truncated;
    return was_truncated ? 0 : 1;
}

int msconnector_event_write_json_ex(
    const msconnector_event *event,
    char *dst,
    size_t dst_size,
    int *truncated) {
    char timestamp[EVENT_TEXT_SIZE];
    char level[32];
    char message_id[EVENT_TEXT_SIZE];
    char message[EVENT_TEXT_SIZE];
    char event_name[EVENT_TEXT_SIZE];
    char connector[EVENT_TEXT_SIZE];
    char integration_mode[EVENT_TEXT_SIZE];
    char run_id[EVENT_TEXT_SIZE];
    char transport_case_id[EVENT_TEXT_SIZE];
    char transaction_id[EVENT_TEXT_SIZE];
    char action[64];
    char requested_action[64];
    char actual_action[64];
    char transport_result[64];
    char requested_protocol[32];
    char downstream_protocol[32];
    char upstream_protocol[32];
    char negotiated_protocol[32];
    char transport[32];
    char alpn[32];
    char stream_id[EVENT_TEXT_SIZE];
    char connection_id[EVENT_TEXT_SIZE];
    char quic_version[64];
    char stream_reset_code[EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE];
    char reset_by[EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE];
    char reset_code[EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE];
    char http_reason_phrase[EVENT_TEXT_SIZE];
    char http_default_message[EVENT_TEXT_SIZE];
    char rule_id[EVENT_TEXT_SIZE];
    char reason[EVENT_TEXT_SIZE];
    char method[64];
    char uri[EVENT_TEXT_SIZE];
    char safe_uri[EVENT_TEXT_SIZE];
    char client_ip[64];
    char content_type[EVENT_TEXT_SIZE];
    char body_limit_outcome[EVENT_TEXT_SIZE];
    char body_limit_outcome_json[EVENT_TEXT_SIZE * 2U];
    char late_intervention_mode[32];
    char timeout_stage[EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE];
    char write_result[EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE];
    char cleanup_reason[EVENT_TRANSPORT_PROVENANCE_FIELD_SIZE];
    char late_intervention_mode_json[64];
    char provenance_json[EVENT_TEXT_SIZE * 12U];
    msconnector_event_json_parts parts;
    const char *stream_reset_code_source;
    const char *reset_by_source;
    const char *reset_code_source;
    const char *timeout_stage_source;
    const char *write_result_source;
    const char *cleanup_reason_source;
    int transport_provenance_valid;
    int uri_redacted;
    int serialization_truncated;
    int was_truncated;
    int written;

    if (!initialize_event_json_output(event, dst, dst_size, truncated)) {
        return 0;
    }

    was_truncated = 0;
    transport_provenance_valid =
        msconnector_event_transport_provenance_is_valid(event);
    stream_reset_code_source = transport_provenance_valid
        ? event->protocol.stream_reset_code : NULL;
    reset_by_source = transport_provenance_valid ? event->protocol.reset_by : NULL;
    reset_code_source = transport_provenance_valid ? event->protocol.reset_code : NULL;
    timeout_stage_source = transport_provenance_valid ? event->flags.timeout_stage : NULL;
    write_result_source = transport_provenance_valid ? event->flags.write_result : NULL;
    cleanup_reason_source = transport_provenance_valid
        ? event->flags.cleanup_reason : NULL;
    if (!transport_provenance_valid) {
        was_truncated = 1;
    }
    escape_field(event->meta.timestamp, timestamp, sizeof(timestamp), &was_truncated);
    escape_field(event->meta.level, level, sizeof(level), &was_truncated);
    escape_field(event->meta.message_id, message_id, sizeof(message_id), &was_truncated);
    escape_field(event->meta.message, message, sizeof(message), &was_truncated);
    escape_field(event->meta.event, event_name, sizeof(event_name), &was_truncated);
    escape_field(event->meta.connector, connector, sizeof(connector), &was_truncated);
    escape_field(event->meta.integration_mode, integration_mode,
        sizeof(integration_mode), &was_truncated);
    escape_field(event->meta.run_id, run_id, sizeof(run_id), &was_truncated);
    escape_field(event->meta.transport_case_id, transport_case_id,
        sizeof(transport_case_id), &was_truncated);
    if (transport_case_id[0] != '\0' &&
        !is_bounded_transport_case_id(transport_case_id)) {
        /* Correlation IDs are metadata tokens, never request-derived text. */
        transport_case_id[0] = '\0';
        was_truncated = 1;
    }
    escape_field(event->meta.transaction_id, transaction_id, sizeof(transaction_id), &was_truncated);
    escape_field(event->decision.action, action, sizeof(action), &was_truncated);
    escape_field(event->decision.requested_action, requested_action, sizeof(requested_action), &was_truncated);
    escape_field(event->decision.actual_action, actual_action, sizeof(actual_action), &was_truncated);
    escape_field(event->http.transport_result, transport_result, sizeof(transport_result), &was_truncated);
    escape_field(event->protocol.requested_protocol, requested_protocol,
        sizeof(requested_protocol), &was_truncated);
    escape_field(event->protocol.downstream_protocol, downstream_protocol,
        sizeof(downstream_protocol), &was_truncated);
    escape_field(event->protocol.upstream_protocol, upstream_protocol,
        sizeof(upstream_protocol), &was_truncated);
    escape_field(event->protocol.negotiated_protocol, negotiated_protocol,
        sizeof(negotiated_protocol), &was_truncated);
    escape_field(event->protocol.transport, transport, sizeof(transport), &was_truncated);
    escape_field(event->protocol.alpn, alpn, sizeof(alpn), &was_truncated);
    escape_field(event->protocol.stream_id, stream_id, sizeof(stream_id), &was_truncated);
    escape_field(event->protocol.connection_id, connection_id, sizeof(connection_id), &was_truncated);
    escape_field(event->protocol.quic_version, quic_version, sizeof(quic_version), &was_truncated);
    escape_field(stream_reset_code_source, stream_reset_code,
        sizeof(stream_reset_code), &was_truncated);
    escape_field(reset_by_source, reset_by, sizeof(reset_by),
        &was_truncated);
    escape_field(reset_code_source, reset_code, sizeof(reset_code),
        &was_truncated);
    escape_field(event->http.http_reason_phrase, http_reason_phrase, sizeof(http_reason_phrase), &was_truncated);
    escape_field(event->http.http_default_message, http_default_message, sizeof(http_default_message), &was_truncated);
    escape_field(event->decision.rule_id, rule_id, sizeof(rule_id), &was_truncated);
    escape_field(event->decision.reason, reason, sizeof(reason), &was_truncated);
    escape_field(event->request.method, method, sizeof(method), &was_truncated);
    {
        int uri_truncated = 0;

        uri_redacted = msconnector_event_uri_redact_query_ex(event->request.uri,
            safe_uri, sizeof(safe_uri), &uri_truncated);
        if (uri_truncated != 0) {
            was_truncated = 1;
        }
    }
    escape_field(safe_uri, uri, sizeof(uri), &was_truncated);
    escape_field(event->request.client_ip, client_ip, sizeof(client_ip), &was_truncated);
    escape_field(event->body.content_type, content_type, sizeof(content_type), &was_truncated);
    escape_field(event->body.limit_outcome, body_limit_outcome,
        sizeof(body_limit_outcome), &was_truncated);
    escape_field(event->flags.late_intervention_mode, late_intervention_mode,
        sizeof(late_intervention_mode), &was_truncated);
    escape_field(timeout_stage_source, timeout_stage, sizeof(timeout_stage),
        &was_truncated);
    escape_field(write_result_source, write_result, sizeof(write_result),
        &was_truncated);
    escape_field(cleanup_reason_source, cleanup_reason,
        sizeof(cleanup_reason), &was_truncated);
    sanitize_event_protocol_fields(&(msconnector_event_protocol_buffers){
        connection_id, negotiated_protocol, downstream_protocol, transport,
        reset_by, reset_code, timeout_stage, write_result, cleanup_reason,
        &was_truncated});

    {
        const msconnector_safe_event_provenance provenance = {
            run_id,
            transport_case_id,
            {
                {
                    requested_protocol,
                    downstream_protocol,
                    upstream_protocol,
                    negotiated_protocol,
                    transport,
                    alpn,
                    stream_id,
                    connection_id,
                    quic_version,
                    stream_reset_code,
                    reset_by,
                    reset_code,
                    timeout_stage,
                    write_result,
                    cleanup_reason
                },
                {
                    event->protocol.connection_reused,
                    event->protocol.quic_connection_id_present,
                    event->protocol.fallback_used,
                    event->protocol.stream_reset
                }
            }
        };

        append_safe_event_provenance(provenance_json, sizeof(provenance_json),
            &provenance, &was_truncated);
    }

    parts.text[EVENT_JSON_TIMESTAMP] = timestamp;
    parts.text[EVENT_JSON_LEVEL] = level;
    parts.text[EVENT_JSON_MESSAGE_ID] = message_id;
    parts.text[EVENT_JSON_MESSAGE] = message;
    parts.text[EVENT_JSON_EVENT_NAME] = event_name;
    parts.text[EVENT_JSON_CONNECTOR] = connector;
    parts.text[EVENT_JSON_INTEGRATION_MODE] = integration_mode;
    parts.text[EVENT_JSON_RUN_ID] = run_id;
    parts.text[EVENT_JSON_TRANSPORT_CASE_ID] = transport_case_id;
    parts.text[EVENT_JSON_TRANSACTION_ID] = transaction_id;
    parts.text[EVENT_JSON_PHASE] = msconnector_phase_name(event->decision.phase);
    parts.text[EVENT_JSON_STATUS] = msconnector_status_name(event->decision.status);
    parts.text[EVENT_JSON_ACTION] = action;
    parts.text[EVENT_JSON_REQUESTED_ACTION] = requested_action;
    parts.text[EVENT_JSON_ACTUAL_ACTION] = actual_action;
    parts.text[EVENT_JSON_TRANSPORT_RESULT] = transport_result;
    parts.text[EVENT_JSON_REQUESTED_PROTOCOL] = requested_protocol;
    parts.text[EVENT_JSON_DOWNSTREAM_PROTOCOL] = downstream_protocol;
    parts.text[EVENT_JSON_UPSTREAM_PROTOCOL] = upstream_protocol;
    parts.text[EVENT_JSON_NEGOTIATED_PROTOCOL] = negotiated_protocol;
    parts.text[EVENT_JSON_TRANSPORT] = transport;
    parts.text[EVENT_JSON_ALPN] = alpn;
    parts.text[EVENT_JSON_STREAM_ID] = stream_id;
    parts.text[EVENT_JSON_CONNECTION_ID] = connection_id;
    parts.text[EVENT_JSON_QUIC_VERSION] = quic_version;
    parts.text[EVENT_JSON_STREAM_RESET_CODE] = stream_reset_code;
    parts.statuses[EVENT_JSON_HTTP_STATUS] = event->http.http_status;
    parts.statuses[EVENT_JSON_ORIGINAL_HTTP_STATUS] = event->http.original_http_status;
    parts.statuses[EVENT_JSON_VISIBLE_HTTP_STATUS] = event->http.visible_http_status;
    parts.text[EVENT_JSON_HTTP_REASON_PHRASE] = http_reason_phrase;
    parts.text[EVENT_JSON_HTTP_DEFAULT_MESSAGE] = http_default_message;
    parts.text[EVENT_JSON_RULE_ID] = rule_id;
    parts.text[EVENT_JSON_REASON] = reason;
    parts.text[EVENT_JSON_METHOD] = method;
    parts.text[EVENT_JSON_URI] = uri;
    parts.text[EVENT_JSON_CLIENT_IP] = client_ip;
    parts.text[EVENT_JSON_CONTENT_TYPE] = content_type;
    parts.text[EVENT_JSON_BODY_LIMIT_OUTCOME] = body_limit_outcome;
    parts.text[EVENT_JSON_LATE_INTERVENTION_MODE] = late_intervention_mode;
    parts.body_bytes_seen = event->body.bytes_seen;
    parts.body_bytes_inspected = event->body.bytes_inspected;
    format_optional_json_field(body_limit_outcome_json,
        sizeof(body_limit_outcome_json), "body_limit_outcome", body_limit_outcome,
        &was_truncated);
    parts.body_limit_outcome_json = body_limit_outcome_json;
    parts.provenance_json = provenance_json;
    format_optional_json_field(late_intervention_mode_json,
        sizeof(late_intervention_mode_json), "late_intervention_mode",
        late_intervention_mode, &was_truncated);
    parts.late_intervention_mode_json = late_intervention_mode_json;
    serialization_truncated = was_truncated;
    was_truncated = event->flags.truncated != 0 ||
        serialization_truncated != 0;
    parts.flags[EVENT_JSON_LATE_INTERVENTION] = json_bool(event->flags.late_intervention);
    parts.flags[EVENT_JSON_RESPONSE_STARTED] = json_bool(event->flags.response_started);
    parts.flags[EVENT_JSON_RESPONSE_COMMITTED] = json_bool(event->flags.response_committed);
    parts.flags[EVENT_JSON_HEADERS_SENT] = json_bool(event->flags.headers_sent);
    parts.flags[EVENT_JSON_BODY_STARTED] = json_bool(event->flags.body_started);
    parts.flags[EVENT_JSON_BODY_TRUNCATED] = json_bool(event->flags.body_truncated);
    parts.flags[EVENT_JSON_CONNECTION_ABORTED] = json_bool(event->flags.connection_aborted);
    parts.flags[EVENT_JSON_CLIENT_DISCONNECTED] = json_bool(event->flags.client_disconnected);
    parts.flags[EVENT_JSON_UPSTREAM_DISCONNECTED] = json_bool(event->flags.upstream_disconnected);
    parts.flags[EVENT_JSON_CANCELLED] = json_bool(event->flags.cancelled);
    parts.flags[EVENT_JSON_EOS_SEEN] = json_bool(event->flags.eos_seen);
    parts.flags[EVENT_JSON_REDACTED] = json_bool(
        event_redacted_for_serialization(event, uri_redacted));
    parts.flags[EVENT_JSON_TRUNCATED] = json_bool(was_truncated);
    parts.flags[EVENT_JSON_CONNECTION_REUSED] = json_bool(event->protocol.connection_reused);
    parts.flags[EVENT_JSON_QUIC_CONNECTION_ID_PRESENT] = json_bool(
        event->protocol.quic_connection_id_present);
    parts.flags[EVENT_JSON_FALLBACK_USED] = json_bool(event->protocol.fallback_used);
    parts.flags[EVENT_JSON_STREAM_RESET] = json_bool(event->protocol.stream_reset);
    parts.sequence = event->integrity.sequence;
    parts.previous_hash = event->integrity.previous_hash;
    parts.event_hash = event->integrity.event_hash;

    written = write_event_json_parts(dst, dst_size, &parts, was_truncated,
        serialization_truncated, truncated);
    return written;
}

int msconnector_event_write_json(const msconnector_event *event, char *dst, size_t dst_size) {
    int truncated = 0;
    return msconnector_event_write_json_ex(event, dst, dst_size, &truncated);
}

void msconnector_event_set_phase4_hard_abort_after_200(
    msconnector_event *event,
    const char *connector,
    const char *transaction_id,
    const char *rule_id,
    const char *reason) {
    if (event == 0) {
        return;
    }

    msconnector_event_init(event);
    event->meta.level = msconnector_event_default_level(MSCONN_EVENT_PHASE4_HARD_ABORT_AFTER_200);
    event->meta.message_id = MSCONN_EVENT_PHASE4_HARD_ABORT_AFTER_200;
    event->meta.message = msconnector_event_default_message(MSCONN_EVENT_PHASE4_HARD_ABORT_AFTER_200);
    event->meta.event = "phase4_hard_abort_after_200";
    event->meta.connector = connector;
    event->meta.transaction_id = transaction_id;
    event->decision.phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
    event->decision.status = MSCONNECTOR_STATUS_BLOCKED;
    event->decision.action = "abort_connection";
    event->decision.requested_action = "deny";
    event->decision.actual_action = "abort_connection";
    event->http.http_status = 403;
    event->http.original_http_status = 200;
    event->http.visible_http_status = 200;
    event->http.transport_result = "connection_aborted";
    event->http.http_reason_phrase = msconnector_http_status_reason_phrase(403);
    event->http.http_default_message = msconnector_http_status_default_message(403);
    event->decision.rule_id = rule_id;
    event->decision.reason = reason;
    event->flags.late_intervention = 1;
    event->flags.late_intervention_mode = "strict";
    event->flags.response_started = 1;
    event->flags.response_committed = 1;
    event->flags.headers_sent = 1;
    event->flags.body_started = 1;
    event->flags.connection_aborted = 1;
}
