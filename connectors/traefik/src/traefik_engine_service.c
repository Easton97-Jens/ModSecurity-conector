/* SPDX-License-Identifier: Apache-2.0 */
#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif

#include "traefik_engine_protocol.h"

#include "common/runtime/accept_retry.h"
#include "common/runtime/msconnector_runtime.h"
#include "connectors/profile_registry.h"

#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <limits.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/poll.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/un.h>
#include <time.h>
#include <unistd.h>

#define TRAEFIK_ENGINE_CONFIG_LINE_MAX 8192U
#ifndef TRAEFIK_ENGINE_SOCKET_TIMEOUT_SECONDS
#define TRAEFIK_ENGINE_SOCKET_TIMEOUT_SECONDS 30
#endif
#define TRAEFIK_ENGINE_DEFAULT_MAX_WORKERS 128U
#define TRAEFIK_ENGINE_HARD_MAX_WORKERS 1024U
#define TRAEFIK_ENGINE_ACCEPT_POLL_MILLISECONDS 250
/* A full backlog makes connect() on a Unix socket fail at once instead of
 * waiting, so it covers the largest configurable worker count. */
#define TRAEFIK_ENGINE_LISTEN_BACKLOG 1024

typedef struct traefik_engine_frame {
    uint8_t opcode;
    unsigned char *payload;
    size_t payload_size;
} traefik_engine_frame;

typedef struct traefik_engine_reader {
    const unsigned char *data;
    size_t size;
    size_t offset;
} traefik_engine_reader;

typedef struct traefik_engine_headers {
    msconnector_header *items;
    char **names;
    char **values;
    size_t count;
} traefik_engine_headers;

typedef struct traefik_engine_request_input {
    msconnector_request request;
    char *method;
    char *uri;
    char *http_version;
    char *hostname;
    char *client_address;
    char *server_address;
    char *host_request_id;
    traefik_engine_headers headers;
} traefik_engine_request_input;

typedef struct traefik_engine_response_input {
    msconnector_response response;
    char *http_version;
    traefik_engine_headers headers;
} traefik_engine_response_input;

typedef struct traefik_engine_service {
    msconnector_runtime *runtime;
    /* Operator-owned run provenance; never populated from a BEGIN payload. */
    char run_id[MSCONNECTOR_RUNTIME_PROVENANCE_TEXT_SIZE];
    /* Each session is owned by one worker. Shared runtime events synchronize
     * inside Common; this gate covers worker admission and final teardown. */
    pthread_mutex_t worker_lock;
    pthread_cond_t workers_idle;
    size_t worker_count;
    size_t max_workers;
    struct traefik_engine_worker_slot *worker_slots;
    int cleanup_pending;
    msconnector_body_mode request_body_mode;
    msconnector_body_mode response_body_mode;
} traefik_engine_service;

typedef struct traefik_engine_worker_slot {
    int socket_fd;
    int in_use;
} traefik_engine_worker_slot;

typedef struct traefik_engine_session {
    traefik_engine_service *service;
    msconnector_runtime_transaction *transaction;
    int begun;
    int request_eos;
    int response_headers;
    int response_eos;
    int response_headers_sent;
    int response_body_started;
    int finished;
    int destroyed;
    int terminal;
    int failed;
    uint8_t failure_result;
    /* Deferred host-result acknowledgement retains its wire action and phase. */
    struct {
        int pending_disruptive;
        uint8_t pending_action;
        uint8_t pending_phase;
        uint16_t pending_status;
    } pending_result;
    int response_status;
    int request_is_http1;
    msconnector_decision pending_decision;
    char pending_rule_id[TRAEFIK_ENGINE_PROTOCOL_MAX_RULE_ID + 1U];
    char pending_redirect[TRAEFIK_ENGINE_PROTOCOL_MAX_REDIRECT + 1U];
    char pending_reason[512U];
} traefik_engine_session;

typedef struct traefik_engine_worker_arg {
    traefik_engine_service *service;
    traefik_engine_worker_slot *slot;
    int socket_fd; /* assigned once; worker owns this descriptor thereafter */
} traefik_engine_worker_arg;

typedef struct traefik_engine_socket_identity {
    dev_t device;
    ino_t inode;
    uid_t owner;
    int valid;
} traefik_engine_socket_identity;

static volatile sig_atomic_t traefik_engine_stop_requested = 0;

/* Optional compile-time host-operation seams have no mutable state or runtime dependency. */
#ifndef TRAEFIK_ENGINE_LISTENER_PRE_BIND_CHECK
#define TRAEFIK_ENGINE_LISTENER_PRE_BIND_CHECK(path) 1
#endif
#ifndef TRAEFIK_ENGINE_LISTENER_POST_BIND_CHECK
#define TRAEFIK_ENGINE_LISTENER_POST_BIND_CHECK(path) 1
#endif
#ifndef TRAEFIK_ENGINE_LISTENER_POST_PROBE_CHECK
#define TRAEFIK_ENGINE_LISTENER_POST_PROBE_CHECK(path) 1
#endif

static void traefik_engine_stop_handler(int signum)
{
    (void)signum;
    traefik_engine_stop_requested = 1;
}

static uint16_t traefik_engine_read_u16(const unsigned char *value)
{
    return (uint16_t)(((uint16_t)value[0] << 8) | (uint16_t)value[1]);
}

static uint32_t traefik_engine_read_u32(const unsigned char *value)
{
    return ((uint32_t)value[0] << 24) |
        ((uint32_t)value[1] << 16) |
        ((uint32_t)value[2] << 8) |
        (uint32_t)value[3];
}

static void traefik_engine_write_u16(unsigned char *value, uint16_t number)
{
    value[0] = (unsigned char)(number >> 8);
    value[1] = (unsigned char)number;
}

static void traefik_engine_write_u32(unsigned char *value, uint32_t number)
{
    value[0] = (unsigned char)(number >> 24);
    value[1] = (unsigned char)(number >> 16);
    value[2] = (unsigned char)(number >> 8);
    value[3] = (unsigned char)number;
}

static int traefik_engine_string_has_nul(const unsigned char *value, size_t size)
{
    return value != NULL && memchr(value, '\0', size) != NULL;
}

static size_t traefik_engine_bounded_string_size(const char *value, size_t maximum)
{
    size_t size = 0U;
    if (value == NULL) {
        return 0U;
    }
    while (size < maximum && value[size] != '\0') {
        ++size;
    }
    return size;
}

static int traefik_engine_copy_bounded_text(unsigned char *destination,
    const char *source, size_t size)
{
    if (size == 0U) {
        return 1;
    }
    if (destination == NULL || source == NULL) {
        return 0;
    }
    for (size_t offset = 0U; offset < size; ++offset) {
        destination[offset] = (unsigned char)source[offset];
    }
    return 1;
}

static uint16_t traefik_engine_clamp_u16(size_t value)
{
    return value > UINT16_MAX ? UINT16_MAX : (uint16_t)value;
}

static int traefik_engine_deadline_remaining_milliseconds(
    const struct timespec *deadline,
    int *timeout)
{
    struct timespec now;
    long milliseconds;

    if (deadline == NULL || timeout == NULL ||
        clock_gettime(CLOCK_MONOTONIC, &now) != 0 ||
        now.tv_sec > deadline->tv_sec ||
        (now.tv_sec == deadline->tv_sec && now.tv_nsec >= deadline->tv_nsec)) {
        return 0;
    }
    milliseconds = (deadline->tv_sec - now.tv_sec) * 1000L +
        (deadline->tv_nsec - now.tv_nsec) / 1000000L;
    if (deadline->tv_nsec > now.tv_nsec) {
        ++milliseconds;
    }
    *timeout = milliseconds > INT_MAX ? INT_MAX : (int)milliseconds;
    return *timeout > 0;
}

static int traefik_engine_poll_error(short revents)
{
    if ((revents & POLLNVAL) != 0) {
        return EBADF;
    }
    if ((revents & POLLHUP) != 0) {
        return ECONNRESET;
    }
    return EIO;
}

static int traefik_engine_wait_for_socket_event(int socket_fd, short events,
    const struct timespec *deadline)
{
    for (;;) {
        struct pollfd descriptor;
        int timeout;
        int polled;

        if (traefik_engine_stop_requested) {
            errno = ECANCELED;
            return 0;
        }
        if (!traefik_engine_deadline_remaining_milliseconds(deadline, &timeout)) {
            errno = ETIMEDOUT;
            return 0;
        }
        descriptor.fd = socket_fd;
        descriptor.events = events;
        descriptor.revents = 0;
        polled = poll(&descriptor, 1U, timeout);
        if (polled > 0) {
            if ((descriptor.revents & (POLLERR | POLLHUP | POLLNVAL)) != 0) {
                errno = traefik_engine_poll_error(descriptor.revents);
                return 0;
            }
            return (descriptor.revents & events) != 0;
        }
        if (polled < 0 && errno == EINTR && !traefik_engine_stop_requested) {
            continue;
        }
        if (polled == 0) {
            errno = ETIMEDOUT;
        }
        return 0;
    }
}

static int traefik_engine_send_deadline(int socket_fd,
    const unsigned char *data, size_t size, const struct timespec *deadline)
{
    size_t offset = 0U;

    while (offset < size) {
        ssize_t written = send(socket_fd, data + offset, size - offset,
            MSG_NOSIGNAL | MSG_DONTWAIT);
        if (traefik_engine_stop_requested) {
            return 0;
        }
        if (written > 0) {
            offset += (size_t)written;
            continue;
        }
        if (written >= 0 || (errno != EINTR && errno != EAGAIN &&
                errno != EWOULDBLOCK)) {
            return 0;
        }
        if (!traefik_engine_wait_for_socket_event(socket_fd, POLLOUT, deadline)) {
            return 0;
        }
    }
    return 1;
}

/* Returns 1 for a complete read, 0 for EOF, and -1 for an I/O failure. */
static int traefik_engine_receive_all(int socket_fd, unsigned char *data,
    size_t size, const struct timespec *deadline)
{
    size_t offset = 0U;
    while (offset < size) {
        ssize_t received = recv(socket_fd, data + offset, size - offset,
            MSG_DONTWAIT);
        if (traefik_engine_stop_requested) {
            errno = ECANCELED;
            return -1;
        }
        if (received > 0) {
            offset += (size_t)received;
            continue;
        }
        if (received == 0) {
            return 0;
        }
        if (errno != EINTR && errno != EAGAIN && errno != EWOULDBLOCK) {
            return -1;
        }
        if (!traefik_engine_wait_for_socket_event(socket_fd, POLLIN, deadline)) {
            return -1;
        }
    }
    return 1;
}

static void traefik_engine_frame_reset(traefik_engine_frame *frame)
{
    if (frame == NULL) {
        return;
    }
    free(frame->payload);
    memset(frame, 0, sizeof(*frame));
}

/* Returns 1 for a valid frame, 0 for clean EOF, -1 for malformed/I/O input. */
static int traefik_engine_receive_frame(int socket_fd, traefik_engine_frame *frame)
{
    unsigned char header[TRAEFIK_ENGINE_PROTOCOL_HEADER_SIZE];
    uint32_t payload_size;
    int received;
    struct timespec deadline;

    if (frame == NULL) {
        errno = EINVAL;
        return -1;
    }
    traefik_engine_frame_reset(frame);
    if (clock_gettime(CLOCK_MONOTONIC, &deadline) != 0) {
        return -1;
    }
    deadline.tv_sec += TRAEFIK_ENGINE_SOCKET_TIMEOUT_SECONDS;
    received = traefik_engine_receive_all(socket_fd, header, sizeof(header),
        &deadline);
    if (received != 1) {
        return received;
    }
    if (memcmp(header, "MSE1", 4U) != 0 ||
        header[4] != TRAEFIK_ENGINE_PROTOCOL_VERSION ||
        header[6] != 0U || header[7] != 0U) {
        errno = EPROTO;
        return -1;
    }
    payload_size = traefik_engine_read_u32(header + 8U);
    if (payload_size > TRAEFIK_ENGINE_PROTOCOL_MAX_FRAME_PAYLOAD) {
        errno = EPROTO;
        return -1;
    }
    frame->opcode = header[5];
    frame->payload_size = (size_t)payload_size;
    if (frame->payload_size == 0U) {
        return 1;
    }
    frame->payload = malloc(frame->payload_size);
    if (frame->payload == NULL) {
        traefik_engine_frame_reset(frame);
        errno = ENOMEM;
        return -1;
    }
    received = traefik_engine_receive_all(socket_fd, frame->payload,
        frame->payload_size, &deadline);
    if (received != 1) {
        traefik_engine_frame_reset(frame);
        return received;
    }
    return 1;
}

static int traefik_engine_send_frame(int socket_fd, uint8_t opcode,
    const unsigned char *payload, size_t payload_size)
{
    unsigned char header[TRAEFIK_ENGINE_PROTOCOL_HEADER_SIZE];
    struct timespec deadline;
    if (payload_size > TRAEFIK_ENGINE_PROTOCOL_MAX_FRAME_PAYLOAD ||
        (payload_size > 0U && payload == NULL)) {
        return 0;
    }
    if (clock_gettime(CLOCK_MONOTONIC, &deadline) != 0) {
        return 0;
    }
    deadline.tv_sec += TRAEFIK_ENGINE_SOCKET_TIMEOUT_SECONDS;
    memcpy(header, "MSE1", 4U);
    header[4] = TRAEFIK_ENGINE_PROTOCOL_VERSION;
    header[5] = opcode;
    header[6] = 0U;
    header[7] = 0U;
    traefik_engine_write_u32(header + 8U, (uint32_t)payload_size);
    if (!traefik_engine_send_deadline(socket_fd, header, sizeof(header),
            &deadline)) {
        return 0;
    }
    return payload_size == 0U ||
        traefik_engine_send_deadline(socket_fd, payload, payload_size,
            &deadline);
}

static int traefik_engine_reader_u16(traefik_engine_reader *reader,
    uint16_t *out)
{
    if (reader == NULL || out == NULL || reader->offset > reader->size ||
        reader->size - reader->offset < 2U) {
        return 0;
    }
    *out = traefik_engine_read_u16(reader->data + reader->offset);
    reader->offset += 2U;
    return 1;
}

static int traefik_engine_reader_text(traefik_engine_reader *reader,
    size_t maximum, int required, char **out)
{
    uint16_t length;
    char *copy;

    if (reader == NULL || out == NULL ||
        !traefik_engine_reader_u16(reader, &length) ||
        (required && length == 0U) || (size_t)length > maximum ||
        reader->offset > reader->size ||
        reader->size - reader->offset < (size_t)length ||
        traefik_engine_string_has_nul(reader->data + reader->offset,
            (size_t)length)) {
        return 0;
    }
    copy = calloc((size_t)length + 1U, 1U);
    if (copy == NULL) {
        return 0;
    }
    if (length > 0U) {
        memcpy(copy, reader->data + reader->offset, (size_t)length);
    }
    reader->offset += (size_t)length;
    *out = copy;
    return 1;
}

static int traefik_engine_header_name_is_valid(const char *name,
    size_t name_size)
{
    if (name == NULL || name_size == 0U) {
        return 0;
    }
    for (size_t index = 0U; index < name_size; ++index) {
        unsigned char value = (unsigned char)name[index];
        int token = (value >= (unsigned char)'A' &&
                value <= (unsigned char)'Z') ||
            (value >= (unsigned char)'a' &&
                value <= (unsigned char)'z') ||
            (value >= (unsigned char)'0' &&
                value <= (unsigned char)'9') ||
            value == '!' || value == '#' || value == '$' || value == '%' ||
            value == '&' || value == '\'' || value == '*' || value == '+' ||
            value == '-' || value == '.' || value == '^' || value == '_' ||
            value == '`' || value == '|' || value == '~';
        if (!token) {
            return 0;
        }
    }
    return 1;
}

static int traefik_engine_header_value_is_valid(const char *value,
    size_t value_size)
{
    if (value == NULL) {
        return 0;
    }
    for (size_t index = 0U; index < value_size; ++index) {
        unsigned char byte = (unsigned char)value[index];
        if ((byte < 0x20U && byte != 0x09U) || byte == 0x7fU) {
            return 0;
        }
    }
    return 1;
}

static void traefik_engine_headers_free(traefik_engine_headers *headers)
{
    if (headers == NULL) {
        return;
    }
    for (size_t index = 0U; index < headers->count; ++index) {
        free(headers->names == NULL ? NULL : headers->names[index]);
        free(headers->values == NULL ? NULL : headers->values[index]);
    }
    free(headers->names);
    free(headers->values);
    free(headers->items);
    memset(headers, 0, sizeof(*headers));
}

static int traefik_engine_reader_headers(traefik_engine_reader *reader,
    uint16_t header_count, traefik_engine_headers *out)
{
    if (reader == NULL || out == NULL ||
        header_count > TRAEFIK_ENGINE_PROTOCOL_MAX_HEADERS) {
        return 0;
    }
    memset(out, 0, sizeof(*out));
    if (header_count == 0U) {
        return 1;
    }
    out->items = calloc((size_t)header_count, sizeof(*out->items));
    out->names = calloc((size_t)header_count, sizeof(*out->names));
    out->values = calloc((size_t)header_count, sizeof(*out->values));
    out->count = (size_t)header_count;
    if (out->items == NULL || out->names == NULL || out->values == NULL) {
        traefik_engine_headers_free(out);
        return 0;
    }
    for (size_t index = 0U; index < (size_t)header_count; ++index) {
        if (!traefik_engine_reader_text(reader,
                TRAEFIK_ENGINE_PROTOCOL_MAX_HEADER_NAME, 1,
                &out->names[index]) ||
            !traefik_engine_reader_text(reader,
                TRAEFIK_ENGINE_PROTOCOL_MAX_HEADER_VALUE, 0,
                &out->values[index])) {
            traefik_engine_headers_free(out);
            return 0;
        }
        out->items[index].name = out->names[index];
        out->items[index].name_size = strlen(out->names[index]);
        out->items[index].value = out->values[index];
        out->items[index].value_size = strlen(out->values[index]);
        if (!traefik_engine_header_name_is_valid(out->items[index].name,
                out->items[index].name_size) ||
            !traefik_engine_header_value_is_valid(out->items[index].value,
                out->items[index].value_size)) {
            traefik_engine_headers_free(out);
            return 0;
        }
    }
    return 1;
}

static void traefik_engine_request_input_free(
    traefik_engine_request_input *input)
{
    if (input == NULL) {
        return;
    }
    free(input->method);
    free(input->uri);
    free(input->http_version);
    free(input->hostname);
    free(input->client_address);
    free(input->server_address);
    free(input->host_request_id);
    traefik_engine_headers_free(&input->headers);
    memset(input, 0, sizeof(*input));
}

static int traefik_engine_parse_begin(const unsigned char *payload,
    size_t payload_size, traefik_engine_request_input *out)
{
    traefik_engine_reader reader;
    uint16_t client_port;
    uint16_t server_port;
    uint16_t header_count;

    if (payload == NULL || out == NULL ||
        payload_size > TRAEFIK_ENGINE_PROTOCOL_MAX_FRAME_PAYLOAD) {
        return 0;
    }
    memset(out, 0, sizeof(*out));
    reader.data = payload;
    reader.size = payload_size;
    reader.offset = 0U;
    if (!traefik_engine_reader_text(&reader,
            TRAEFIK_ENGINE_PROTOCOL_MAX_METHOD, 1, &out->method) ||
        !traefik_engine_reader_text(&reader,
            TRAEFIK_ENGINE_PROTOCOL_MAX_URI, 1, &out->uri) ||
        !traefik_engine_reader_text(&reader,
            TRAEFIK_ENGINE_PROTOCOL_MAX_HTTP_VERSION, 1, &out->http_version) ||
        !traefik_engine_reader_text(&reader,
            TRAEFIK_ENGINE_PROTOCOL_MAX_HOSTNAME, 0, &out->hostname) ||
        !traefik_engine_reader_text(&reader,
            TRAEFIK_ENGINE_PROTOCOL_MAX_ADDRESS, 0, &out->client_address) ||
        !traefik_engine_reader_u16(&reader, &client_port) ||
        !traefik_engine_reader_text(&reader,
            TRAEFIK_ENGINE_PROTOCOL_MAX_ADDRESS, 0, &out->server_address) ||
        !traefik_engine_reader_u16(&reader, &server_port) ||
        !traefik_engine_reader_text(&reader,
            TRAEFIK_ENGINE_PROTOCOL_MAX_HOST_REQUEST_ID, 0,
            &out->host_request_id) ||
        !traefik_engine_reader_u16(&reader, &header_count) ||
        !traefik_engine_reader_headers(&reader, header_count, &out->headers) ||
        reader.offset != reader.size) {
        traefik_engine_request_input_free(out);
        return 0;
    }
    out->request.method = out->method;
    out->request.uri = out->uri;
    out->request.http_version = out->http_version;
    out->request.hostname = out->hostname;
    out->request.client.address = out->client_address;
    out->request.client.port = (int)client_port;
    out->request.server.address = out->server_address;
    out->request.server.port = (int)server_port;
    out->request.headers = out->headers.items;
    out->request.header_count = (size_t)header_count;
    out->request.body.data = NULL;
    out->request.body.size = 0U;
    return 1;
}

static void traefik_engine_response_input_free(
    traefik_engine_response_input *input)
{
    if (input == NULL) {
        return;
    }
    free(input->http_version);
    traefik_engine_headers_free(&input->headers);
    memset(input, 0, sizeof(*input));
}

static int traefik_engine_parse_response_headers(const unsigned char *payload,
    size_t payload_size, traefik_engine_response_input *out)
{
    traefik_engine_reader reader;
    uint16_t status;
    uint16_t header_count;

    if (payload == NULL || out == NULL ||
        payload_size > TRAEFIK_ENGINE_PROTOCOL_MAX_FRAME_PAYLOAD) {
        return 0;
    }
    memset(out, 0, sizeof(*out));
    reader.data = payload;
    reader.size = payload_size;
    reader.offset = 0U;
    if (!traefik_engine_reader_u16(&reader, &status) || status < 100U ||
        status > 999U || !traefik_engine_reader_text(&reader,
            TRAEFIK_ENGINE_PROTOCOL_MAX_HTTP_VERSION, 1, &out->http_version) ||
        !traefik_engine_reader_u16(&reader, &header_count) ||
        !traefik_engine_reader_headers(&reader, header_count, &out->headers) ||
        reader.offset != reader.size) {
        traefik_engine_response_input_free(out);
        return 0;
    }
    out->response.status = (int)status;
    out->response.http_version = out->http_version;
    out->response.headers = out->headers.items;
    out->response.header_count = (size_t)header_count;
    out->response.body.data = NULL;
    out->response.body.size = 0U;
    return 1;
}

static int traefik_engine_is_command_opcode(uint8_t opcode)
{
    return opcode >= TRAEFIK_ENGINE_PROTOCOL_BEGIN &&
        opcode <= TRAEFIK_ENGINE_PROTOCOL_OUTCOME;
}

static uint8_t traefik_engine_result_for_runtime_error(
    const msconnector_error *error)
{
    if (error != NULL && (error->code == MSCONNECTOR_ERROR_BODY_TOO_LARGE ||
        error->code == MSCONNECTOR_ERROR_HEADER_TOO_LARGE ||
        error->code == MSCONNECTOR_ERROR_EVENT_TOO_LARGE ||
        error->code == MSCONNECTOR_ERROR_LOG_MESSAGE_TOO_LARGE)) {
        return TRAEFIK_ENGINE_PROTOCOL_RESULT_LIMIT;
    }
    return TRAEFIK_ENGINE_PROTOCOL_RESULT_RUNTIME;
}

static uint16_t traefik_engine_session_flags(
    const traefik_engine_session *session, const msconnector_decision *decision)
{
    uint16_t flags = 0U;
    if (decision != NULL && decision->disruptive) {
        flags |= TRAEFIK_ENGINE_PROTOCOL_RESULT_DISRUPTIVE;
    }
    if (decision != NULL && decision->late_intervention) {
        flags |= TRAEFIK_ENGINE_PROTOCOL_RESULT_LATE;
    }
    if (session == NULL) {
        return flags;
    }
    if (session->request_eos) {
        flags |= TRAEFIK_ENGINE_PROTOCOL_RESULT_REQUEST_EOS;
    }
    if (session->response_headers) {
        flags |= TRAEFIK_ENGINE_PROTOCOL_RESULT_RESPONSE_HEADERS;
    }
    if (session->response_eos) {
        flags |= TRAEFIK_ENGINE_PROTOCOL_RESULT_RESPONSE_EOS;
    }
    if (session->finished) {
        flags |= TRAEFIK_ENGINE_PROTOCOL_RESULT_FINISHED;
    }
    if (session->destroyed) {
        flags |= TRAEFIK_ENGINE_PROTOCOL_RESULT_DESTROYED;
    }
    return flags;
}

/* RESULT payload is fixed metadata followed by bounded transaction/rule/URL. */
static int traefik_engine_send_result(int socket_fd, uint8_t command,
    uint8_t result_code, const traefik_engine_session *session,
    const msconnector_decision *decision)
{
    const char *transaction_id = NULL;
    const char *rule_id = NULL;
    const char *redirect = NULL;
    size_t transaction_id_size;
    size_t rule_id_size;
    size_t redirect_size;
    size_t payload_size;
    unsigned char *payload;
    size_t offset;
    uint8_t action = MSCONNECTOR_DECISION_KIND_ALLOW;
    uint8_t phase = MSCONNECTOR_PHASE_CONNECTION;
    uint16_t status = 0U;

    if (session != NULL && session->transaction != NULL) {
        const char *const runtime_transaction_id =
            msconnector_runtime_transaction_id(session->transaction);
        transaction_id = runtime_transaction_id;
    }
    if (decision != NULL) {
        const char *const decision_rule_id = decision->rule_id;
        const char *const decision_redirect = decision->redirect_url;

        action = (uint8_t)decision->kind;
        phase = (uint8_t)decision->phase;
        if (decision->http_status > 0 && decision->http_status <= UINT16_MAX) {
            status = (uint16_t)decision->http_status;
        }
        rule_id = decision_rule_id;
        redirect = decision_redirect;
    }
    transaction_id_size = traefik_engine_bounded_string_size(transaction_id,
        TRAEFIK_ENGINE_PROTOCOL_MAX_TRANSACTION_ID);
    rule_id_size = traefik_engine_bounded_string_size(rule_id,
        TRAEFIK_ENGINE_PROTOCOL_MAX_RULE_ID);
    redirect_size = traefik_engine_bounded_string_size(redirect,
        TRAEFIK_ENGINE_PROTOCOL_MAX_REDIRECT);
    payload_size = 14U + transaction_id_size + rule_id_size + redirect_size;
    payload = calloc(payload_size, 1U);
    if (payload == NULL) {
        return 0;
    }
    payload[0] = command;
    payload[1] = result_code;
    payload[2] = action;
    payload[3] = phase;
    traefik_engine_write_u16(payload + 4U, status);
    traefik_engine_write_u16(payload + 6U,
        traefik_engine_session_flags(session, decision));
    traefik_engine_write_u16(payload + 8U,
        traefik_engine_clamp_u16(transaction_id_size));
    traefik_engine_write_u16(payload + 10U,
        traefik_engine_clamp_u16(rule_id_size));
    traefik_engine_write_u16(payload + 12U,
        traefik_engine_clamp_u16(redirect_size));
    offset = 14U;
    if (!traefik_engine_copy_bounded_text(payload + offset, transaction_id,
            transaction_id_size)) {
        free(payload);
        return 0;
    }
    offset += transaction_id_size;
    if (!traefik_engine_copy_bounded_text(payload + offset, rule_id,
            rule_id_size)) {
        free(payload);
        return 0;
    }
    offset += rule_id_size;
    if (!traefik_engine_copy_bounded_text(payload + offset, redirect,
            redirect_size)) {
        free(payload);
        return 0;
    }
    if (!traefik_engine_send_frame(socket_fd, TRAEFIK_ENGINE_PROTOCOL_RESULT,
            payload, payload_size)) {
        free(payload);
        return 0;
    }
    free(payload);
    return 1;
}

static void traefik_engine_set_allow_phase(msconnector_decision *decision,
    enum msconnector_phase phase)
{
    msconnector_decision_set_allow(decision);
    if (decision != NULL) {
        decision->phase = phase;
    }
}

static void traefik_engine_copy_pending_text(char *destination,
    size_t destination_size, const char *source)
{
    if (destination == NULL || destination_size == 0U) {
        return;
    }
    if (source == NULL) {
        destination[0] = '\0';
        return;
    }
    (void)snprintf(destination, destination_size, "%s", source);
}

static msconnector_decision_action traefik_engine_host_action(uint8_t action)
{
    switch ((msconnector_decision_kind)action) {
    case MSCONNECTOR_DECISION_KIND_DENY:
        return MSCONNECTOR_DECISION_ACTION_DENY;
    case MSCONNECTOR_DECISION_KIND_REDIRECT:
        return MSCONNECTOR_DECISION_ACTION_REDIRECT;
    case MSCONNECTOR_DECISION_KIND_DROP:
        return MSCONNECTOR_DECISION_ACTION_DROP;
    case MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT:
        return MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION;
    case MSCONNECTOR_DECISION_KIND_LOG_ONLY:
        return MSCONNECTOR_DECISION_ACTION_LOG_ONLY;
    case MSCONNECTOR_DECISION_KIND_ERROR:
        return MSCONNECTOR_DECISION_ACTION_ERROR;
    case MSCONNECTOR_DECISION_KIND_UNSUPPORTED:
        return MSCONNECTOR_DECISION_ACTION_UNSUPPORTED;
    case MSCONNECTOR_DECISION_KIND_ALLOW:
    default:
        return MSCONNECTOR_DECISION_ACTION_ALLOW;
    }
}

static void traefik_engine_record_decision(traefik_engine_session *session,
    const msconnector_decision *decision)
{
    if (session == NULL || decision == NULL || !decision->disruptive) {
        return;
    }
    session->terminal = 1;
    session->pending_result.pending_disruptive = 1;
    session->pending_result.pending_action = (uint8_t)decision->kind;
    session->pending_result.pending_phase = (uint8_t)decision->phase;
    session->pending_result.pending_status = decision->http_status > 0 &&
        decision->http_status <= UINT16_MAX ? (uint16_t)decision->http_status
        : 0U;
    session->pending_decision = *decision;
    traefik_engine_copy_pending_text(session->pending_rule_id,
        sizeof(session->pending_rule_id), decision->rule_id);
    traefik_engine_copy_pending_text(session->pending_redirect,
        sizeof(session->pending_redirect), decision->redirect_url);
    traefik_engine_copy_pending_text(session->pending_reason,
        sizeof(session->pending_reason), decision->reason);
    session->pending_decision.rule_id = session->pending_rule_id[0] == '\0'
        ? NULL : session->pending_rule_id;
    session->pending_decision.redirect_url = session->pending_redirect[0] == '\0'
        ? NULL : session->pending_redirect;
    session->pending_decision.reason = session->pending_reason[0] == '\0'
        ? NULL : session->pending_reason;
    session->pending_decision.log_message = session->pending_decision.reason;
}

static int traefik_engine_record_host_outcome(traefik_engine_session *session,
    msconnector_decision_action actual_action, int visible_http_status,
    const char *transport_result, int connection_aborted, msconnector_error *error)
{
    int success;
    if (session == NULL || session->transaction == NULL ||
        !session->pending_result.pending_disruptive) {
        return 0;
    }
    if (session->service == NULL) {
        return 0;
    }
    success = msconnector_runtime_transaction_record_host_action(
        session->transaction, &session->pending_decision, actual_action,
        visible_http_status, transport_result, connection_aborted, error);
    return success;
}

static void traefik_engine_session_destroy(traefik_engine_session *session)
{
    if (session == NULL || session->transaction == NULL) {
        return;
    }
    msconnector_runtime_transaction_destroy(&session->transaction);
    session->destroyed = 1;
}

static int traefik_engine_handle_begin(traefik_engine_session *session,
    const traefik_engine_frame *frame, msconnector_decision *decision,
    uint8_t *result_code)
{
    traefik_engine_request_input input;
    traefik_engine_service *service;
    msconnector_error error;
    int success;

    if (session == NULL || frame == NULL || decision == NULL ||
        result_code == NULL || session->begun ||
        frame->payload_size == 0U ||
        !traefik_engine_parse_begin(frame->payload, frame->payload_size, &input)) {
        return 0;
    }
    msconnector_error_init(&error);
    service = session->service;
    if (service == NULL) {
        traefik_engine_request_input_free(&input);
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_INTERNAL;
        return -1;
    }
    if (service->run_id[0] != '\0') {
        success = msconnector_runtime_transaction_begin_request_stream_with_trusted_run_id(
            service->runtime, &input.request, input.host_request_id, service->run_id,
            &session->transaction, decision, &error);
    } else {
        success = msconnector_runtime_transaction_begin_request_stream(service->runtime,
            &input.request, input.host_request_id, &session->transaction, decision,
            &error);
    }
    session->request_is_http1 = strcmp(input.http_version, "HTTP/1.0") == 0 ||
        strcmp(input.http_version, "HTTP/1.1") == 0;
    traefik_engine_request_input_free(&input);
    if (success != 1) {
        *result_code = traefik_engine_result_for_runtime_error(&error);
        return -1;
    }
    session->begun = 1;
    /* Even a Common "none" body policy requires an explicit transport EOS. */
    session->request_eos = 0;
    traefik_engine_record_decision(session, decision);
    return 1;
}

static int traefik_engine_handle_request_chunk(traefik_engine_session *session,
    const traefik_engine_frame *frame, msconnector_decision *decision,
    uint8_t *result_code)
{
    msconnector_error error;
    int success;

    if (session == NULL || frame == NULL || decision == NULL ||
        result_code == NULL || !session->begun || session->finished ||
        session->destroyed || session->terminal || session->request_eos ||
        frame->payload_size > TRAEFIK_ENGINE_PROTOCOL_MAX_CHUNK ||
        session->service->request_body_mode == MSCONNECTOR_BODY_MODE_NONE) {
        return 0;
    }
    msconnector_error_init(&error);
    if (session->service == NULL) {
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_INTERNAL;
        return -1;
    }
    success = msconnector_runtime_transaction_append_request_body_chunk(
        session->transaction, frame->payload, frame->payload_size, &error);
    traefik_engine_set_allow_phase(decision, MSCONNECTOR_PHASE_REQUEST_BODY);
    if (success != 1) {
        *result_code = traefik_engine_result_for_runtime_error(&error);
        return -1;
    }
    return 1;
}

static int traefik_engine_handle_request_eos(traefik_engine_session *session,
    const traefik_engine_frame *frame, msconnector_decision *decision,
    uint8_t *result_code)
{
    msconnector_error error;
    int success;

    if (session == NULL || frame == NULL || decision == NULL ||
        result_code == NULL || !session->begun || session->finished ||
        session->destroyed || session->request_eos || frame->payload_size != 0U) {
        return 0;
    }
    if (session->service->request_body_mode == MSCONNECTOR_BODY_MODE_NONE) {
        traefik_engine_set_allow_phase(decision, MSCONNECTOR_PHASE_REQUEST_BODY);
        session->request_eos = 1;
        return 1;
    }
    if (session->terminal) {
        return 0;
    }
    msconnector_error_init(&error);
    if (session->service == NULL) {
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_INTERNAL;
        return -1;
    }
    success = msconnector_runtime_transaction_finish_request_body(
        session->transaction, decision, &error);
    if (success != 1) {
        *result_code = traefik_engine_result_for_runtime_error(&error);
        return -1;
    }
    session->request_eos = 1;
    traefik_engine_record_decision(session, decision);
    return 1;
}

static int traefik_engine_handle_response_headers(
    traefik_engine_session *session, const traefik_engine_frame *frame,
    msconnector_decision *decision, uint8_t *result_code)
{
    traefik_engine_response_input input;
    msconnector_error error;
    int success;
    int response_status;

    if (session == NULL || frame == NULL || decision == NULL ||
        result_code == NULL || !session->begun || session->finished ||
        session->destroyed || session->terminal || !session->request_eos ||
        session->response_headers || frame->payload_size == 0U ||
        !traefik_engine_parse_response_headers(frame->payload,
            frame->payload_size, &input)) {
        return 0;
    }
    msconnector_error_init(&error);
    if (session->service == NULL) {
        traefik_engine_response_input_free(&input);
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_INTERNAL;
        return -1;
    }
    success = msconnector_runtime_transaction_process_response_headers(
        session->transaction, &input.response, decision, &error);
    response_status = input.response.status;
    traefik_engine_response_input_free(&input);
    if (success != 1) {
        *result_code = traefik_engine_result_for_runtime_error(&error);
        return -1;
    }
    session->response_headers = 1;
    session->response_status = response_status;
    traefik_engine_record_decision(session, decision);
    return 1;
}

static int traefik_engine_handle_response_chunk(traefik_engine_session *session,
    const traefik_engine_frame *frame, msconnector_decision *decision,
    uint8_t *result_code)
{
    msconnector_error error;
    int success;

    if (session == NULL || session->service == NULL ||
        frame == NULL || decision == NULL ||
        result_code == NULL || !session->begun || session->finished ||
        session->destroyed || session->terminal || !session->response_headers ||
        session->response_eos ||
        frame->payload_size > TRAEFIK_ENGINE_PROTOCOL_MAX_CHUNK ||
        session->service->response_body_mode == MSCONNECTOR_BODY_MODE_NONE) {
        return 0;
    }
    msconnector_error_init(&error);
    if (session->service == NULL) {
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_INTERNAL;
        return -1;
    }
    success = msconnector_runtime_transaction_append_response_body_chunk(
        session->transaction, frame->payload, frame->payload_size, &error);
    traefik_engine_set_allow_phase(decision, MSCONNECTOR_PHASE_RESPONSE_BODY);
    if (success != 1) {
        *result_code = traefik_engine_result_for_runtime_error(&error);
        return -1;
    }
    return 1;
}

static int traefik_engine_handle_response_eos(traefik_engine_session *session,
    const traefik_engine_frame *frame, msconnector_decision *decision,
    uint8_t *result_code)
{
    msconnector_error error;
    int success;

    if (session == NULL || frame == NULL || decision == NULL ||
        result_code == NULL || !session->begun || session->finished ||
        session->destroyed || !session->response_headers ||
        session->response_eos || frame->payload_size != 0U) {
        return 0;
    }
    if (session->terminal) {
        return 0;
    }
    msconnector_error_init(&error);
    if (session->service == NULL) {
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_INTERNAL;
        return -1;
    }
    success = msconnector_runtime_transaction_finish_response_body(
        session->transaction, decision, &error);
    if (success != 1) {
        *result_code = traefik_engine_result_for_runtime_error(&error);
        return -1;
    }
    /* The wire result has no native body-limit discriminator. Sending this
     * as an ordinary deny would let a committed Safe response acknowledge it
     * as log-only. Keep native Reject on the typed engine-failure path before
     * serialization; genuine EOS rules retain their normal rule outcome. */
    if (msconnector_decision_is_body_limit(decision) &&
        (session->response_headers_sent || session->response_body_started)) {
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_RUNTIME;
        return -1;
    }
    session->response_eos = 1;
    traefik_engine_record_decision(session, decision);
    return 1;
}

static int traefik_engine_handle_response_commit(traefik_engine_session *session,
    const traefik_engine_frame *frame, msconnector_decision *decision,
    uint8_t *result_code)
{
    unsigned char headers_sent;
    unsigned char body_started;
    msconnector_error error;
    int success;

    if (session == NULL || frame == NULL || decision == NULL ||
        result_code == NULL || !session->begun || session->finished ||
        session->destroyed || (!session->response_headers && !session->terminal) ||
        frame->payload_size != 2U) {
        return 0;
    }
    headers_sent = frame->payload[0];
    body_started = frame->payload[1];
    if (headers_sent > 1U || body_started > 1U ||
        (session->response_headers_sent && !headers_sent) ||
        (session->response_body_started && !body_started)) {
        return 0;
    }
    if (session->service == NULL) {
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_INTERNAL;
        return -1;
    }
    msconnector_error_init(&error);
    success = msconnector_runtime_transaction_set_response_commit_state_checked(
        session->transaction, headers_sent != 0U, body_started != 0U, &error);
    if (success != 1) {
        *result_code = traefik_engine_result_for_runtime_error(&error);
        return -1;
    }
    session->response_headers_sent = headers_sent != 0U;
    session->response_body_started = body_started != 0U;
    traefik_engine_set_allow_phase(decision, MSCONNECTOR_PHASE_RESPONSE_HEADERS);
    return 1;
}

static int traefik_engine_handle_finish(traefik_engine_session *session,
    const traefik_engine_frame *frame, msconnector_decision *decision,
    uint8_t *result_code)
{
    msconnector_error error;
    int success;

    if (session == NULL || frame == NULL || decision == NULL ||
        result_code == NULL || !session->begun || session->finished ||
        session->destroyed || frame->payload_size != 0U ||
        (!session->terminal && !session->request_eos) ||
        (!session->terminal && session->response_headers && !session->response_eos)) {
        return 0;
    }
    msconnector_error_init(&error);
    if (session->service == NULL) {
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_INTERNAL;
        return -1;
    }
    success = msconnector_runtime_transaction_finish(session->transaction, &error);
    traefik_engine_set_allow_phase(decision, MSCONNECTOR_PHASE_LOGGING);
    if (success != 1) {
        *result_code = traefik_engine_result_for_runtime_error(&error);
        return -1;
    }
    session->finished = 1;
    return 1;
}

static int traefik_engine_parse_outcome(const traefik_engine_frame *frame,
    uint8_t *action, uint8_t *flags, uint16_t *visible_status)
{
    if (frame == NULL || action == NULL || flags == NULL ||
        visible_status == NULL || frame->payload_size != 4U) {
        return 0;
    }
    *action = frame->payload[0];
    *flags = frame->payload[1];
    *visible_status = traefik_engine_read_u16(frame->payload + 2U);
    return *action <= MSCONNECTOR_DECISION_KIND_UNSUPPORTED &&
        (*flags & ~TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED) == 0U;
}

/* A late outcome must belong to this session's still-pending P4 decision.
 * Only Strict on an explicitly decoded HTTP/1 request can acknowledge an
 * executed connection abort. The peer sends no transaction/rule/run override. */
static int traefik_engine_valid_late_outcome(
    const traefik_engine_session *session, enum msconnector_phase4_mode mode,
    uint8_t action, uint8_t flags, uint16_t visible_status)
{
    if (session == NULL || !session->begun || session->finished ||
        session->destroyed || !session->pending_result.pending_disruptive ||
        session->pending_result.pending_phase != MSCONNECTOR_PHASE_RESPONSE_BODY ||
        !(session->response_headers_sent || session->response_body_started) ||
        session->response_status <= 0 ||
        visible_status != (uint16_t)session->response_status) {
        return 0;
    }
    if (action == MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT) {
        return mode == MSCONNECTOR_PHASE4_MODE_STRICT && session->request_is_http1 &&
            flags == TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED;
    }
    return (mode == MSCONNECTOR_PHASE4_MODE_OFF || mode == MSCONNECTOR_PHASE4_MODE_SAFE) &&
        action == MSCONNECTOR_DECISION_KIND_LOG_ONLY && flags == 0U;
}

static int traefik_engine_handle_late_outcome(traefik_engine_session *session,
    uint8_t action, uint8_t flags, uint16_t visible_status,
    msconnector_decision *decision, uint8_t *result_code)
{
    msconnector_error error;
    int aborted = action == MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT;
    if (session->service == NULL ||
        !traefik_engine_valid_late_outcome(session,
            msconnector_runtime_phase4_mode(session->service->runtime),
            action, flags, visible_status)) {
        return 0;
    }
    session->pending_decision.late_intervention = 1;
    msconnector_error_init(&error);
    if (traefik_engine_record_host_outcome(session,
            aborted ? MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION :
                MSCONNECTOR_DECISION_ACTION_LOG_ONLY,
            (int)visible_status, aborted ? "connection_aborted" : "log_only",
            aborted, &error) != 1) {
        *result_code = traefik_engine_result_for_runtime_error(&error);
        return -1;
    }
    if (aborted) {
        *decision = session->pending_decision;
        decision->kind = MSCONNECTOR_DECISION_KIND_CONNECTION_ABORT;
        decision->http_status = (int)visible_status;
    } else {
        traefik_engine_set_allow_phase(decision, MSCONNECTOR_PHASE_RESPONSE_BODY);
        decision->kind = MSCONNECTOR_DECISION_KIND_LOG_ONLY;
    }
    decision->late_intervention = 1;
    session->pending_result.pending_disruptive = 0;
    return 1;
}

static int traefik_engine_handle_outcome(traefik_engine_session *session,
    const traefik_engine_frame *frame, msconnector_decision *decision,
    uint8_t *result_code)
{
    uint8_t action;
    uint8_t flags;
    uint16_t visible_status;
    msconnector_error error;

    if (session == NULL || frame == NULL || decision == NULL ||
        result_code == NULL || !session->begun || session->destroyed ||
        !session->pending_result.pending_disruptive || !traefik_engine_parse_outcome(frame,
            &action, &flags, &visible_status)) {
        return 0;
    }
    if (session->pending_result.pending_phase == MSCONNECTOR_PHASE_RESPONSE_BODY &&
        (session->response_headers_sent || session->response_body_started)) {
        return traefik_engine_handle_late_outcome(session, action, flags,
            visible_status, decision, result_code);
    }
    if (action != session->pending_result.pending_action ||
        flags != TRAEFIK_ENGINE_PROTOCOL_OUTCOME_HOST_ACTION_APPLIED ||
        visible_status != session->pending_result.pending_status) {
        return 0;
    }
    msconnector_error_init(&error);
    if (traefik_engine_record_host_outcome(session,
            traefik_engine_host_action(action), (int)visible_status,
            "http_status", 0, &error) != 1) {
        *result_code = traefik_engine_result_for_runtime_error(&error);
        return -1;
    }
    *decision = session->pending_decision;
    session->pending_result.pending_disruptive = 0;
    return 1;
}

static int traefik_engine_handle_destroy(traefik_engine_session *session,
    const traefik_engine_frame *frame, msconnector_decision *decision,
    uint8_t *result_code)
{
    if (session == NULL || frame == NULL || decision == NULL ||
        result_code == NULL || !session->begun || !session->finished ||
        session->destroyed || frame->payload_size != 0U) {
        return 0;
    }
    traefik_engine_session_destroy(session);
    if (!session->destroyed) {
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_INTERNAL;
        return -1;
    }
    traefik_engine_set_allow_phase(decision, MSCONNECTOR_PHASE_LOGGING);
    return 1;
}

static int traefik_engine_dispatch(traefik_engine_session *session,
    const traefik_engine_frame *frame, msconnector_decision *decision,
    uint8_t *result_code)
{
    int handled;
    if (frame == NULL || decision == NULL || result_code == NULL ||
        !traefik_engine_is_command_opcode(frame->opcode)) {
        return 0;
    }
    *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_STATE;
    msconnector_decision_init(decision);
    if (session != NULL && session->failed) {
        *result_code = session->failure_result;
        return -1;
    }
    switch (frame->opcode) {
    case TRAEFIK_ENGINE_PROTOCOL_BEGIN:
        handled = traefik_engine_handle_begin(session, frame, decision, result_code);
        break;
    case TRAEFIK_ENGINE_PROTOCOL_REQUEST_CHUNK:
        handled = traefik_engine_handle_request_chunk(session, frame, decision,
            result_code);
        break;
    case TRAEFIK_ENGINE_PROTOCOL_REQUEST_EOS:
        handled = traefik_engine_handle_request_eos(session, frame, decision,
            result_code);
        break;
    case TRAEFIK_ENGINE_PROTOCOL_RESPONSE_HEADERS:
        handled = traefik_engine_handle_response_headers(session, frame, decision,
            result_code);
        break;
    case TRAEFIK_ENGINE_PROTOCOL_RESPONSE_CHUNK:
        handled = traefik_engine_handle_response_chunk(session, frame, decision,
            result_code);
        break;
    case TRAEFIK_ENGINE_PROTOCOL_RESPONSE_EOS:
        handled = traefik_engine_handle_response_eos(session, frame, decision,
            result_code);
        break;
    case TRAEFIK_ENGINE_PROTOCOL_RESPONSE_COMMIT:
        handled = traefik_engine_handle_response_commit(session, frame, decision,
            result_code);
        break;
    case TRAEFIK_ENGINE_PROTOCOL_FINISH:
        handled = traefik_engine_handle_finish(session, frame, decision, result_code);
        break;
    case TRAEFIK_ENGINE_PROTOCOL_DESTROY:
        handled = traefik_engine_handle_destroy(session, frame, decision,
            result_code);
        break;
    case TRAEFIK_ENGINE_PROTOCOL_OUTCOME:
        handled = traefik_engine_handle_outcome(session, frame, decision,
            result_code);
        break;
    default:
        return 0;
    }
    if (handled == 1 && (decision->kind == MSCONNECTOR_DECISION_KIND_ERROR ||
        decision->kind == MSCONNECTOR_DECISION_KIND_UNSUPPORTED)) {
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_RUNTIME;
        handled = -1;
    }
    if (handled == 1) {
        *result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_OK;
    } else if (session != NULL && handled < 0 && !session->failed) {
        session->failed = 1;
        session->terminal = 1;
        session->failure_result = *result_code;
        session->pending_result.pending_disruptive = 0;
        msconnector_decision_init(decision);
        memset(&session->pending_decision, 0, sizeof(session->pending_decision));
    }
    return handled;
}

static void traefik_engine_record_transport_failure(
    traefik_engine_session *session, int cause)
{
    msconnector_error error;
    if (session == NULL || session->transaction == NULL || session->finished ||
        session->destroyed || session->service == NULL) {
        return;
    }
    msconnector_error_init(&error);
    if (cause == 0 || cause == ECONNRESET || cause == EPIPE) {
        (void)msconnector_runtime_transaction_cancel(session->transaction, 0, &error);
    } else if (cause == ETIMEDOUT) {
        (void)msconnector_runtime_transaction_timeout(session->transaction, &error);
    } else {
        (void)msconnector_runtime_transaction_fail(session->transaction,
            cause == EPROTO ? MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL :
                MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, &error);
    }
}

static int traefik_engine_process_frame(traefik_engine_session *session,
    int socket_fd, traefik_engine_frame *frame)
{
    msconnector_decision decision;
    uint8_t result_code = TRAEFIK_ENGINE_PROTOCOL_RESULT_PROTOCOL;
    int handled;
    int received;

    if (session == NULL || frame == NULL) {
        return 0;
    }
    received = traefik_engine_receive_frame(socket_fd, frame);
    if (received != 1) {
        traefik_engine_record_transport_failure(session, received == 0 ? 0 : errno);
        return 0;
    }
    handled = traefik_engine_dispatch(session, frame, &decision, &result_code);
    if (handled == 0) {
        result_code = frame->opcode == TRAEFIK_ENGINE_PROTOCOL_BEGIN ||
            !traefik_engine_is_command_opcode(frame->opcode)
            ? TRAEFIK_ENGINE_PROTOCOL_RESULT_PROTOCOL
            : TRAEFIK_ENGINE_PROTOCOL_RESULT_STATE;
        msconnector_decision_init(&decision);
    }
    if (handled <= 0) {
        traefik_engine_record_transport_failure(session, handled == 0 ? EPROTO : EIO);
    }
    if (!traefik_engine_send_result(socket_fd, frame->opcode, result_code,
            session, &decision)) {
        traefik_engine_record_transport_failure(session, errno == 0 ? EIO : errno);
        return 0;
    }
    return handled == 1 && frame->opcode != TRAEFIK_ENGINE_PROTOCOL_DESTROY;
}

static void traefik_engine_process_connection(traefik_engine_service *service,
    int socket_fd)
{
    traefik_engine_session session;
    traefik_engine_frame frame;

    memset(&session, 0, sizeof(session));
    memset(&frame, 0, sizeof(frame));
    session.service = service;
    while (traefik_engine_process_frame(&session, socket_fd, &frame)) {
        traefik_engine_frame_reset(&frame);
    }
    traefik_engine_frame_reset(&frame);
    traefik_engine_session_destroy(&session);
}

static void traefik_engine_finalize_service(traefik_engine_service *service)
{
    if (service == NULL) {
        return;
    }
    msconnector_runtime_destroy(&service->runtime);
    (void)pthread_cond_destroy(&service->workers_idle);
    (void)pthread_mutex_destroy(&service->worker_lock);
    free(service->worker_slots);
    free(service);
}

static void *traefik_engine_worker(void *argument)
{
    traefik_engine_worker_arg *worker = argument;
    traefik_engine_service *service;
    traefik_engine_worker_slot *slot;
    int socket_fd;
    int finalize_now = 0;

    if (worker == NULL) {
        return NULL;
    }
    service = worker->service;
    if (service == NULL || worker->slot == NULL) {
        free(worker);
        return NULL;
    }
    socket_fd = worker->socket_fd;
    slot = worker->slot;
    /* The slot remains owned by this worker until cleanup; never look up the
     * descriptor again after close, avoiding fd-reuse confusion. */
    free(worker);
    traefik_engine_process_connection(service, socket_fd);
    if (pthread_mutex_lock(&service->worker_lock) == 0) {
        /* Keep close and slot invalidation under the same lock as admission
         * and shutdown. A newly reused numeric FD can never be observed via
         * this slot after the worker releases the lock. */
        (void)close(socket_fd);
        slot->socket_fd = -1;
        slot->in_use = 0;
        if (service->worker_count > 0U) {
            --service->worker_count;
        }
        if (service->worker_count == 0U) {
            (void)pthread_cond_broadcast(&service->workers_idle);
        }
        finalize_now = service->cleanup_pending && service->worker_count == 0U;
        (void)pthread_mutex_unlock(&service->worker_lock);
        if (finalize_now) {
            traefik_engine_finalize_service(service);
        }
    }
    return NULL;
}

typedef enum traefik_engine_worker_start_result {
    TRAEFIK_ENGINE_WORKER_STARTED = 1,
    TRAEFIK_ENGINE_WORKER_CAPACITY = 0,
    TRAEFIK_ENGINE_WORKER_ERROR = -1,
    TRAEFIK_ENGINE_WORKER_SHORTAGE = -2
} traefik_engine_worker_start_result;

static traefik_engine_worker_start_result traefik_engine_start_worker(
    traefik_engine_service *service,
    int socket_fd)
{
    traefik_engine_worker_arg *worker;
    traefik_engine_worker_slot *slot = NULL;
    pthread_t thread;
    int thread_created;

    if (service == NULL || service->worker_slots == NULL) {
        return TRAEFIK_ENGINE_WORKER_ERROR;
    }
    if (pthread_mutex_lock(&service->worker_lock) != 0) {
        return TRAEFIK_ENGINE_WORKER_ERROR;
    }
    if (service->worker_count >= service->max_workers) {
        (void)pthread_mutex_unlock(&service->worker_lock);
        return TRAEFIK_ENGINE_WORKER_CAPACITY;
    }
    for (size_t index = 0U; index < service->max_workers; ++index) {
        if (!service->worker_slots[index].in_use) {
            slot = &service->worker_slots[index];
            slot->in_use = 1;
            slot->socket_fd = socket_fd;
            ++service->worker_count;
            break;
        }
    }
    (void)pthread_mutex_unlock(&service->worker_lock);
    if (slot == NULL) {
        return TRAEFIK_ENGINE_WORKER_ERROR;
    }
    worker = calloc(1U, sizeof(*worker));
    if (worker == NULL) {
        if (pthread_mutex_lock(&service->worker_lock) == 0) {
            slot->in_use = 0;
            slot->socket_fd = -1;
            --service->worker_count;
            (void)pthread_mutex_unlock(&service->worker_lock);
        }
        return TRAEFIK_ENGINE_WORKER_SHORTAGE;
    }
    worker->service = service;
    worker->slot = slot;
    worker->socket_fd = socket_fd;
    thread_created = pthread_create(&thread, NULL, traefik_engine_worker, worker);
    if (thread_created != 0) {
        if (pthread_mutex_lock(&service->worker_lock) == 0) {
            --service->worker_count;
            slot->in_use = 0;
            slot->socket_fd = -1;
            if (service->worker_count == 0U) {
                (void)pthread_cond_broadcast(&service->workers_idle);
            }
            (void)pthread_mutex_unlock(&service->worker_lock);
        }
        free(worker);
        return TRAEFIK_ENGINE_WORKER_SHORTAGE;
    }
    (void)pthread_detach(thread);
    return TRAEFIK_ENGINE_WORKER_STARTED;
}

static char *traefik_engine_trim(char *text)
{
    char *end;
    while (*text == ' ' || *text == '\t' || *text == '\r' || *text == '\n') {
        ++text;
    }
    end = text + strlen(text);
    while (end > text && (end[-1] == ' ' || end[-1] == '\t' ||
        end[-1] == '\r' || end[-1] == '\n')) {
        --end;
    }
    *end = '\0';
    return text;
}

/* Require explicit streamable body modes; events are host-confirmed via OUTCOME. */
static int traefik_engine_config_line_sets_body_mode(char *line,
    int *request_body_mode_seen, int *response_body_mode_seen)
{
    char *key;
    char *separator;
    const char *value;

    if (line == NULL || request_body_mode_seen == NULL ||
        response_body_mode_seen == NULL) {
        return 0;
    }
    key = traefik_engine_trim(line);
    if (*key == '\0' || *key == '#') {
        return 1;
    }
    separator = strchr(key, '=');
    if (separator == NULL) {
        return 1;
    }
    *separator = '\0';
    value = traefik_engine_trim(separator + 1);
    key = traefik_engine_trim(key);
    if (strcmp(key, "request_body_mode") == 0) {
        if (strcmp(value, "none") != 0 && strcmp(value, "streaming") != 0) {
            return 0;
        }
        *request_body_mode_seen = 1;
    } else if (strcmp(key, "response_body_mode") == 0) {
        if (strcmp(value, "none") != 0 && strcmp(value, "streaming") != 0) {
            return 0;
        }
        *response_body_mode_seen = 1;
    }
    return 1;
}

static int traefik_engine_config_supports_service(const char *config_path)
{
    FILE *stream;
    char line[TRAEFIK_ENGINE_CONFIG_LINE_MAX];
    int request_body_mode_seen = 0;
    int response_body_mode_seen = 0;

    if (config_path == NULL || config_path[0] == '\0') {
        return 0;
    }
    stream = fopen(config_path, "r");
    if (stream == NULL) {
        return 0;
    }
    while (fgets(line, sizeof(line), stream) != NULL) {
        size_t length = strlen(line);
        if (length == sizeof(line) - 1U && line[length - 1U] != '\n') {
            (void)fclose(stream);
            return 0;
        }
        if (!traefik_engine_config_line_sets_body_mode(line,
                &request_body_mode_seen, &response_body_mode_seen)) {
            (void)fclose(stream);
            return 0;
        }
    }
    if (ferror(stream)) {
        (void)fclose(stream);
        return 0;
    }
    (void)fclose(stream);
    return request_body_mode_seen && response_body_mode_seen;
}

static int traefik_engine_check_config(const char *config_path)
{
    char error[256];
    if (!traefik_engine_config_supports_service(config_path)) {
        return 0;
    }
    memset(error, 0, sizeof(error));
    return msconnector_runtime_config_check("traefik", config_path, error,
        sizeof(error));
}

static int traefik_engine_path_is_absolute(const char *path)
{
    return path != NULL && path[0] == '/';
}

static int traefik_engine_directory_is_current_user_private(
    const struct stat *path_stat)
{
    return path_stat != NULL && S_ISDIR(path_stat->st_mode) &&
        path_stat->st_uid == geteuid() && (path_stat->st_mode & 07777) == 0700;
}

static int traefik_engine_private_directory_is_safe(const char *path)
{
    char canonical[PATH_MAX];
    struct stat path_stat;

    if (!traefik_engine_path_is_absolute(path) || realpath(path, canonical) == NULL ||
        strcmp(path, canonical) != 0 || lstat(path, &path_stat) != 0 ||
        !traefik_engine_directory_is_current_user_private(&path_stat)) {
        return 0;
    }
    return msconnector_runtime_private_directory_ancestors_are_safe(path);
}

static int traefik_engine_socket_parent_is_safe(const char *socket_path)
{
    char parent[sizeof(((struct sockaddr_un *)0)->sun_path)];
    char *separator;
    size_t path_size;

    if (!traefik_engine_path_is_absolute(socket_path)) {
        return 0;
    }
    path_size = strlen(socket_path);
    if (path_size == 0U || path_size >= sizeof(parent)) {
        return 0;
    }
    memcpy(parent, socket_path, path_size + 1U);
    separator = strrchr(parent, '/');
    if (separator == NULL || separator == parent) {
        return 0;
    }
    *separator = '\0';
    return traefik_engine_private_directory_is_safe(parent);
}

/*
 * Verify that a connection made through socket_path reaches socket_fd itself.
 *
 * bind(2) only reports that the listener owns its descriptor; it does not
 * atomically prove that a subsequent pathname lookup still reaches that
 * descriptor.  Before publishing the listener, compare the pathname identity
 * on both sides of a local probe connection and require the accepted peer to
 * be this process.  That makes a replacement between bind() and identity
 * capture fail closed instead of recording the replacement as service-owned.
 */
#if defined(__linux__)
static int traefik_engine_connect_self_probe(int client, const char *socket_path)
{
    struct sockaddr_un address;
    struct pollfd probe;
    socklen_t connection_error_size;
    int connection_error;
    int flags;
    size_t path_size;

    if (client < 0 || !traefik_engine_path_is_absolute(socket_path)) {
        return 0;
    }
    path_size = strlen(socket_path);
    if (path_size == 0U || path_size >= sizeof(address.sun_path)) {
        return 0;
    }
    flags = fcntl(client, F_GETFL, 0);
    if (flags < 0 || fcntl(client, F_SETFL, flags | O_NONBLOCK) != 0) {
        return 0;
    }
    memset(&address, 0, sizeof(address));
    address.sun_family = AF_UNIX;
    memcpy(address.sun_path, socket_path, path_size + 1U);
    if (connect(client, (const struct sockaddr *)&address, sizeof(address)) == 0) {
        return 1;
    }
    if (errno != EINPROGRESS) {
        return 0;
    }
    memset(&probe, 0, sizeof(probe));
    probe.fd = client;
    probe.events = POLLOUT;
    if (poll(&probe, 1U, TRAEFIK_ENGINE_ACCEPT_POLL_MILLISECONDS) <= 0) {
        return 0;
    }
    connection_error = 0;
    connection_error_size = sizeof(connection_error);
    return getsockopt(client, SOL_SOCKET, SO_ERROR, &connection_error,
        &connection_error_size) == 0 && connection_error_size ==
        sizeof(connection_error) && connection_error == 0;
}

static int traefik_engine_accepts_self_probe(int socket_fd)
{
    struct ucred credentials;
    socklen_t credentials_size;
    int accepted;
    size_t accepted_count = 0U;

    while (accepted_count <= TRAEFIK_ENGINE_LISTEN_BACKLOG) {
        accepted = accept(socket_fd, NULL, NULL);
        if (accepted < 0) {
            if (errno == EINTR) {
                continue;
            }
            return 0;
        }
        ++accepted_count;
        memset(&credentials, 0, sizeof(credentials));
        credentials_size = sizeof(credentials);
        if (getsockopt(accepted, SOL_SOCKET, SO_PEERCRED, &credentials,
                &credentials_size) == 0 && credentials_size ==
                sizeof(credentials) && credentials.pid == getpid() &&
            credentials.uid == geteuid()) {
            (void)close(accepted);
            return 1;
        }
        (void)close(accepted);
    }
    return 0;
}
#endif

static int traefik_engine_listener_accepts_self_probe(int socket_fd,
    const char *socket_path)
{
#if defined(__linux__)
    int client;
    int result;

    if (socket_fd < 0 || !traefik_engine_path_is_absolute(socket_path)) {
        return 0;
    }
    client = socket(AF_UNIX, SOCK_STREAM, 0);
    if (client < 0) {
        return 0;
    }
    result = traefik_engine_connect_self_probe(client, socket_path) &&
        traefik_engine_accepts_self_probe(socket_fd);
    (void)close(client);
    return result;
#else
    (void)socket_fd;
    (void)socket_path;
    return 0;
#endif
}

static int traefik_engine_capture_bound_socket_identity(int socket_fd,
    const char *socket_path, traefik_engine_socket_identity *identity)
{
    struct stat initial;
    struct stat path;

    if (socket_fd < 0 || socket_path == NULL || identity == NULL ||
        lstat(socket_path, &initial) != 0 || !S_ISSOCK(initial.st_mode) ||
        initial.st_uid != geteuid() ||
        !traefik_engine_listener_accepts_self_probe(socket_fd, socket_path) ||
        !TRAEFIK_ENGINE_LISTENER_POST_PROBE_CHECK(socket_path) ||
        lstat(socket_path, &path) != 0 || !S_ISSOCK(path.st_mode) ||
        path.st_uid != geteuid() || path.st_dev != initial.st_dev ||
        path.st_ino != initial.st_ino) {
        return 0;
    }
    identity->device = path.st_dev;
    identity->inode = path.st_ino;
    identity->owner = path.st_uid;
    identity->valid = 1;
    return 1;
}

static int traefik_engine_remove_owned_socket(const char *socket_path,
    const traefik_engine_socket_identity *identity)
{
    struct stat path;

    if (socket_path == NULL || identity == NULL || !identity->valid) {
        return 0;
    }
    if (lstat(socket_path, &path) != 0) {
        return errno == ENOENT;
    }
    if (!S_ISSOCK(path.st_mode) || path.st_dev != identity->device ||
        path.st_ino != identity->inode || path.st_uid != identity->owner) {
        return 0;
    }
    return unlink(socket_path) == 0 || errno == ENOENT;
}

static int traefik_engine_create_listener(const char *socket_path,
    traefik_engine_socket_identity *identity)
{
    struct sockaddr_un address;
    struct stat existing;
    int socket_fd;
    size_t path_size;
    int flags;

    if (!traefik_engine_path_is_absolute(socket_path) || identity == NULL ||
        !traefik_engine_socket_parent_is_safe(socket_path)) {
        return -1;
    }
    memset(identity, 0, sizeof(*identity));
    path_size = strlen(socket_path);
    if (path_size == 0U || path_size >= sizeof(address.sun_path) ||
        lstat(socket_path, &existing) == 0 || errno != ENOENT) {
        return -1;
    }
    if (!TRAEFIK_ENGINE_LISTENER_PRE_BIND_CHECK(socket_path)) {
        return -1;
    }
    socket_fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (socket_fd < 0) {
        return -1;
    }
    flags = fcntl(socket_fd, F_GETFL, 0);
    if (flags < 0 || fcntl(socket_fd, F_SETFL, flags | O_NONBLOCK) != 0) {
        (void)close(socket_fd);
        return -1;
    }
    memset(&address, 0, sizeof(address));
    address.sun_family = AF_UNIX;
    memcpy(address.sun_path, socket_path, path_size + 1U);
    if (bind(socket_fd, (const struct sockaddr *)&address, sizeof(address)) != 0) {
        (void)close(socket_fd);
        return -1;
    }
    /* The socket pathname is reachable only through the current-user-owned
     * exact-0700 parent verified above. Do not use a process-global umask or
     * path-based chmod: neither adds cross-UID access control at this boundary. */
    if (!TRAEFIK_ENGINE_LISTENER_POST_BIND_CHECK(socket_path) ||
        listen(socket_fd, TRAEFIK_ENGINE_LISTEN_BACKLOG) != 0 ||
        !traefik_engine_capture_bound_socket_identity(socket_fd, socket_path,
            identity)) {
        (void)close(socket_fd);
        (void)traefik_engine_remove_owned_socket(socket_path, identity);
        return -1;
    }
    return socket_fd;
}

static void traefik_engine_shutdown_active_workers_locked(
    const traefik_engine_service *service)
{
    if (service == NULL || service->worker_slots == NULL) {
        return;
    }
    for (size_t index = 0U; index < service->max_workers; ++index) {
        if (service->worker_slots[index].in_use &&
            service->worker_slots[index].socket_fd >= 0) {
            (void)shutdown(service->worker_slots[index].socket_fd, SHUT_RDWR);
        }
    }
}

static void traefik_engine_wait_for_workers(traefik_engine_service *service,
    int shutdown_workers)
{
    struct timespec deadline;
    if (service == NULL || pthread_mutex_lock(&service->worker_lock) != 0) {
        return;
    }
    /* Stop/error cleanup wakes bounded workers immediately. A normal
     * max-connections test completion first permits in-flight frames to end,
     * then uses the same bounded cancellation path on drain expiry. */
    if (shutdown_workers) {
        traefik_engine_shutdown_active_workers_locked(service);
    }
    if (clock_gettime(CLOCK_REALTIME, &deadline) != 0) {
        (void)pthread_mutex_unlock(&service->worker_lock);
        return;
    }
    deadline.tv_sec += TRAEFIK_ENGINE_SOCKET_TIMEOUT_SECONDS;
    while (service->worker_count > 0U) {
        int waited = pthread_cond_timedwait(&service->workers_idle,
            &service->worker_lock, &deadline);
        if (waited != 0) {
            traefik_engine_shutdown_active_workers_locked(service);
            break;
        }
    }
    (void)pthread_mutex_unlock(&service->worker_lock);
}

/* Too few descriptors, threads or memory: keep the listener and pause. */
static void traefik_engine_report_shortage(const char *stage,
    unsigned int *shortages)
{
    if (msconnector_accept_shortage_should_log(shortages)) {
        (void)fprintf(stderr,
            "traefik engine service: temporary resource shortage stage=%s\n",
            stage);
    }
    msconnector_accept_pause();
}

/* Returns 1 when the listener stays usable after a failed accept(). */
static int traefik_engine_accept_may_continue(int error_number,
    unsigned int *shortages)
{
    if (msconnector_accept_error_is_shortage(error_number)) {
        traefik_engine_report_shortage("listener_accept", shortages);
        return 1;
    }
    return msconnector_accept_error_is_transient(error_number);
}

/* Returns 1 when only this connection is lost and the service continues. */
static int traefik_engine_worker_may_continue(
    traefik_engine_worker_start_result worker_result, unsigned int *shortages)
{
    if (worker_result == TRAEFIK_ENGINE_WORKER_SHORTAGE) {
        traefik_engine_report_shortage("worker_start", shortages);
        return 1;
    }
    /* Full capacity is normal backpressure, not listener failure. */
    return worker_result == TRAEFIK_ENGINE_WORKER_CAPACITY;
}

static int traefik_engine_serve_connections(int listener,
    traefik_engine_service *service, size_t max_connections,
    size_t *accepted_connections, const char **failure_stage)
{
    if (listener < 0 || service == NULL || accepted_connections == NULL ||
        failure_stage == NULL) {
        return 0;
    }
    unsigned int shortages = 0U;

    while (!traefik_engine_stop_requested) {
        struct pollfd descriptor;
        int client;
        int polled;

        /* A positive CLI value is a controlled one-shot test boundary.  The
         * default zero preserves the persistent-service contract while the
         * active-worker and listen-backlog limits bound live resources. */
        if (max_connections != 0U &&
            *accepted_connections >= max_connections) {
            break;
        }

        descriptor.fd = listener;
        descriptor.events = POLLIN;
        descriptor.revents = 0;
        polled = poll(&descriptor, 1U, TRAEFIK_ENGINE_ACCEPT_POLL_MILLISECONDS);
        if (polled < 0) {
            if (errno == EINTR) {
                continue;
            }
            *failure_stage = "listener_poll";
            return 0;
        }
        if (polled == 0) {
            continue;
        }
        client = accept(listener, NULL, NULL);
        if (client < 0) {
            if (traefik_engine_accept_may_continue(errno, &shortages)) {
                continue;
            }
            *failure_stage = "listener_accept";
            return 0;
        }
        {
            traefik_engine_worker_start_result worker_result =
                traefik_engine_start_worker(service, client);
            if (worker_result != TRAEFIK_ENGINE_WORKER_STARTED) {
                (void)close(client);
                if (traefik_engine_worker_may_continue(worker_result,
                        &shortages)) {
                    continue;
                }
                *failure_stage = "worker_start";
                return 0;
            }
        }
        shortages = 0U;
        if (max_connections != 0U) {
            ++*accepted_connections;
        }
    }
    return 1;
}

static traefik_engine_service *traefik_engine_create_service_state(
    const char *config_path, const char *socket_path, size_t max_workers)
{
    traefik_engine_service *service = calloc(1U, sizeof(*service));

    if (service == NULL) {
        return NULL;
    }
    service->max_workers = max_workers == 0U ? TRAEFIK_ENGINE_DEFAULT_MAX_WORKERS
        : max_workers;
    if (service->max_workers > TRAEFIK_ENGINE_HARD_MAX_WORKERS ||
        !traefik_engine_check_config(config_path) ||
        !traefik_engine_path_is_absolute(socket_path)) {
        free(service);
        return NULL;
    }
    if (pthread_mutex_init(&service->worker_lock, NULL) != 0) {
        free(service);
        return NULL;
    }
    if (pthread_cond_init(&service->workers_idle, NULL) != 0) {
        (void)pthread_mutex_destroy(&service->worker_lock);
        free(service);
        return NULL;
    }
    service->worker_slots = calloc(service->max_workers,
        sizeof(*service->worker_slots));
    if (service->worker_slots == NULL) {
        (void)pthread_cond_destroy(&service->workers_idle);
        (void)pthread_mutex_destroy(&service->worker_lock);
        free(service);
        return NULL;
    }
    for (size_t index = 0U; index < service->max_workers; ++index) {
        service->worker_slots[index].socket_fd = -1;
    }
    return service;
}

static int traefik_engine_configure_service_runtime(
    traefik_engine_service *service,
    const char *config_path,
    char *error,
    size_t error_size,
    const char **failure_stage)
{
    if (service == NULL || error == NULL || failure_stage == NULL ||
        !msconnector_runtime_create("traefik", config_path, &service->runtime,
            error, error_size)) {
        if (failure_stage != NULL) {
            *failure_stage = "runtime_create";
        }
        return 0;
    }
    if (!msconnector_runtime_set_event_integration_mode(service->runtime,
            "native-traefik-middleware")) {
        *failure_stage = "integration_mode";
        return 0;
    }
    if (!msconnector_runtime_set_transaction_profile(service->runtime,
            msconnector_profile_registry_find("traefik-native-uds"))) {
        *failure_stage = "transaction_profile";
        return 0;
    }
    service->request_body_mode = msconnector_runtime_request_body_mode(
        service->runtime);
    service->response_body_mode = msconnector_runtime_response_body_mode(
        service->runtime);
    return 1;
}

static int traefik_engine_install_stop_handlers(void)
{
    struct sigaction action;

    memset(&action, 0, sizeof(action));
    action.sa_handler = traefik_engine_stop_handler;
    (void)sigemptyset(&action.sa_mask);
    return sigaction(SIGTERM, &action, NULL) == 0 &&
        sigaction(SIGINT, &action, NULL) == 0;
}

static int traefik_engine_complete_service(traefik_engine_service *service,
    int listener, const char *socket_path,
    const traefik_engine_socket_identity *listener_identity, int status,
    const char *failure_stage)
{
    int finalize_now = 0;

    if (listener >= 0) {
        (void)close(listener);
    }
    traefik_engine_wait_for_workers(service,
        traefik_engine_stop_requested || status != 0);
    if (listener_identity != NULL && listener_identity->valid &&
        !traefik_engine_remove_owned_socket(socket_path, listener_identity)) {
        status = 1;
        failure_stage = "socket_cleanup";
    }
    if (pthread_mutex_lock(&service->worker_lock) == 0) {
        service->cleanup_pending = 1;
        finalize_now = service->worker_count == 0U;
        (void)pthread_mutex_unlock(&service->worker_lock);
    }
    if (finalize_now) {
        traefik_engine_finalize_service(service);
    }
    if (status != 0) {
        (void)fprintf(stderr, "traefik_engine_service_failure_stage=%s\n",
            failure_stage);
    }
    return status;
}

static int traefik_engine_valid_run_id(const char *value)
{
    if (value == NULL || value[0] == '\0') {
        return 0;
    }
    for (size_t index = 0U; index < MSCONNECTOR_RUNTIME_PROVENANCE_TEXT_SIZE;
            ++index) {
        const unsigned char character = (unsigned char)value[index];
        if (character == 0U) {
            return 1;
        }
        if (!((character >= 'a' && character <= 'z') ||
                (character >= 'A' && character <= 'Z') ||
                (character >= '0' && character <= '9') || character == '_' ||
                character == '-' || character == '.' || character == ':')) {
            return 0;
        }
    }
    return 0;
}

/* Only operator-selected scalar values cross this diagnostic boundary. The
 * original successful Runtime object supplies them; no config file is reread.
 * Full provider configuration and native rule/Include loading remain separate
 * proofs. A valid run token cannot inject JSON or a second diagnostic line. */
static int traefik_engine_format_runtime_config_receipt(
    const traefik_engine_service *service, char *buffer, size_t buffer_size)
{
    msconnector_runtime_config_snapshot snapshot;
    int written;

    if (buffer == NULL || buffer_size == 0U) {
        return 0;
    }
    buffer[0] = '\0';
    if (service == NULL || !traefik_engine_valid_run_id(service->run_id) ||
        !msconnector_runtime_config_snapshot_get(service->runtime, &snapshot)) {
        return 0;
    }
    written = snprintf(buffer, buffer_size,
        "traefik_engine_runtime_config={\"schema_version\":1,"
        "\"run_id\":\"%s\",\"pid\":%ld,"
        "\"runtime_values_observed\":true,"
        "\"full_effective_config_attested\":false,"
        "\"rules_loaded_attested\":false,\"include_closure_attested\":false,"
        "\"values\":{\"enabled\":%d,\"use_error_log\":%d,"
        "\"request_body_mode\":%d,\"response_body_mode\":%d,\"phase4_mode\":%d,"
        "\"default_block_status\":%d,\"default_error_status\":%d,"
        "\"late_intervention_timeout_ms\":%zu,\"max_header_count\":%zu,"
        "\"max_header_name_size\":%zu,\"max_header_value_size\":%zu,"
        "\"max_total_header_bytes\":%zu,\"max_event_json_bytes\":%zu,"
        "\"response_companion_pending_limit\":%zu,"
        "\"response_companion_total_limit\":%zu,"
        "\"response_companion_ttl_ms\":%" PRIu64 "}}\n",
        service->run_id, (long)getpid(), snapshot.enabled, snapshot.use_error_log,
        (int)snapshot.request_body_mode, (int)snapshot.response_body_mode,
        (int)snapshot.phase4_mode, snapshot.default_block_status,
        snapshot.default_error_status, snapshot.late_intervention_timeout_ms,
        snapshot.max_header_count, snapshot.max_header_name_size,
        snapshot.max_header_value_size, snapshot.max_total_header_bytes,
        snapshot.max_event_json_bytes, snapshot.response_companion_pending_limit,
        snapshot.response_companion_total_limit, snapshot.response_companion_ttl_ms);
    if (written <= 0 || (size_t)written >= buffer_size) {
        buffer[0] = '\0';
        return 0;
    }
    return written;
}

static int traefik_engine_write_runtime_config_receipt(
    const traefik_engine_service *service, FILE *stream)
{
    char buffer[2048];
    int size;

    if (service == NULL || stream == NULL) {
        return 0;
    }
    if (service->run_id[0] == '\0') {
        return 1;
    }
    size = traefik_engine_format_runtime_config_receipt(service, buffer, sizeof(buffer));
    return size > 0 && fwrite(buffer, 1U, (size_t)size, stream) == (size_t)size &&
        fflush(stream) == 0;
}

static int traefik_engine_serve(const char *config_path, const char *socket_path,
    size_t max_connections, size_t max_workers, const char *run_id)
{
    traefik_engine_service *service;
    char error[256];
    int listener = -1;
    size_t accepted_connections = 0U;
    int status = 1;
    traefik_engine_socket_identity listener_identity;
    const char *failure_stage = "initialization";

    if (run_id != NULL && !traefik_engine_valid_run_id(run_id)) {
        return 1;
    }
    service = traefik_engine_create_service_state(config_path, socket_path,
        max_workers);
    if (service == NULL) {
        return 1;
    }
    if (run_id != NULL) {
        memcpy(service->run_id, run_id, strlen(run_id) + 1U);
    }
    memset(error, 0, sizeof(error));
    memset(&listener_identity, 0, sizeof(listener_identity));
    if (!traefik_engine_configure_service_runtime(service, config_path, error,
            sizeof(error), &failure_stage)) {
        return traefik_engine_complete_service(service, listener, socket_path,
            &listener_identity, status, failure_stage);
    }
    if (!traefik_engine_write_runtime_config_receipt(service, stdout)) {
        return traefik_engine_complete_service(service, listener, socket_path,
            &listener_identity, status, "runtime_config_receipt");
    }
    if (!traefik_engine_install_stop_handlers()) {
        failure_stage = "signal_setup";
    } else {
        /* create_listener requires a private 0700 parent before bind(), so no
         * process-global umask state is needed for the listener boundary. */
        listener = traefik_engine_create_listener(socket_path, &listener_identity);
        if (listener < 0) {
            failure_stage = "socket_listener";
        } else {
            (void)printf("traefik_engine_service=ready\n");
            (void)printf("socket=%s\n", socket_path);
            (void)fflush(stdout);
            if (traefik_engine_serve_connections(listener, service,
                    max_connections, &accepted_connections, &failure_stage)) {
                status = 0;
            }
        }
    }
    return traefik_engine_complete_service(service, listener, socket_path,
        &listener_identity, status, failure_stage);
}

static int traefik_engine_parse_positive_size(const char *value, size_t *out)
{
    char *end = NULL;
    unsigned long parsed;
    if (value == NULL || value[0] == '\0' || out == NULL) {
        return 0;
    }
    errno = 0;
    parsed = strtoul(value, &end, 10);
    if (errno != 0 || end == value || *end != '\0' || parsed == 0UL ||
        parsed > SIZE_MAX) {
        return 0;
    }
    *out = (size_t)parsed;
    return 1;
}

static void traefik_engine_usage(const char *program)
{
    (void)fprintf(stderr,
        "usage: %s --check-config --config PATH | "
        "--serve --config PATH --socket PATH [--max-connections N] "
        "[--max-workers N] [--run-id TOKEN]\n",
        program == NULL ? "traefik-engine-service" : program);
}

typedef struct traefik_engine_cli_options {
    const char *config_path;
    const char *socket_path;
    const char *run_id;
    size_t max_connections;
    size_t max_workers;
    int serve;
    int check_config;
} traefik_engine_cli_options;

static int traefik_engine_read_option_value(int argc, char **argv,
    int index, const char **value)
{
    if (value == NULL || index < 0 || index + 1 >= argc) {
        return 0;
    }
    *value = argv[index + 1];
    return 1;
}

static int traefik_engine_parse_cli_switch(const char *argument,
    traefik_engine_cli_options *options)
{
    if (strcmp(argument, "--serve") == 0) {
        options->serve = 1;
        return 1;
    }
    if (strcmp(argument, "--check-config") == 0) {
        options->check_config = 1;
        return 1;
    }
    return 0;
}

static int traefik_engine_parse_cli_value(int argc, char **argv, int index,
    traefik_engine_cli_options *options, int *consumed)
{
    const char *argument = argv[index];
    const char *value;

    if (consumed == NULL || !traefik_engine_read_option_value(argc, argv, index,
            &value)) {
        return 0;
    }
    if (strcmp(argument, "--config") == 0) {
        options->config_path = value;
    } else if (strcmp(argument, "--socket") == 0) {
        options->socket_path = value;
    } else if (strcmp(argument, "--run-id") == 0) {
        if (options->run_id != NULL || !traefik_engine_valid_run_id(value)) {
            return 0;
        }
        options->run_id = value;
    } else if (strcmp(argument, "--max-connections") == 0) {
        if (!traefik_engine_parse_positive_size(value, &options->max_connections)) {
            return 0;
        }
    } else if (strcmp(argument, "--max-workers") == 0) {
        if (!traefik_engine_parse_positive_size(value, &options->max_workers) ||
            options->max_workers > TRAEFIK_ENGINE_HARD_MAX_WORKERS) {
            return 0;
        }
    } else {
        return 0;
    }
    *consumed = 2;
    return 1;
}

static int traefik_engine_parse_cli(int argc, char **argv,
    traefik_engine_cli_options *options)
{
    if (argv == NULL || options == NULL) {
        return 0;
    }
    int index = 1;
    while (index < argc) {
        int consumed = 1;

        if (!traefik_engine_parse_cli_switch(argv[index], options) &&
            !traefik_engine_parse_cli_value(argc, argv, index, options,
                &consumed)) {
            return 0;
        }
        index += consumed;
    }
    return 1;
}

static int traefik_engine_dispatch_cli(const char *program,
    const traefik_engine_cli_options *options)
{
    if (options == NULL) {
        return 2;
    }
    if (options->check_config && !options->serve && options->config_path != NULL &&
        options->socket_path == NULL && options->run_id == NULL) {
        if (!traefik_engine_check_config(options->config_path)) {
            (void)fprintf(stderr, "traefik_engine_config_check=fail\n");
            return 1;
        }
        (void)printf("traefik_engine_config_check=pass\n");
        return 0;
    }
    if (options->serve && !options->check_config && options->config_path != NULL &&
        options->socket_path != NULL) {
        if (traefik_engine_serve(options->config_path, options->socket_path,
                options->max_connections, options->max_workers,
                options->run_id) != 0) {
            (void)fprintf(stderr, "traefik_engine_service=fail\n");
            return 1;
        }
        return 0;
    }
    traefik_engine_usage(program);
    return 2;
}

int main(int argc, char **argv)
{
    traefik_engine_cli_options options;

    memset(&options, 0, sizeof(options));
    if (!traefik_engine_parse_cli(argc, argv, &options)) {
        traefik_engine_usage(argc > 0 ? argv[0] : NULL);
        return 2;
    }
    return traefik_engine_dispatch_cli(argc > 0 ? argv[0] : NULL, &options);
}
