/* SPDX-License-Identifier: Apache-2.0 */
#define _DEFAULT_SOURCE
#define _POSIX_C_SOURCE 200809L

#include "stock_sidecar.h"

#include "accept_retry.h"
#include "msconnector_runtime.h"
#include "msconnector/decision_action.h"
#include "msconnector/generic_mapper.h"
#include "msconnector/headers.h"
#include "msconnector/late_intervention.h"
#include "msconnector/limits.h"
#include "msconnector/phase4_hold.h"
#include "msconnector/transaction_contract.h"
#include "connectors/profile_registry.h"

#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <netdb.h>
#include <openssl/sha.h>
#include <openssl/rand.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/file.h>
#include <sys/statvfs.h>
#include <sys/types.h>
#include <time.h>
#include <unistd.h>

#define SIDECAR_NAME "lighttpd-stock-sidecar"
#define SIDECAR_RUNTIME_CONNECTOR "lighttpd"
#define SIDECAR_HEADER_BUFFER (128U * 1024U)
#define SIDECAR_IO_CHUNK (2U * 1024U)
#define SIDECAR_DEFAULT_TIMEOUT_MS 10000U
#define SIDECAR_BACKLOG 1024
#define SIDECAR_DEFAULT_MAX_CONNECTIONS 128U
#define SIDECAR_LIMIT_MAX_CONNECTIONS 1024U
/* With every worker busy, the client furthest behind this rate yields its
 * place once it is behind by at least this much waiting time. */
#define SIDECAR_SLOW_CLIENT_BYTES_PER_MS 16U
#define SIDECAR_SLOW_CLIENT_WAIT_MS 1000U
#define SIDECAR_YIELD_WAIT_MS 100U
#define SIDECAR_DEFAULT_SPOOL_CAPACITY (256U * 1024U * 1024U)
#define SIDECAR_DEFAULT_SPOOL_FREE_RESERVE (64U * 1024U * 1024U)
#define SIDECAR_RECEIPT_HEX_SIZE (SHA256_DIGEST_LENGTH * 2U)
#define SIDECAR_RECEIPT_BINDING_SIZE 64U

typedef struct sidecar_options {
    const char *config;
    const char *listen;
    const char *upstream;
    const char *spool_directory;
    int spool_directory_fd;
    size_t spool_capacity_bytes;
    size_t spool_free_reserve_bytes;
    size_t max_connections;
    uint64_t timeout_ms;
} sidecar_options;

/* Technical disk admission, independent of the engine's inspection policy.
 * Reservations remain owned until their preallocated descriptor is closed. */
typedef struct sidecar_spool_budget {
    pthread_mutex_t lock;
    size_t reserved;
    size_t capacity;
    size_t free_reserve;
} sidecar_spool_budget;

typedef struct sidecar_owned_socket_stop {
    int attempted;
    int succeeded;
} sidecar_owned_socket_stop;

/* Backlog of one client: waiting for it adds SIDECAR_SLOW_CLIENT_BYTES_PER_MS
 * for each millisecond, moved bytes reduce it, never below zero. Upstream and
 * engine time do not count. The runtime context lock guards every member
 * except the constant ones, lock and fd. */
typedef struct sidecar_client_progress {
    pthread_mutex_t *lock;
    int fd;
    int yielded;
    uint64_t waiting_since_ms;
    uint64_t backlog;
} sidecar_client_progress;

typedef struct sidecar_runtime_context {
    const sidecar_options *options;
    msconnector_runtime *runtime;
    size_t active;
    pthread_mutex_t lock;
    pthread_cond_t worker_finished;
    /* One place for each of the max_connections workers. */
    sidecar_client_progress **clients;
    size_t max_connections;
    sidecar_spool_budget spool_budget;
} sidecar_runtime_context;

typedef struct sidecar_worker {
    sidecar_runtime_context *context;
    int client;
    sidecar_client_progress progress;
} sidecar_worker;

typedef enum sidecar_failure_origin {
    SIDECAR_FAILURE_CONNECTOR = 0,
    SIDECAR_FAILURE_CLIENT,
    SIDECAR_FAILURE_UPSTREAM,
    SIDECAR_FAILURE_PROTOCOL
} sidecar_failure_origin;

typedef struct sidecar_headers {
    char *storage;
    size_t storage_size;
    msconnector_header *items;
    char method[32];
    char uri[MSCONNECTOR_TRANSACTION_CONTRACT_URI_SIZE];
    char version[16];
    size_t count;
    size_t content_length;
    int has_content_length;
    int chunked;
    int upgrade;
    size_t host_count;
    int status_code;
    int no_body;
    /* The block or its field count exceeds a limit; survives a release. */
    int too_large;
} sidecar_headers;

typedef struct sidecar_client_monitor {
    int fd;
    int cancelled;
    int hangup_seen;
} sidecar_client_monitor;

typedef struct sidecar_deadline {
    uint64_t at_ms;
    sidecar_client_monitor *client_monitor;
    sidecar_client_progress *client_progress;
} sidecar_deadline;

/* RFC 9112 chunked transfer coding is decoded incrementally from the fixed IO
 * buffer. One chunk-size line, extensions included, is bounded; extensions
 * are discarded and a non-empty trailer section fails closed. */
#define SIDECAR_CHUNK_LINE_LIMIT 1024U

typedef enum sidecar_chunk_state {
    SIDECAR_CHUNK_SIZE = 0,
    SIDECAR_CHUNK_EXTENSION,
    SIDECAR_CHUNK_SIZE_LF,
    SIDECAR_CHUNK_DATA,
    SIDECAR_CHUNK_DATA_CR,
    SIDECAR_CHUNK_DATA_LF,
    SIDECAR_CHUNK_TRAILER_CR,
    SIDECAR_CHUNK_TRAILER_LF,
    SIDECAR_CHUNK_DONE,
    SIDECAR_CHUNK_MALFORMED
} sidecar_chunk_state;

typedef struct sidecar_chunk_decoder {
    sidecar_chunk_state state;
    /* The chunk size while its line is parsed, then the data bytes left. */
    size_t remaining;
    size_t line_size;
} sidecar_chunk_decoder;

static uint64_t sidecar_now_ms(void) {
    struct timespec value;
    (void)clock_gettime(CLOCK_MONOTONIC, &value);
    return (uint64_t)value.tv_sec * 1000U + (uint64_t)value.tv_nsec / 1000000U;
}

static int sidecar_remaining(const sidecar_deadline *deadline) {
    uint64_t now = sidecar_now_ms();
    uint64_t remaining;
    if (deadline == NULL || deadline->at_ms <= now) {
        return 0;
    }
    remaining = deadline->at_ms - now;
    return remaining > (uint64_t)INT32_MAX ? INT32_MAX : (int)remaining;
}

static int sidecar_client_socket_error(sidecar_client_monitor *monitor) {
    int socket_error = 0;
    socklen_t error_size = sizeof(socket_error);
    if (monitor == NULL) return 0;
    if (getsockopt(monitor->fd, SOL_SOCKET, SO_ERROR,
                   &socket_error, &error_size) == 0 && socket_error != 0) {
        monitor->cancelled = 1;
    }
    return monitor->cancelled;
}

static nfds_t sidecar_prepare_client_poll(struct pollfd descriptors[2], int fd,
                                         short events, const sidecar_client_monitor *monitor,
                                         int watch_client, int *wait_ms) {
    memset(descriptors, 0, sizeof(struct pollfd) * 2U);
    descriptors[0].fd = fd;
    descriptors[0].events = events;
    if (!watch_client || monitor == NULL) return 1U;
    if (monitor->hangup_seen) {
        /* Recheck SO_ERROR without spinning on persistent, benign HUP. */
        if (*wait_ms > 50) *wait_ms = 50;
        return 1U;
    }
    /* Do not subscribe to POLLIN/RDHUP: a client may half-close its request
     * direction while still receiving the complete response. */
    descriptors[1].fd = monitor->fd;
    return 2U;
}

static int sidecar_client_poll_cancelled(sidecar_client_monitor *monitor,
                                         int watch_client, nfds_t count,
                                         short client_revents) {
    if (!watch_client || monitor == NULL) return 0;
    if (sidecar_client_socket_error(monitor)) return 1;
    if (count != 2U) return 0;
    if ((client_revents & (POLLERR | POLLNVAL)) != 0) {
        monitor->cancelled = 1;
        return 1;
    }
    if ((client_revents & POLLHUP) != 0) monitor->hangup_seen = 1;
    return 0;
}

/* Return -1 to retry, 0 to stop, or 1 for the requested descriptor event. */
static int sidecar_wait_once(int fd, short events, const sidecar_deadline *deadline,
                             sidecar_client_monitor *monitor, int watch_client) {
    struct pollfd descriptors[2];
    nfds_t count;
    int remaining = sidecar_remaining(deadline);
    int wait_ms = remaining;
    int result;
    if (monitor != NULL && monitor->cancelled) return 0;
    if (remaining == 0) return 0;
    if (watch_client && sidecar_client_socket_error(monitor)) return 0;
    count = sidecar_prepare_client_poll(descriptors, fd, events, monitor,
                                        watch_client, &wait_ms);
    result = poll(descriptors, count, wait_ms);
    if (result < 0 && errno == EINTR && sidecar_remaining(deadline) > 0) return -1;
    if (result < 0) return 0;
    if (sidecar_client_poll_cancelled(monitor, watch_client, count,
                                     descriptors[1].revents)) return 0;
    if ((descriptors[0].revents & (events | POLLERR | POLLHUP)) != 0) return 1;
    if ((descriptors[0].revents & POLLNVAL) != 0 || sidecar_remaining(deadline) == 0) return 0;
    if (result == 0 && !(watch_client && monitor != NULL && monitor->hangup_seen)) return 0;
    return -1;
}

static sidecar_client_progress *sidecar_progress_for(int fd, const sidecar_deadline *deadline) {
    sidecar_client_progress *progress = deadline == NULL ? NULL : deadline->client_progress;
    return progress != NULL && progress->fd == fd ? progress : NULL;
}

static void sidecar_progress_wait_begin(sidecar_client_progress *progress) {
    if (progress == NULL) return;
    (void)pthread_mutex_lock(progress->lock);
    progress->waiting_since_ms = sidecar_now_ms();
    (void)pthread_mutex_unlock(progress->lock);
}

static void sidecar_progress_wait_end(sidecar_client_progress *progress) {
    if (progress == NULL) return;
    (void)pthread_mutex_lock(progress->lock);
    progress->backlog += (sidecar_now_ms() - progress->waiting_since_ms) *
        SIDECAR_SLOW_CLIENT_BYTES_PER_MS;
    progress->waiting_since_ms = 0U;
    (void)pthread_mutex_unlock(progress->lock);
}

static void sidecar_progress_add(sidecar_client_progress *progress, size_t bytes) {
    if (progress == NULL) return;
    (void)pthread_mutex_lock(progress->lock);
    progress->backlog -= progress->backlog < bytes ? progress->backlog : bytes;
    (void)pthread_mutex_unlock(progress->lock);
}

static int sidecar_wait(int fd, short events, const sidecar_deadline *deadline) {
    sidecar_client_monitor *monitor = deadline == NULL ? NULL : deadline->client_monitor;
    sidecar_client_progress *progress = sidecar_progress_for(fd, deadline);
    int watch_client = monitor != NULL && monitor->fd != fd;
    int result;
    sidecar_progress_wait_begin(progress);
    do {
        result = sidecar_wait_once(fd, events, deadline, monitor, watch_client);
    } while (result < 0);
    sidecar_progress_wait_end(progress);
    return result;
}

static int sidecar_send_all_observed(int fd, const unsigned char *data, size_t size,
                                     const sidecar_deadline *deadline,
                                     size_t *bytes_sent) {
    size_t offset = 0U;
    if (bytes_sent != NULL) *bytes_sent = 0U;
    while (offset < size) {
        ssize_t written;
        if (!sidecar_wait(fd, POLLOUT, deadline)) {
            return 0;
        }
        do {
            written = send(fd, data + offset, size - offset,
                           MSG_NOSIGNAL | MSG_DONTWAIT);
        } while (written < 0 && errno == EINTR && sidecar_remaining(deadline) > 0);
        if (written > 0) {
            offset += (size_t)written;
            sidecar_progress_add(sidecar_progress_for(fd, deadline), (size_t)written);
            if (bytes_sent != NULL) *bytes_sent = offset;
            continue;
        }
        if (written < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) {
            continue;
        }
        if (written <= 0) {
            return 0;
        }
    }
    return 1;
}

static int sidecar_send_all(int fd, const unsigned char *data, size_t size,
                            const sidecar_deadline *deadline) {
    return sidecar_send_all_observed(fd, data, size, deadline, NULL);
}

static int sidecar_recv_some_with_flags(int fd, unsigned char *data,
                                        size_t capacity,
                                        const sidecar_deadline *deadline,
                                        size_t *received, int flags) {
    ssize_t result;
    if (received == NULL || capacity == 0U) {
        return 0;
    }
    for (;;) {
        if (!sidecar_wait(fd, POLLIN, deadline)) return 0;
        do {
            result = recv(fd, data, capacity, MSG_DONTWAIT | flags);
        } while (result < 0 && errno == EINTR && sidecar_remaining(deadline) > 0);
        if (result > 0) {
            *received = (size_t)result;
            if ((flags & MSG_PEEK) == 0) {
                sidecar_progress_add(sidecar_progress_for(fd, deadline), *received);
            }
            return 1;
        }
        if (result < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) continue;
        return 0;
    }
}

static int sidecar_recv_some(int fd, unsigned char *data, size_t capacity,
                             const sidecar_deadline *deadline, size_t *received) {
    return sidecar_recv_some_with_flags(fd, data, capacity, deadline, received, 0);
}

/* A response without Content-Length is delimited by a clean upstream EOF.
 * Keep timeout and socket errors distinct from that framing boundary. */
static int sidecar_recv_some_or_eof(int fd, unsigned char *data, size_t capacity,
                                    const sidecar_deadline *deadline,
                                    size_t *received, int *clean_eof) {
    ssize_t result;
    if (received == NULL || clean_eof == NULL || capacity == 0U) return 0;
    *received = 0U;
    *clean_eof = 0;
    for (;;) {
        if (sidecar_remaining(deadline) == 0 ||
            !sidecar_wait(fd, POLLIN, deadline) ||
            sidecar_remaining(deadline) == 0) return 0;
        do {
            result = recv(fd, data, capacity, MSG_DONTWAIT);
        } while (result < 0 && errno == EINTR && sidecar_remaining(deadline) > 0);
        if (result > 0) {
            *received = (size_t)result;
            return 1;
        }
        if (result == 0) {
            *clean_eof = 1;
            return 1;
        }
        if (errno == EAGAIN || errno == EWOULDBLOCK) continue;
        return 0;
    }
}

/* Peek before consuming a header block so a bounded read never discards the
 * first bytes of a following informational or final response. */
static int sidecar_peek_some(int fd, unsigned char *data, size_t capacity,
                             const sidecar_deadline *deadline, size_t *received) {
    return sidecar_recv_some_with_flags(fd, data, capacity, deadline, received,
                                        MSG_PEEK);
}

static void sidecar_headers_release(sidecar_headers *headers) {
    if (headers != NULL) {
        const int too_large = headers->too_large;
        free(headers->items);
        memset(headers, 0, sizeof(*headers));
        headers->too_large = too_large;
    }
}

static char *sidecar_trim(char *value) {
    char *end;
    while (*value == ' ' || *value == '\t') {
        ++value;
    }
    end = value + strlen(value);
    while (end > value && (end[-1] == ' ' || end[-1] == '\t')) {
        --end;
    }
    *end = '\0';
    return value;
}

static int sidecar_decimal(const char *value, size_t *out) {
    size_t number = 0U;
    const unsigned char *cursor = (const unsigned char *)value;
    if (cursor == NULL || out == NULL || *cursor == '\0') return 0;
    for (; *cursor != '\0'; ++cursor) {
        size_t digit;
        if (*cursor < '0' || *cursor > '9') return 0;
        digit = (size_t)(*cursor - '0');
        if (number > (SIZE_MAX - digit) / 10U) return 0;
        number = number * 10U + digit;
    }
    *out = number;
    return 1;
}

static int sidecar_token(const char *value) {
    const unsigned char *cursor = (const unsigned char *)value;
    if (*cursor == '\0') return 0;
    while (*cursor != '\0') {
        if (!((*cursor >= 'a' && *cursor <= 'z') || (*cursor >= 'A' && *cursor <= 'Z') ||
              (*cursor >= '0' && *cursor <= '9') || strchr("!#$%&'*+-.^_`|~", *cursor) != NULL)) return 0;
        ++cursor;
    }
    return 1;
}

static int sidecar_safe_text(const char *value) {
    const unsigned char *cursor = (const unsigned char *)value;
    while (*cursor != '\0') {
        if (*cursor < 0x20U || *cursor == 0x7fU) return 0;
        ++cursor;
    }
    return 1;
}

static int sidecar_chunked_hex(unsigned char value) {
    if (value >= '0' && value <= '9') return value - '0';
    if (value >= 'a' && value <= 'f') return value - 'a' + 10;
    if (value >= 'A' && value <= 'F') return value - 'A' + 10;
    return -1;
}

/* One byte of a chunk-size line: 1*HEXDIG, then optionally ";" and an
 * extension that is discarded. Whitespace, bare LF, control and non-ASCII
 * bytes, and a size that does not fit size_t fail closed. */
static sidecar_chunk_state sidecar_chunked_line_byte(sidecar_chunk_decoder *decoder,
                                                     unsigned char value) {
    int digit;
    if (++decoder->line_size > SIDECAR_CHUNK_LINE_LIMIT) return SIDECAR_CHUNK_MALFORMED;
    if (value == '\r') {
        return decoder->line_size > 1U ? SIDECAR_CHUNK_SIZE_LF : SIDECAR_CHUNK_MALFORMED;
    }
    if (decoder->state == SIDECAR_CHUNK_EXTENSION) {
        return value == '\t' || (value >= 0x20U && value < 0x7fU) ?
            SIDECAR_CHUNK_EXTENSION : SIDECAR_CHUNK_MALFORMED;
    }
    if (value == ';') {
        return decoder->line_size > 1U ? SIDECAR_CHUNK_EXTENSION : SIDECAR_CHUNK_MALFORMED;
    }
    digit = sidecar_chunked_hex(value);
    if (digit < 0 || decoder->remaining > (SIZE_MAX >> 4U)) return SIDECAR_CHUNK_MALFORMED;
    decoder->remaining = (decoder->remaining << 4U) | (size_t)digit;
    return SIDECAR_CHUNK_SIZE;
}

/* One framing byte outside chunk data. */
static sidecar_chunk_state sidecar_chunked_framing_byte(sidecar_chunk_decoder *decoder,
                                                        unsigned char value) {
    switch (decoder->state) {
    case SIDECAR_CHUNK_SIZE:
    case SIDECAR_CHUNK_EXTENSION:
        return sidecar_chunked_line_byte(decoder, value);
    case SIDECAR_CHUNK_SIZE_LF:
        if (value != '\n') return SIDECAR_CHUNK_MALFORMED;
        decoder->line_size = 0U;
        return decoder->remaining == 0U ? SIDECAR_CHUNK_TRAILER_CR : SIDECAR_CHUNK_DATA;
    case SIDECAR_CHUNK_DATA_CR:
        return value == '\r' ? SIDECAR_CHUNK_DATA_LF : SIDECAR_CHUNK_MALFORMED;
    case SIDECAR_CHUNK_DATA_LF:
        return value == '\n' ? SIDECAR_CHUNK_SIZE : SIDECAR_CHUNK_MALFORMED;
    case SIDECAR_CHUNK_TRAILER_CR:
        /* Trailer fields would bypass header inspection; only the empty
         * trailer section is accepted. */
        return value == '\r' ? SIDECAR_CHUNK_TRAILER_LF : SIDECAR_CHUNK_MALFORMED;
    case SIDECAR_CHUNK_TRAILER_LF:
        return value == '\n' ? SIDECAR_CHUNK_DONE : SIDECAR_CHUNK_MALFORMED;
    default:
        return SIDECAR_CHUNK_MALFORMED;
    }
}

/* Decodes `buffer` in place: data bytes move to its front and framing bytes
 * are dropped. Returns the number of data bytes. Bytes after the last chunk
 * stay unused; each connection carries exactly one exchange. */
static size_t sidecar_chunked_decode(sidecar_chunk_decoder *decoder,
                                     unsigned char *buffer, size_t size) {
    size_t consumed = 0U;
    size_t produced = 0U;
    while (consumed < size && decoder->state != SIDECAR_CHUNK_DONE &&
           decoder->state != SIDECAR_CHUNK_MALFORMED) {
        if (decoder->state == SIDECAR_CHUNK_DATA) {
            size_t span = size - consumed;
            if (span > decoder->remaining) span = decoder->remaining;
            memmove(buffer + produced, buffer + consumed, span);
            produced += span;
            consumed += span;
            decoder->remaining -= span;
            if (decoder->remaining == 0U) decoder->state = SIDECAR_CHUNK_DATA_CR;
        } else {
            decoder->state = sidecar_chunked_framing_byte(decoder, buffer[consumed]);
            ++consumed;
        }
    }
    return produced;
}

static int sidecar_hop_by_hop(const char *name) {
    return strcasecmp(name, "Proxy-Connection") == 0 ||
        strcasecmp(name, "TE") == 0 || strcasecmp(name, "Trailer") == 0 ||
        strcasecmp(name, "Transfer-Encoding") == 0 || strcasecmp(name, "Upgrade") == 0;
}

static int sidecar_connection_value_allowed(const char *value) {
    char copy[128];
    char *cursor;
    if (strlen(value) >= sizeof(copy)) return 0;
    (void)snprintf(copy, sizeof(copy), "%s", value);
    cursor = copy;
    for (;;) {
        char *comma = strchr(cursor, ',');
        if (comma != NULL) *comma = '\0';
        cursor = sidecar_trim(cursor);
        if (cursor[0] == '\0' ||
            (strcasecmp(cursor, "close") != 0 &&
             strcasecmp(cursor, "keep-alive") != 0)) return 0;
        if (comma == NULL) return 1;
        cursor = comma + 1;
    }
}

static int sidecar_private_spec(const char *spec) {
    static const char loopback_prefix[] = "127.0.0.1:";
    size_t port;

    /* This HTTP/1.1 bridge has no TLS or peer-authentication layer.  Keep
     * both endpoints literal IPv4 loopback addresses instead of relying on a
     * resolver-controlled hostname or a wildcard binding. */
    return spec != NULL && strncmp(spec, loopback_prefix,
        sizeof(loopback_prefix) - 1U) == 0 &&
        sidecar_decimal(spec + sizeof(loopback_prefix) - 1U, &port) &&
        port > 0U && port <= 65535U;
}

static int sidecar_parse_request_start(char *line, char **method, char **uri,
                                       char **version) {
    char *first = strchr(line, ' ');
    char *second;
    if (first == NULL || first == line || first[1] == '\0') return 0;
    second = strchr(first + 1, ' ');
    if (second == NULL || second == first + 1 || second[1] == '\0' || strchr(second + 1, ' ') != NULL) return 0;
    *first = '\0';
    *second = '\0';
    *method = line;
    *uri = first + 1;
    *version = second + 1;
    return strcmp(*version, "HTTP/1.1") == 0 && sidecar_token(*method) && sidecar_safe_text(*uri);
}

static int sidecar_parse_response_start(char *line, char **version, int *status) {
    char *space = strchr(line, ' ');
    char *reason;
    const char *mutable_end;
    const char *end;
    size_t value;
    if (space == NULL || space == line || space[1] == '\0') return 0;
    *space = '\0';
    mutable_end = space + 1;
    end = mutable_end;
    reason = strchr(mutable_end, ' ');
    if (reason != NULL) {
        *reason = '\0';
        if (!sidecar_safe_text(reason + 1)) return 0;
    }
    if (!sidecar_decimal(end, &value) || value < 100U || value > 599U) return 0;
    *version = line;
    *status = (int)value;
    return strcmp(*version, "HTTP/1.1") == 0;
}

static int sidecar_parse_header_field(char *line, size_t line_size,
                                      int is_request, sidecar_headers *out,
                                      size_t count) {
    char *colon;
    if (line == NULL || line_size == 0U) return 0;
    line[line_size] = '\0';
    colon = strchr(line, ':');
    if (colon == NULL || colon == line) return 0;
    *colon = '\0';
    if (!sidecar_token(line)) return 0;
    out->items[count].name = line;
    out->items[count].name_size = strlen(line);
    out->items[count].value = sidecar_trim(colon + 1);
    out->items[count].value_size = strlen(out->items[count].value);
    if (!sidecar_safe_text(out->items[count].value)) return 0;
    if (strcasecmp(line, "Transfer-Encoding") == 0) {
        /* Hop-by-hop: one field with exactly the coding "chunked" is decoded
         * here and framed again on the other side; anything else fails. */
        if (out->chunked || strcasecmp(out->items[count].value, "chunked") != 0) return 0;
        out->chunked = 1;
        return 1;
    }
    if (sidecar_hop_by_hop(line)) return 0;
    if (strcasecmp(line, "Connection") == 0 &&
        !sidecar_connection_value_allowed(out->items[count].value)) return 0;
    if (strcasecmp(line, "Content-Length") == 0) {
        size_t length;
        if (out->has_content_length ||
            msconnector_headers_parse_content_length(&out->items[count], 1U,
                                                      &length) != 1) return 0;
        if (!is_request && out->status_code == 204 && length != 0U) return 0;
        out->content_length = length;
        out->has_content_length = 1;
    } else if (strcasecmp(line, "Host") == 0) {
        if (out->items[count].value[0] == '\0') return 0;
        ++out->host_count;
    }
    return 1;
}

static int sidecar_parse_request_headers_start(char *cursor, sidecar_headers *out) {
    char *parsed_method;
    char *parsed_uri;
    char *parsed_version;
    if (!sidecar_parse_request_start(cursor, &parsed_method, &parsed_uri, &parsed_version) ||
        strlen(parsed_method) >= sizeof(out->method) ||
        strlen(parsed_uri) >= sizeof(out->uri) ||
        strlen(parsed_version) >= sizeof(out->version)) {
        return 0;
    }
    (void)snprintf(out->method, sizeof(out->method), "%s", parsed_method);
    (void)snprintf(out->uri, sizeof(out->uri), "%s", parsed_uri);
    (void)snprintf(out->version, sizeof(out->version), "%s", parsed_version);
    return 1;
}

static int sidecar_parse_response_headers_start(char *cursor, int response_no_body,
                                                sidecar_headers *out) {
    int status;
    char version[16];
    char start_line[1024];
    char *parsed_version;
    size_t start_size = strlen(cursor);
    if (start_size == 0U || start_size >= sizeof(start_line)) return 0;
    (void)snprintf(start_line, sizeof(start_line), "%s", cursor);
    if (!sidecar_parse_response_start(start_line, &parsed_version, &status) ||
        strlen(parsed_version) >= sizeof(version) || !sidecar_safe_text(start_line)) {
        return 0;
    }
    (void)snprintf(version, sizeof(version), "%s", parsed_version);
    (void)snprintf(out->version, sizeof(out->version), "%s", version);
    out->status_code = status;
    out->no_body = response_no_body || status < 200 || status == 204 || status == 304;
    return 1;
}

static int sidecar_parse_header_lines(char *cursor, size_t count_limit,
                                      int is_request, sidecar_headers *out) {
    size_t count = 0U;
    while (*cursor != '\r') {
        char *line_end = strstr(cursor, "\r\n");
        size_t line_size = 0U;
        if (line_end != NULL) line_size = (size_t)(line_end - cursor);
        if (count == count_limit) out->too_large = 1;
        if (line_end == NULL || count == count_limit ||
            !sidecar_parse_header_field(cursor, line_size, is_request, out, count)) {
            sidecar_headers_release(out);
            return 0;
        }
        ++count;
        cursor = line_end + 2;
    }
    out->count = count;
    return 1;
}

static int sidecar_headers_has_name(const sidecar_headers *headers,
                                    const char *name) {
    if (headers == NULL || name == NULL) return 0;
    for (size_t index = 0U; index < headers->count; ++index) {
        if (strcasecmp(headers->items[index].name, name) == 0) return 1;
    }
    return 0;
}

/* Parses an already complete header block. CR/LF framing is normalized in
 * place; pointers never escape the request/response exchange. */
static int sidecar_parse_headers(char *block, size_t block_size,
                                 size_t header_limit, size_t count_limit,
                                 int is_request, int response_no_body,
                                 sidecar_headers *out) {
    char *cursor = block;
    char *line_end;
    memset(out, 0, sizeof(*out));
    if (block_size < 4U || memcmp(block + block_size - 4U, "\r\n\r\n", 4U) != 0 ||
        block_size > header_limit || count_limit == 0U) {
        return 0;
    }
    out->storage = block;
    out->storage_size = block_size;
    line_end = strstr(cursor, "\r\n");
    if (line_end == NULL) return 0;
    *line_end = '\0';
    if ((is_request && !sidecar_parse_request_headers_start(cursor, out)) ||
        (!is_request && !sidecar_parse_response_headers_start(cursor, response_no_body, out))) {
        return 0;
    }
    cursor = line_end + 2;
    out->items = calloc(count_limit, sizeof(*out->items));
    if (out->items == NULL) {
        return 0;
    }
    if (!sidecar_parse_header_lines(cursor, count_limit,
                                    is_request, out)) return 0;
    if (is_request && out->host_count != 1U) {
        sidecar_headers_release(out);
        return 0;
    }
    /* RFC 9112 section 6.3: a length next to the coding is a smuggling
     * signal, and 1xx/204 responses must not carry the coding at all. */
    if (out->chunked && (out->has_content_length ||
            (!is_request && (out->status_code < 200 || out->status_code == 204)))) {
        sidecar_headers_release(out);
        return 0;
    }
    return 1;
}

static size_t sidecar_header_terminator_advance(size_t matched,
                                                unsigned char value) {
    switch (matched) {
    case 0U:
        return value == '\r' ? 1U : 0U;
    case 1U:
        if (value == '\n') {
            return 2U;
        }
        if (value == '\r') {
            return 1U;
        }
        return 0U;
    case 2U:
        return value == '\r' ? 3U : 0U;
    case 3U:
        if (value == '\n') {
            return 4U;
        }
        if (value == '\r') {
            return 1U;
        }
        return 0U;
    default:
        return 0U;
    }
}

static int sidecar_read_header_block(int fd, const sidecar_deadline *deadline,
                                     size_t limit, char **out, size_t *out_size) {
    size_t used = 0U;
    size_t matched = 0U;
    char *buffer;
    if (limit == 0U || limit > SIDECAR_HEADER_BUFFER) {
        return 0;
    }
    buffer = calloc(1U, limit + 1U);
    if (buffer == NULL) {
        return 0;
    }
    for (;;) {
        unsigned char probe[SIDECAR_IO_CHUNK];
        size_t received;
        size_t probe_size;
        size_t wanted;
        size_t probe_matched;

        if (used == limit) {
            /* A full block without its end is too large, not malformed. */
            *out_size = used;
            free(buffer);
            return 0;
        }
        wanted = limit - used;
        if (wanted > sizeof(probe)) {
            wanted = sizeof(probe);
        }
        if (!sidecar_peek_some(fd, probe, wanted, deadline, &probe_size)) {
            free(buffer);
            return 0;
        }
        probe_matched = matched;
        for (size_t index = 0U; index < probe_size; ++index) {
            probe_matched = sidecar_header_terminator_advance(probe_matched,
                                                               probe[index]);
            if (probe_matched == 4U) {
                wanted = index + 1U;
                break;
            }
        }
        if (!sidecar_recv_some(fd, (unsigned char *)buffer + used, wanted,
                               deadline, &received)) {
            free(buffer);
            return 0;
        }
        for (size_t index = 0U; index < received; ++index) {
            matched = sidecar_header_terminator_advance(matched,
                (unsigned char)buffer[used + index]);
        }
        used += received;
        buffer[used] = '\0';
        if (matched == 4U) {
            *out_size = used;
            *out = buffer;
            return 1;
        }
    }
}

static int sidecar_connect(const char *spec, const sidecar_deadline *deadline) {
    char host[256];
    char service[16];
    const char *colon = strrchr(spec, ':');
    struct addrinfo hints;
    struct addrinfo *results = NULL;
    int fd = -1;
    if (!sidecar_private_spec(spec) || colon == NULL || colon == spec || strlen(colon + 1U) >= sizeof(service) ||
        (size_t)(colon - spec) >= sizeof(host)) {
        return -1;
    }
    memcpy(host, spec, (size_t)(colon - spec));
    host[colon - spec] = '\0';
    (void)snprintf(service, sizeof(service), "%s", colon + 1U);
    memset(&hints, 0, sizeof(hints));
    hints.ai_socktype = SOCK_STREAM;
    hints.ai_family = AF_UNSPEC;
    if (getaddrinfo(host, service, &hints, &results) != 0) {
        return -1;
    }
    for (struct addrinfo *entry = results;
         entry != NULL && (deadline->client_monitor == NULL ||
                           !deadline->client_monitor->cancelled);
         entry = entry->ai_next) {
        int flags;
        fd = socket(entry->ai_family, entry->ai_socktype | SOCK_CLOEXEC, entry->ai_protocol);
        if (fd < 0) {
            continue;
        }
        flags = fcntl(fd, F_GETFL, 0);
        if (flags < 0 || fcntl(fd, F_SETFL, flags | O_NONBLOCK) < 0 ||
            (connect(fd, entry->ai_addr, entry->ai_addrlen) < 0 && errno != EINPROGRESS)) {
            close(fd);
            fd = -1;
            continue;
        }
        if (!sidecar_wait(fd, POLLOUT, deadline)) {
            close(fd);
            fd = -1;
            continue;
        }
        {
            int socket_error = 0;
            socklen_t socket_error_size = sizeof(socket_error);
            if (getsockopt(fd, SOL_SOCKET, SO_ERROR, &socket_error,
                           &socket_error_size) != 0 || socket_error != 0) {
                close(fd);
                fd = -1;
                continue;
            }
        }
        break;
    }
    freeaddrinfo(results);
    return fd;
}

static int sidecar_listener(const char *spec) {
    int enabled = 1;
    int fd;
    {
        char host[256];
        char service[16];
        const char *colon = strrchr(spec, ':');
        struct addrinfo hints;
        struct addrinfo *results = NULL;
        if (!sidecar_private_spec(spec) || colon == NULL || colon == spec || (size_t)(colon - spec) >= sizeof(host) ||
            strlen(colon + 1U) >= sizeof(service)) {
            return -1;
        }
        memcpy(host, spec, (size_t)(colon - spec));
        host[colon - spec] = '\0';
        (void)snprintf(service, sizeof(service), "%s", colon + 1U);
        memset(&hints, 0, sizeof(hints));
        hints.ai_socktype = SOCK_STREAM;
        hints.ai_family = AF_UNSPEC;
        hints.ai_flags = AI_PASSIVE;
        if (getaddrinfo(host, service, &hints, &results) != 0) {
            return -1;
        }
        fd = -1;
        for (struct addrinfo *entry = results; entry != NULL; entry = entry->ai_next) {
            fd = socket(entry->ai_family, entry->ai_socktype | SOCK_CLOEXEC, entry->ai_protocol);
            if (fd < 0) continue;
            (void)setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &enabled, sizeof(enabled));
            if (bind(fd, entry->ai_addr, entry->ai_addrlen) == 0 && listen(fd, SIDECAR_BACKLOG) == 0) break;
            close(fd);
            fd = -1;
        }
        freeaddrinfo(results);
    }
    return fd;
}

static int sidecar_write_error(int fd, int status, const sidecar_deadline *deadline) {
    char response[160];
    sidecar_deadline reply_deadline = {0};
    int length = snprintf(response, sizeof(response),
                          "HTTP/1.1 %d Error\r\nConnection: close\r\nContent-Length: 0\r\n\r\n", status);

    /* A phase deadline is intentionally absolute.  Once it has elapsed, use
     * a small, independent best-effort budget for the fail-closed status
     * rather than silently dropping an otherwise observable 504/502/413. */
    if (deadline == NULL || sidecar_remaining(deadline) == 0) {
        reply_deadline.at_ms = sidecar_now_ms() + 1000U;
        deadline = &reply_deadline;
    }
    return length > 0 && (size_t)length < sizeof(response) &&
        sidecar_send_all(fd, (const unsigned char *)response, (size_t)length, deadline);
}

/* One connection owner records the syscall attempt before entering it.
 * Reentry retains both failed and successful outcomes without retry. */
static int sidecar_shutdown_owned_socket(int fd, sidecar_owned_socket_stop *stop) {
    if (stop->attempted) return stop->succeeded;
    stop->attempted = 1;
    stop->succeeded = shutdown(fd, SHUT_RDWR) == 0;
    return stop->succeeded;
}

static int sidecar_write_decision(int fd, const msconnector_decision *decision,
                                  const sidecar_deadline *deadline,
                                  sidecar_owned_socket_stop *stop) {
    msconnector_decision_action action = msconnector_decision_action_from_decision(decision);
    const char *location = decision->redirect_url;
    char response[1024];
    int length;
    if (action == MSCONNECTOR_DECISION_ACTION_DROP ||
        action == MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION) {
        return sidecar_shutdown_owned_socket(fd, stop);
    }
    if (location != NULL && (strchr(location, '\r') != NULL || strchr(location, '\n') != NULL ||
                             strlen(location) > 700U)) return 0;
    if (action == MSCONNECTOR_DECISION_ACTION_REDIRECT &&
        (location == NULL || location[0] == '\0')) return 0;
    if (action == MSCONNECTOR_DECISION_ACTION_REDIRECT) {
        length = snprintf(response, sizeof(response),
                          "HTTP/1.1 %d Redirect\r\nLocation: %s\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
                          msconnector_decision_http_status(decision), location);
    } else {
        length = snprintf(response, sizeof(response),
                          "HTTP/1.1 %d Decision\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
                          msconnector_decision_http_status(decision));
    }
    return length > 0 && (size_t)length < sizeof(response) &&
        sidecar_send_all(fd, (const unsigned char *)response, (size_t)length, deadline);
}

static void sidecar_record_action(msconnector_runtime_transaction *transaction,
                                  const msconnector_decision *decision,
                                  msconnector_error *error) {
    msconnector_decision_action action = msconnector_decision_action_from_decision(decision);
    int aborted = action == MSCONNECTOR_DECISION_ACTION_DROP ||
        action == MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION;
    (void)msconnector_runtime_transaction_record_host_action(
        transaction, decision, action, aborted ? 0 : msconnector_decision_http_status(decision),
        aborted ? "connection_aborted" : "http_status", aborted, error);
}

static msconnector_late_intervention_action sidecar_phase4_action(
    int response_committed, enum msconnector_phase4_mode phase4_mode) {
    msconnector_late_intervention_policy policy;

    msconnector_late_intervention_policy_init(&policy);
    return msconnector_late_intervention_resolve(&policy, response_committed,
        response_committed, phase4_mode == MSCONNECTOR_PHASE4_MODE_STRICT);
}

/* Delivery failure alone is no proof of an abort. The connection owner
 * records an owned-socket stop only after shutdown succeeds. */
static void sidecar_record_decision_delivery_failure(
    int client, sidecar_owned_socket_stop *stop,
    msconnector_runtime_transaction *transaction,
    const msconnector_decision *decision,
    msconnector_error *error) {
    if (transaction == NULL || decision == NULL) return;
    (void)msconnector_runtime_transaction_fail(transaction,
        MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR, error);
    if (!sidecar_shutdown_owned_socket(client, stop)) return;
    (void)msconnector_runtime_transaction_record_failure_host_action(
        transaction, 0, 1, error);
}

static void sidecar_record_failure_action(
    int client, sidecar_owned_socket_stop *stop,
    msconnector_runtime_transaction *transaction,
    int visible_http_status,
    int response_written,
    msconnector_error *error) {
    if (transaction == NULL) return;
    if (!response_written && !sidecar_shutdown_owned_socket(client, stop)) return;
    (void)msconnector_runtime_transaction_record_failure_host_action(
        transaction, response_written ? visible_http_status : 0,
        response_written ? 0 : 1, error);
}

static msconnector_transaction_error_class sidecar_failure_error_class(
    sidecar_failure_origin origin) {
    switch (origin) {
    case SIDECAR_FAILURE_CLIENT:
        return MSCONNECTOR_TRANSACTION_ERROR_CLIENT_CANCEL;
    case SIDECAR_FAILURE_UPSTREAM:
        return MSCONNECTOR_TRANSACTION_ERROR_UPSTREAM_DISCONNECT;
    case SIDECAR_FAILURE_PROTOCOL:
        return MSCONNECTOR_TRANSACTION_ERROR_PROTOCOL;
    case SIDECAR_FAILURE_CONNECTOR:
    default:
        return MSCONNECTOR_TRANSACTION_ERROR_CONNECTOR;
    }
}

static int sidecar_write_header_field(int fd, const msconnector_header *header,
                                      const sidecar_deadline *deadline) {
    static const unsigned char separator[] = ": ";
    static const unsigned char terminator[] = "\r\n";
    return sidecar_send_all(fd, (const unsigned char *)header->name,
                            header->name_size, deadline) &&
        sidecar_send_all(fd, separator, sizeof(separator) - 1U, deadline) &&
        sidecar_send_all(fd, (const unsigned char *)header->value,
                         header->value_size, deadline) &&
        sidecar_send_all(fd, terminator, sizeof(terminator) - 1U, deadline);
}

/* Response ownership turns on at the first byte observed on the client
 * socket, not only after a whole header block has been accepted.  Keep that
 * accounting private to the downstream response writer: upstream request
 * writes have no client-response fallback to suppress. */
static int sidecar_send_all_accumulated(int fd, const unsigned char *data,
                                        size_t size,
                                        const sidecar_deadline *deadline,
                                        size_t *bytes_sent) {
    size_t sent = 0U;
    int complete;

    if (bytes_sent == NULL) return 0;
    complete = sidecar_send_all_observed(fd, data, size, deadline, &sent);
    if (sent > SIZE_MAX - *bytes_sent) {
        *bytes_sent = SIZE_MAX;
        return 0;
    }
    *bytes_sent += sent;
    return complete;
}

static int sidecar_write_header_field_observed(int fd,
                                               const msconnector_header *header,
                                               const sidecar_deadline *deadline,
                                               size_t *bytes_sent) {
    static const unsigned char separator[] = ": ";
    static const unsigned char terminator[] = "\r\n";

    return sidecar_send_all_accumulated(fd, (const unsigned char *)header->name,
                                        header->name_size, deadline, bytes_sent) &&
        sidecar_send_all_accumulated(fd, separator, sizeof(separator) - 1U,
                                     deadline, bytes_sent) &&
        sidecar_send_all_accumulated(fd, (const unsigned char *)header->value,
                                     header->value_size, deadline, bytes_sent) &&
        sidecar_send_all_accumulated(fd, terminator, sizeof(terminator) - 1U,
                                     deadline, bytes_sent);
}

static int sidecar_write_upstream_request(int upstream, const char *request_line,
                                          const sidecar_headers *headers,
                                          const unsigned char *body, size_t body_size,
                                          const sidecar_deadline *deadline) {
    if (!sidecar_send_all(upstream, (const unsigned char *)request_line,
                          strlen(request_line), deadline)) return 0;
    for (size_t i = 0U; i < headers->count; ++i) {
        if (strcasecmp(headers->items[i].name, "Connection") == 0 ||
            strcasecmp(headers->items[i].name, "Keep-Alive") == 0 ||
            strcasecmp(headers->items[i].name, "Transfer-Encoding") == 0) continue;
        if (!sidecar_write_header_field(upstream, &headers->items[i], deadline)) return 0;
    }
    if (headers->chunked) {
        /* The spooled body is replayed decoded; its length replaces the coding. */
        char length[48];
        int length_size = snprintf(length, sizeof(length), "Content-Length: %zu\r\n",
                                   headers->content_length);
        if (length_size <= 0 || (size_t)length_size >= sizeof(length) ||
            !sidecar_send_all(upstream, (const unsigned char *)length,
                              (size_t)length_size, deadline)) return 0;
    }
    if (!sidecar_send_all(upstream, (const unsigned char *)"Connection: close\r\n\r\n", 21U, deadline)) return 0;
    return body_size == 0U || sidecar_send_all(upstream, body, body_size, deadline);
}

static int sidecar_write_upstream_response_headers_observed(
    int client, const char *status_line, const sidecar_headers *headers,
    const sidecar_deadline *deadline, size_t *bytes_sent) {
    if (bytes_sent == NULL) return 0;
    *bytes_sent = 0U;
    if (!sidecar_send_all_accumulated(client, (const unsigned char *)status_line,
                                      strlen(status_line), deadline, bytes_sent)) return 0;
    for (size_t i = 0U; i < headers->count; ++i) {
        if (strcasecmp(headers->items[i].name, "Connection") == 0 ||
            strcasecmp(headers->items[i].name, "Keep-Alive") == 0 ||
            strcasecmp(headers->items[i].name, "Transfer-Encoding") == 0) continue;
        if (!sidecar_write_header_field_observed(client, &headers->items[i],
                                                 deadline, bytes_sent)) return 0;
    }
    if (headers->chunked) {
        /* A decoded upstream body is framed again for the client, so a
         * missing last chunk stays visible as an incomplete message. */
        static const unsigned char coding[] = "Transfer-Encoding: chunked\r\n";
        if (!sidecar_send_all_accumulated(client, coding, sizeof(coding) - 1U,
                                          deadline, bytes_sent)) return 0;
    }
    return sidecar_send_all_accumulated(client,
        (const unsigned char *)"Connection: close\r\n\r\n", 21U, deadline,
        bytes_sent);
}

/* Informational responses are deliberately translated before the final
 * response enters Common P3. Do not add Connection: close or Content-Length:
 * a 1xx response has no body and must not alter the following final response. */
static int sidecar_write_interim_response_headers_observed(
    int client, const sidecar_headers *headers, const sidecar_deadline *deadline,
    size_t *bytes_sent) {
    char status_line[64];
    int length;

    if (headers == NULL || bytes_sent == NULL || headers->status_code < 100 ||
        headers->status_code >= 200 || headers->status_code == 101) {
        return 0;
    }
    *bytes_sent = 0U;
    length = snprintf(status_line, sizeof(status_line), "HTTP/1.1 %d Informational\r\n",
                      headers->status_code);
    if (length <= 0 || (size_t)length >= sizeof(status_line) ||
        !sidecar_send_all_accumulated(client, (const unsigned char *)status_line,
                                      (size_t)length, deadline, bytes_sent)) {
        return 0;
    }
    for (size_t i = 0U; i < headers->count; ++i) {
        if (strcasecmp(headers->items[i].name, "Connection") == 0 ||
            strcasecmp(headers->items[i].name, "Keep-Alive") == 0 ||
            strcasecmp(headers->items[i].name, "Content-Length") == 0) {
            continue;
        }
        if (!sidecar_write_header_field_observed(client, &headers->items[i], deadline,
                                                 bytes_sent)) {
            return 0;
        }
    }
    return sidecar_send_all_accumulated(client, (const unsigned char *)"\r\n", 2U,
                                        deadline, bytes_sent);
}

typedef struct sidecar_exchange_payload {
    char *request_block;
    char *response_block;
    size_t request_size;
    size_t response_size;
    sidecar_headers request_headers;
    sidecar_headers response_headers;
    int request_spool_fd;
    size_t spool_reservation;
    size_t body_read;
    sidecar_chunk_decoder response_decoder;
    /* Decoded response bytes that wait for Phase 4 before the headers go out. */
    unsigned char *held;
    size_t held_size;
} sidecar_exchange_payload;

typedef struct sidecar_request_endpoints {
    char client_address[INET_ADDRSTRLEN];
    char server_address[INET_ADDRSTRLEN];
    int client_port;
    int server_port;
} sidecar_request_endpoints;

typedef struct sidecar_exchange_dependencies {
    const sidecar_options *options;
    msconnector_runtime *runtime;
    sidecar_spool_budget *spool_budget;
} sidecar_exchange_dependencies;

typedef struct sidecar_exchange_state {
    sidecar_owned_socket_stop client_stop;
    int client;
    /* Transaction request endpoints borrow these values until cleanup. */
    sidecar_request_endpoints endpoints;
    sidecar_exchange_dependencies dependencies;
    sidecar_deadline deadline;
    sidecar_client_monitor client_monitor;
    size_t header_limit;
    size_t count_limit;
    sidecar_exchange_payload payload;
    msconnector_runtime_transaction *transaction;
    msconnector_decision decision;
    msconnector_error error;
    int upstream;
    int result;
    int request_is_head;
    int response_held;
    int response_rejected;
    int response_blocked;
    int client_response_started;
    /* Set once the start of the body is recorded, or once a Phase 4 decision
     * has closed the contract, which then accepts no commit state. */
    int commit_state_final;
    int failure_status;
    int handled;
    sidecar_failure_origin failure_origin;
} sidecar_exchange_state;

static int sidecar_capture_request_endpoints(sidecar_exchange_state *state) {
    struct sockaddr_in client_endpoint = {0};
    struct sockaddr_in server_endpoint = {0};
    socklen_t client_size = sizeof(client_endpoint);
    socklen_t server_size = sizeof(server_endpoint);

    if (state == NULL ||
        getpeername(state->client, (struct sockaddr *)&client_endpoint, &client_size) != 0 ||
        getsockname(state->client, (struct sockaddr *)&server_endpoint, &server_size) != 0 ||
        client_size != sizeof(client_endpoint) || server_size != sizeof(server_endpoint) ||
        client_endpoint.sin_family != AF_INET || server_endpoint.sin_family != AF_INET ||
        inet_ntop(AF_INET, &client_endpoint.sin_addr,
                  state->endpoints.client_address,
                  sizeof(state->endpoints.client_address)) == NULL ||
        inet_ntop(AF_INET, &server_endpoint.sin_addr,
                  state->endpoints.server_address,
                  sizeof(state->endpoints.server_address)) == NULL) {
        return 0;
    }
    state->endpoints.client_port = (int)ntohs(client_endpoint.sin_port);
    state->endpoints.server_port = (int)ntohs(server_endpoint.sin_port);
    return state->endpoints.client_port > 0 && state->endpoints.server_port > 0;
}

static void sidecar_exchange_state_init(sidecar_exchange_state *state, int client,
                                        const sidecar_options *options,
                                        msconnector_runtime *runtime) {
    memset(state, 0, sizeof(*state));
    state->client = client;
    state->client_monitor.fd = client;
    state->dependencies.options = options;
    state->dependencies.runtime = runtime;
    state->deadline.at_ms = sidecar_now_ms() + options->timeout_ms;
    state->header_limit = msconnector_runtime_total_header_limit(runtime);
    state->count_limit = msconnector_runtime_header_count_limit(runtime);
    state->upstream = -1;
    state->payload.request_spool_fd = -1;
    state->failure_status = 502;
    state->failure_origin = SIDECAR_FAILURE_CONNECTOR;
}

static int sidecar_read_final_response_headers(sidecar_exchange_state *state) {
    for (;;) {
        char *block = NULL;
        size_t block_size = 0U;
        size_t bytes_sent = 0U;
        sidecar_headers headers;

        memset(&headers, 0, sizeof(headers));
        if (!sidecar_read_header_block(state->upstream, &state->deadline, state->header_limit,
                                       &block, &block_size)) {
            state->failure_origin = SIDECAR_FAILURE_UPSTREAM;
            return 0;
        }
        if (!sidecar_parse_headers(block, block_size, state->header_limit, state->count_limit,
                                   0, state->request_is_head, &headers) ||
            headers.upgrade || headers.status_code == 101) {
            sidecar_headers_release(&headers);
            free(block);
            state->failure_origin = SIDECAR_FAILURE_PROTOCOL;
            return 0;
        }
        if (headers.status_code >= 200) {
            state->payload.response_block = block;
            state->payload.response_size = block_size;
            state->payload.response_headers = headers;
            return 1;
        }
        if (!sidecar_write_interim_response_headers_observed(state->client, &headers,
                &state->deadline, &bytes_sent)) {
            if (bytes_sent > 0U) {
                state->client_response_started = 1;
            }
            sidecar_headers_release(&headers);
            free(block);
            state->failure_origin = SIDECAR_FAILURE_CLIENT;
            return 0;
        }
        sidecar_headers_release(&headers);
        free(block);
    }
}

static int sidecar_runtime_limits_supported(const msconnector_runtime *runtime) {
    return runtime != NULL &&
        msconnector_runtime_header_count_limit(runtime) <= MSCONNECTOR_MAX_HEADER_COUNT &&
        msconnector_runtime_total_header_limit(runtime) <= MSCONNECTOR_MAX_TOTAL_HEADER_BYTES;
}

/* Request data remains private and unlinked while native P2 runs.  Replay
 * starts only after its actual allow result; RAM use is one fixed IO chunk. */
static int sidecar_open_request_spool(int directory_fd) {
    unsigned char random[16];
    char name[sizeof("request-") + sizeof(random) * 2U];
    static const char hex[] = "0123456789abcdef";
    struct stat info;
    int descriptor;
    if (directory_fd < 0 || RAND_bytes(random, sizeof(random)) != 1) return -1;
    memcpy(name, "request-", 8U);
    for (size_t index = 0U; index < sizeof(random); ++index) {
        name[8U + index * 2U] = hex[random[index] >> 4U];
        name[9U + index * 2U] = hex[random[index] & 15U];
    }
    name[sizeof(name) - 1U] = '\0';
    descriptor = openat(directory_fd, name,
        O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC, 0600);
    if (descriptor < 0) return -1;
    if (unlinkat(directory_fd, name, 0) != 0) {
        close(descriptor);
        (void)unlinkat(directory_fd, name, 0);
        return -1;
    }
    if (fstat(descriptor, &info) != 0 || !S_ISREG(info.st_mode) ||
        info.st_uid != geteuid() || (info.st_mode & 0777) != 0600 || info.st_nlink != 0) {
        close(descriptor);
        return -1;
    }
    return descriptor;
}

static int sidecar_spool_ancestor_pair_safe(int parent_fd, int child_fd) {
    struct stat parent;
    struct stat child;
    if (fstat(parent_fd, &parent) != 0 || fstat(child_fd, &child) != 0 ||
        (parent.st_uid != geteuid() && parent.st_uid != 0) ||
        (child.st_uid != geteuid() && child.st_uid != 0)) return 0;
    return (parent.st_mode & (S_IWGRP | S_IWOTH)) == 0 ||
        ((parent.st_mode & S_ISVTX) != 0 && child.st_uid == geteuid());
}

static int sidecar_spool_directory_is_private(int directory_fd) {
    struct stat info;
    return fstat(directory_fd, &info) == 0 && info.st_uid == geteuid() &&
        (info.st_mode & 0777) == 0700;
}

/* Walk through pinned no-follow descriptors; a pathname replacement cannot
 * redirect later request file creation into another directory. */
static int sidecar_open_spool_directory(const char *path) {
    char copy[4096];
    const char *component;
    int directory_fd;
    if (path == NULL || strlen(path) >= sizeof(copy) ||
        !msconnector_runtime_private_directory_ancestors_are_safe(path)) return -1;
    memcpy(copy, path, strlen(path) + 1U);
    directory_fd = open("/", O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
    if (directory_fd < 0) return -1;
    component = copy + 1U;
    while (*component != '\0') {
        char *separator = strchr(component, '/');
        int next;
        if (separator != NULL) *separator = '\0';
        next = openat(directory_fd, component,
            O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC);
        if (next < 0 || !sidecar_spool_ancestor_pair_safe(directory_fd, next)) {
            if (next >= 0) close(next);
            close(directory_fd);
            return -1;
        }
        close(directory_fd);
        directory_fd = next;
        if (separator == NULL) break;
        component = separator + 1U;
    }
    if (!sidecar_spool_directory_is_private(directory_fd)) {
        close(directory_fd);
        return -1;
    }
    /* The lifetime lock prevents independent processes from bypassing the
     * aggregate admission budget in the same pinned directory. */
    if (flock(directory_fd, LOCK_EX | LOCK_NB) != 0) {
        close(directory_fd);
        return -1;
    }
    struct statvfs filesystem;
    if (fstatvfs(directory_fd, &filesystem) != 0 ||
        filesystem.f_frsize == 0 || (filesystem.f_flag & ST_RDONLY) != 0) {
        close(directory_fd);
        return -1;
    }
    /* Readiness proves private file creation, including read-only filesystem
     * failures, without retaining a filename or a descriptor. */
    int probe = sidecar_open_request_spool(directory_fd);
    if (probe < 0) { close(directory_fd); return -1; }
    close(probe);
    return directory_fd;
}

static int sidecar_prepare_spool_directory(sidecar_options *options) {
    char parent[4096];
    const char *path = options->spool_directory;
    if (path == NULL) {
        char *separator;
        if (options->config == NULL || strlen(options->config) >= sizeof(parent)) return 0;
        memcpy(parent, options->config, strlen(options->config) + 1U);
        separator = strrchr(parent, '/');
        if (separator == NULL || separator == parent) return 0;
        *separator = '\0';
        path = parent;
    }
    options->spool_directory_fd = sidecar_open_spool_directory(path);
    return options->spool_directory_fd >= 0;
}

/* Checked arithmetic uses unprivileged available blocks, never f_bfree. */
static int sidecar_spool_space(int fd, size_t requested, size_t reserve,
                               size_t *rounded) {
    struct statvfs filesystem;
    if (fstatvfs(fd, &filesystem) != 0) return 0;
    if ((filesystem.f_flag & ST_RDONLY) != 0 || filesystem.f_frsize == 0 ||
        filesystem.f_frsize > SIZE_MAX || filesystem.f_bavail > SIZE_MAX) {
        errno = EOVERFLOW;
        return 0;
    }
    size_t block = (size_t)filesystem.f_frsize;
    size_t blocks = requested / block;
    if (requested % block != 0) ++blocks;
    if (blocks > SIZE_MAX / block || (size_t)filesystem.f_bavail > SIZE_MAX / block) {
        errno = EOVERFLOW;
        return 0;
    }
    *rounded = blocks * block;
    size_t available = (size_t)filesystem.f_bavail * block;
    if (available < reserve || *rounded > available - reserve) {
        errno = ENOSPC;
        return 0;
    }
    return 1;
}

static void sidecar_release_request_spool(sidecar_exchange_state *state) {
    sidecar_spool_budget *budget = state->dependencies.spool_budget;
    if (state->payload.request_spool_fd >= 0) {
        /* Release the actual disk extent before making capacity reusable. */
        close(state->payload.request_spool_fd);
        state->payload.request_spool_fd = -1;
    }
    if (state->payload.spool_reservation != 0U) {
        (void)pthread_mutex_lock(&budget->lock);
        budget->reserved -= state->payload.spool_reservation;
        state->payload.spool_reservation = 0U;
        (void)pthread_mutex_unlock(&budget->lock);
    }
}

/* Grows the private spool to `needed` bytes before any of them reaches the
 * engine. The first call opens the spool; later calls extend the same
 * reservation, so chunked and Content-Length bodies share one disk budget. */
static int sidecar_reserve_request_spool(sidecar_exchange_state *state, size_t needed) {
    sidecar_spool_budget *budget = state->dependencies.spool_budget;
    int directory_fd = state->dependencies.options->spool_directory_fd;
    size_t rounded = 0U;
    off_t length = (off_t)needed;
    int attempted_allocation = 0;
    int result = 0;
    int allocation_error;
    /* Regular-file allocation is synchronous; deadline checks bound the
     * exchange before/after it, but cannot cancel a blocked filesystem call. */
    if (needed <= state->payload.spool_reservation) return 1;
    state->failure_status = 503;
    if (length < 0 || (uintmax_t)length != (uintmax_t)needed) {
        errno = EOVERFLOW;
        return 0;
    }
    if (sidecar_remaining(&state->deadline) == 0) return 0;
    (void)pthread_mutex_lock(&budget->lock);
    if (sidecar_remaining(&state->deadline) == 0 ||
        !sidecar_spool_space(directory_fd, needed - state->payload.spool_reservation,
            budget->free_reserve, &rounded)) goto done;
    if (budget->reserved > budget->capacity || rounded > budget->capacity - budget->reserved) {
        errno = ENOSPC;
        goto done;
    }
    if (state->payload.request_spool_fd < 0) {
        state->payload.request_spool_fd = sidecar_open_request_spool(directory_fd);
        if (state->payload.request_spool_fd < 0) goto done;
    }
    attempted_allocation = 1;
    allocation_error = posix_fallocate(state->payload.request_spool_fd, 0, length);
    if (allocation_error != 0) { errno = allocation_error; goto done; }
    /* Other filesystem users can consume space between the first check and
     * allocation. A failed post-check closes even an existing grown spool. */
    size_t ignored;
    if (!sidecar_spool_space(directory_fd, 0U, budget->free_reserve, &ignored) ||
        sidecar_remaining(&state->deadline) == 0) goto done;
    budget->reserved += rounded;
    state->payload.spool_reservation += rounded;
    state->failure_status = 502;
    result = 1;
done:
    if (!result && attempted_allocation) {
        int saved_errno = errno;
        /* A failed growth may have allocated blocks that were not yet added
         * to the budget. Close the extent before releasing its old charge. */
        close(state->payload.request_spool_fd);
        state->payload.request_spool_fd = -1;
        budget->reserved -= state->payload.spool_reservation;
        state->payload.spool_reservation = 0U;
        errno = saved_errno;
    }
    (void)pthread_mutex_unlock(&budget->lock);
    return result;
}

static int sidecar_admit_request_spool(sidecar_exchange_state *state) {
    return sidecar_reserve_request_spool(state, state->payload.request_headers.content_length);
}

/* Admits, inspects and spools one request body block, in that order. */
static int sidecar_spool_request_bytes(sidecar_exchange_state *state,
                                       const unsigned char *data, size_t size) {
    size_t written = 0U;
    if (!sidecar_reserve_request_spool(state, state->payload.body_read + size)) return 0;
    if (msconnector_runtime_transaction_append_request_body_chunk(state->transaction,
            data, size, &state->error) != 1) {
        state->failure_status = msconnector_runtime_error_http_status(state->dependencies.runtime,
            state->error.code);
        return 0;
    }
    while (written < size) {
        ssize_t count = write(state->payload.request_spool_fd, data + written, size - written);
        if (count < 0 && errno == EINTR) continue;
        if (count <= 0) { state->failure_status = 503; return 0; }
        written += (size_t)count;
    }
    state->payload.body_read += size;
    return 1;
}

static int sidecar_read_request_body(sidecar_exchange_state *state) {
    unsigned char chunk[SIDECAR_IO_CHUNK];
    while (state->payload.body_read < state->payload.request_headers.content_length) {
        size_t received;
        size_t wanted = state->payload.request_headers.content_length - state->payload.body_read;
        if (wanted > sizeof(chunk)) wanted = sizeof(chunk);
        if (!sidecar_recv_some(state->client, chunk, wanted, &state->deadline, &received)) {
            state->failure_origin = SIDECAR_FAILURE_CLIENT; return 0;
        }
        if (!sidecar_spool_request_bytes(state, chunk, received)) return 0;
    }
    return 1;
}

/* Decodes a chunked request body into the private spool. Each decoded block is
 * admitted to disk before the engine sees it, as for Content-Length. The
 * upstream request then carries the decoded length instead of the coding. */
static int sidecar_read_chunked_request_body(sidecar_exchange_state *state) {
    unsigned char chunk[SIDECAR_IO_CHUNK];
    sidecar_chunk_decoder decoder;
    memset(&decoder, 0, sizeof(decoder));
    while (decoder.state != SIDECAR_CHUNK_DONE) {
        size_t received;
        size_t decoded;
        if (sidecar_remaining(&state->deadline) == 0 ||
            !sidecar_recv_some(state->client, chunk, sizeof(chunk), &state->deadline, &received)) {
            state->failure_origin = SIDECAR_FAILURE_CLIENT;
            return 0;
        }
        decoded = sidecar_chunked_decode(&decoder, chunk, received);
        if (decoder.state == SIDECAR_CHUNK_MALFORMED ||
            decoded > SIZE_MAX - state->payload.body_read) {
            state->failure_origin = SIDECAR_FAILURE_PROTOCOL;
            state->failure_status = 400;
            return 0;
        }
        if (decoded > 0U && !sidecar_spool_request_bytes(state, chunk, decoded)) return 0;
    }
    state->payload.request_headers.content_length = state->payload.body_read;
    return 1;
}

static int sidecar_replay_request_body(const sidecar_exchange_state *state) {
    unsigned char chunk[SIDECAR_IO_CHUNK];
    size_t replayed = 0U;
    if (state->payload.body_read == 0U) return 1;
    if (lseek(state->payload.request_spool_fd, 0, SEEK_SET) < 0) return 0;
    while (replayed < state->payload.body_read) {
        size_t wanted = state->payload.body_read - replayed;
        ssize_t count;
        if (wanted > sizeof(chunk)) wanted = sizeof(chunk);
        count = read(state->payload.request_spool_fd, chunk, wanted);
        if (count < 0 && errno == EINTR) continue;
        if (count <= 0 || (size_t)count > wanted || !sidecar_send_all(state->upstream,
                chunk, (size_t)count, &state->deadline)) return 0;
        replayed += (size_t)count;
    }
    return 1;
}

/* Frames one decoded block as a chunk in a single write. `bytes_sent`
 * counts every byte that reached the client, framing included. */
static int sidecar_chunked_send(int fd, const unsigned char *data, size_t size,
                                const sidecar_deadline *deadline, size_t *bytes_sent) {
    unsigned char frame[SIDECAR_IO_CHUNK + 2U * sizeof(size_t) + 4U];
    int prefix;
    *bytes_sent = 0U;
    if (size == 0U || size > SIDECAR_IO_CHUNK) return 0;
    prefix = snprintf((char *)frame, sizeof(frame), "%zx\r\n", size);
    if (prefix <= 0 || (size_t)prefix + size + 2U > sizeof(frame)) return 0;
    memcpy(frame + prefix, data, size);
    memcpy(frame + (size_t)prefix + size, "\r\n", 2U);
    return sidecar_send_all_observed(fd, frame, (size_t)prefix + size + 2U, deadline,
                                     bytes_sent);
}

/* Reads upstream bytes until the decoder yields data, reaches the last chunk,
 * or fails. An upstream EOF before the last chunk is a failure, never EOS. */
static int sidecar_chunked_receive_response(sidecar_exchange_state *state,
        unsigned char *chunk, size_t capacity, size_t *received, int *clean_eof) {
    sidecar_chunk_decoder *decoder = &state->payload.response_decoder;
    *received = 0U;
    *clean_eof = 0;
    while (decoder->state != SIDECAR_CHUNK_DONE) {
        size_t raw = 0U;
        if (decoder->state == SIDECAR_CHUNK_MALFORMED ||
            sidecar_remaining(&state->deadline) == 0 ||
            !sidecar_recv_some(state->upstream, chunk, capacity, &state->deadline, &raw)) {
            return 0;
        }
        *received = sidecar_chunked_decode(decoder, chunk, raw);
        if (decoder->state == SIDECAR_CHUNK_MALFORMED) return 0;
        if (*received > 0U) return 1;
    }
    *clean_eof = 1;
    return 1;
}

/* The last chunk follows the P4 outcome, so a Strict abort or any failure
 * leaves the client with a visibly incomplete message. */
static int sidecar_chunked_finish_response(sidecar_exchange_state *state) {
    static const unsigned char last_chunk[] = "0\r\n\r\n";
    if (!state->payload.response_headers.chunked || state->payload.response_headers.no_body) {
        return 1;
    }
    if (sidecar_send_all(state->client, last_chunk, sizeof(last_chunk) - 1U,
                         &state->deadline)) return 1;
    state->failure_origin = SIDECAR_FAILURE_CLIENT;
    return 0;
}

static int sidecar_receive_response_chunk(sidecar_exchange_state *state,
        unsigned char *chunk, size_t capacity, size_t *received, int *clean_eof) {
    size_t wanted = capacity;
    *clean_eof = 0;
    if (state->payload.response_headers.chunked) {
        return sidecar_chunked_receive_response(state, chunk, capacity, received, clean_eof);
    }
    if (!state->payload.response_headers.has_content_length) {
        return sidecar_recv_some_or_eof(state->upstream, chunk, wanted,
            &state->deadline, received, clean_eof);
    }
    if (wanted > state->payload.response_headers.content_length - state->payload.body_read) {
        wanted = state->payload.response_headers.content_length - state->payload.body_read;
    }
    return sidecar_recv_some(state->upstream, chunk, wanted,
        &state->deadline, received);
}

static int sidecar_forward_response(sidecar_exchange_state *state);

static int sidecar_send_response_chunk(sidecar_exchange_state *state,
        const unsigned char *data, size_t size) {
    size_t bytes_sent = 0U;
    const int sent = state->payload.response_headers.chunked ?
        sidecar_chunked_send(state->client, data, size, &state->deadline, &bytes_sent) :
        sidecar_send_all_observed(state->client, data, size, &state->deadline, &bytes_sent);
    if (!sent) {
        if (bytes_sent > 0U) {
            (void)msconnector_runtime_transaction_set_response_commit_state_checked(
                state->transaction, 1, 1, &state->error);
        }
        state->failure_origin = SIDECAR_FAILURE_CLIENT;
        return 0;
    }
    if (state->commit_state_final) return 1;
    if (msconnector_runtime_transaction_set_response_commit_state_checked(
            state->transaction, 1, 1, &state->error) != 1) {
        state->failure_status = msconnector_runtime_error_http_status(
            state->dependencies.runtime, state->error.code);
        return 0;
    }
    state->commit_state_final = 1;
    return 1;
}

static int sidecar_hold_response_bytes(sidecar_exchange_state *state,
        const unsigned char *data, size_t size) {
    if (state->payload.held == NULL) {
        state->payload.held = malloc(MSCONNECTOR_PHASE4_HOLD_BYTES);
        if (state->payload.held == NULL) return 0;
    }
    memcpy(state->payload.held + state->payload.held_size, data, size);
    state->payload.held_size += size;
    return 1;
}

/* Sends what waited for Phase 4: the headers if they are still held, then the
 * held bytes. */
static int sidecar_release_held_response(sidecar_exchange_state *state) {
    size_t offset = 0U;
    if (state->response_held && !sidecar_forward_response(state)) return 0;
    state->response_held = 0;
    while (offset < state->payload.held_size) {
        size_t size = state->payload.held_size - offset;
        if (size > SIDECAR_IO_CHUNK) size = SIDECAR_IO_CHUNK;
        if (!sidecar_send_response_chunk(state, state->payload.held + offset, size)) return 0;
        offset += size;
    }
    state->payload.held_size = 0U;
    return 1;
}

static int sidecar_deliver_response_chunk(sidecar_exchange_state *state,
        const unsigned char *data, size_t size) {
    if (state->response_held) {
        if (size <= MSCONNECTOR_PHASE4_HOLD_BYTES - state->payload.held_size) {
            return sidecar_hold_response_bytes(state, data, size);
        }
        if (!sidecar_release_held_response(state)) return 0;
    }
    /* The end of a Content-Length body completes the message, so it waits for
     * Phase 4 as the last chunk of a chunked body does. */
    if (state->payload.response_headers.has_content_length &&
        size == state->payload.response_headers.content_length - state->payload.body_read) {
        return sidecar_hold_response_bytes(state, data, size);
    }
    return sidecar_send_response_chunk(state, data, size);
}

static void sidecar_begin_response_hold(sidecar_exchange_state *state) {
    const sidecar_headers *headers = &state->payload.response_headers;
    const msconnector_header *type = msconnector_headers_find_first(
        headers->items, headers->count, "Content-Type");
    int64_t length = -1;
    if (headers->no_body) length = 0;
    else if (headers->has_content_length) {
        length = headers->content_length > MSCONNECTOR_PHASE4_HOLD_BYTES ?
            (int64_t)MSCONNECTOR_PHASE4_HOLD_BYTES + 1 : (int64_t)headers->content_length;
    }
    state->response_held = msconnector_phase4_hold_applies(
        msconnector_runtime_phase4_mode(state->dependencies.runtime),
        type == NULL ? NULL : type->value, type == NULL ? 0U : type->value_size, length);
}

static int sidecar_read_response_body(sidecar_exchange_state *state) {
    unsigned char chunk[SIDECAR_IO_CHUNK];
    const int close_delimited = !state->payload.response_headers.has_content_length;
    if (state->handled) return 0;
    while (close_delimited ||
           state->payload.body_read < state->payload.response_headers.content_length) {
        size_t received;
        int clean_eof;
        if (!sidecar_receive_response_chunk(state, chunk, sizeof(chunk),
                                            &received, &clean_eof)) {
            state->failure_origin =
                state->payload.response_decoder.state == SIDECAR_CHUNK_MALFORMED ?
                SIDECAR_FAILURE_PROTOCOL : SIDECAR_FAILURE_UPSTREAM;
            return 0;
        }
        if (clean_eof) return 1;
        if (received > SIZE_MAX - state->payload.body_read) {
            state->failure_origin = SIDECAR_FAILURE_PROTOCOL;
            return 0;
        }
        if (msconnector_runtime_transaction_append_response_body_chunk(
                state->transaction, chunk, received,
                &state->error) != 1) {
            state->failure_origin = SIDECAR_FAILURE_CONNECTOR;
            return 0;
        }
        if (msconnector_runtime_transaction_response_body_rejected(state->transaction)) {
            state->response_rejected = 1;
            return 1;
        }
        if (!sidecar_deliver_response_chunk(state, chunk, received)) return 0;
        state->payload.body_read += received;
    }
    return 1;
}

static void sidecar_finish_decision(sidecar_exchange_state *state) {
    if (!sidecar_write_decision(state->client, &state->decision, &state->deadline, &state->client_stop)) {
        sidecar_record_decision_delivery_failure(state->client, &state->client_stop, state->transaction, &state->decision,
                                                  &state->error);
    } else {
        sidecar_record_action(state->transaction, &state->decision, &state->error);
    }
    (void)msconnector_runtime_transaction_finish(state->transaction, &state->error);
    state->handled = 1;
}

static int sidecar_forward_response(sidecar_exchange_state *state) {
    char status_line[64];
    size_t header_bytes_sent = 0U;

    (void)snprintf(status_line, sizeof(status_line), "HTTP/1.1 %d Proxied\r\n",
                   state->payload.response_headers.status_code);
    if (!sidecar_write_upstream_response_headers_observed(state->client, status_line,
            &state->payload.response_headers, &state->deadline, &header_bytes_sent)) {
        /* A partial downstream header is already an owned response stream.
         * Do not let the generic exchange error append a second 5xx response;
         * the worker closes this client after recording the typed failure. */
        if (header_bytes_sent > 0U) {
            state->client_response_started = 1;
            (void)msconnector_runtime_transaction_set_response_commit_state_checked(
                state->transaction, 1, 0, &state->error);
        }
        state->failure_origin = SIDECAR_FAILURE_CLIENT;
        return 0;
    }
    state->client_response_started = 1;
    if (msconnector_runtime_transaction_set_response_commit_state_checked(
            state->transaction, 1, 0, &state->error) != 1) {
        state->failure_status = msconnector_runtime_error_http_status(
            state->dependencies.runtime, state->error.code);
        return 0;
    }
    return 1;
}

static int sidecar_receipt_sha256(const char *value,
                                  char encoded[SIDECAR_RECEIPT_HEX_SIZE + 1U]) {
    static const char hexadecimal[] = "0123456789abcdef";
    unsigned char digest[SHA256_DIGEST_LENGTH];
    size_t length;

    if (value == NULL || encoded == NULL || value[0] == '\0') {
        return 0;
    }
    length = strlen(value);
    if (SHA256((const unsigned char *)value, length, digest) == NULL) {
        return 0;
    }
    for (size_t index = 0U; index < SHA256_DIGEST_LENGTH; ++index) {
        encoded[index * 2U] = hexadecimal[digest[index] >> 4U];
        encoded[index * 2U + 1U] = hexadecimal[digest[index] & 0x0fU];
    }
    encoded[SIDECAR_RECEIPT_HEX_SIZE] = '\0';
    return 1;
}

static int sidecar_receipt_binding_valid(const char *binding) {
    if (binding == NULL || strlen(binding) != SIDECAR_RECEIPT_BINDING_SIZE) {
        return 0;
    }
    for (size_t index = 0U; index < SIDECAR_RECEIPT_BINDING_SIZE; ++index) {
        if ((binding[index] < '0' || binding[index] > '9') &&
            (binding[index] < 'a' || binding[index] > 'f')) {
            return 0;
        }
    }
    return 1;
}

static int sidecar_publish_receipt(const char *path, const char *encoded, int length) {
    struct stat parent_info;
    char temporary[1024];
    int descriptor = -1;
    int descriptor_flags;
    int temporary_length;
    int result = 0;

    if (path == NULL || path[0] != '/' || encoded == NULL || length <= 0 ||
        strlen(path) >= sizeof(temporary) - sizeof(".tmp.XXXXXX")) return 0;
    {
        const char *slash = strrchr(path, '/');
        char parent[1024];
        size_t parent_length = slash == path ? 1U : (size_t)(slash - path);
        if (parent_length >= sizeof(parent)) return 0;
        memcpy(parent, path, parent_length);
        parent[parent_length] = '\0';
        if (lstat(parent, &parent_info) != 0 || parent_info.st_uid != geteuid() ||
            (parent_info.st_mode & 0077) != 0 || !S_ISDIR(parent_info.st_mode)) return 0;
    }
    temporary_length = snprintf(temporary, sizeof(temporary), "%s.tmp.XXXXXX", path);
    if (temporary_length < 0 || (size_t)temporary_length >= sizeof(temporary)) return 0;
    descriptor = mkstemp(temporary);
    if (descriptor < 0) return 0;
    descriptor_flags = fcntl(descriptor, F_GETFD, 0);
    if (fchmod(descriptor, 0600) != 0 || descriptor_flags < 0 ||
        fcntl(descriptor, F_SETFD, descriptor_flags | FD_CLOEXEC) != 0 ||
        write(descriptor, encoded, (size_t)length) != (ssize_t)length ||
        fsync(descriptor) != 0) {
        (void)close(descriptor);
        (void)unlink(temporary);
        return 0;
    }
    if (close(descriptor) != 0) {
        (void)unlink(temporary);
        return 0;
    }
    /* link() gives the final name atomically without allowing replacement of
     * an existing receipt, unlike rename(). */
    if (link(temporary, path) == 0) result = 1;
    (void)unlink(temporary);
    return result;
}

static const char *sidecar_receipt_phase_sequence(unsigned int phase_mask) {
    switch (phase_mask) {
    case 0U:
        return "[]";
    case MSCONNECTOR_TRANSACTION_PHASE_MASK_P1:
        return "[\"P1\"]";
    case MSCONNECTOR_TRANSACTION_PHASE_MASK_P1 |
            MSCONNECTOR_TRANSACTION_PHASE_MASK_P2:
        return "[\"P1\",\"P2\"]";
    case MSCONNECTOR_TRANSACTION_PHASE_MASK_P1 |
            MSCONNECTOR_TRANSACTION_PHASE_MASK_P2 |
            MSCONNECTOR_TRANSACTION_PHASE_MASK_P3:
        return "[\"P1\",\"P2\",\"P3\"]";
    case MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL:
        return "[\"P1\",\"P2\",\"P3\",\"P4\"]";
    default:
        return NULL;
    }
}

static const char *sidecar_receipt_last_completed_phase(int phase) {
    switch (phase) {
    case -1:
        return "none";
    case MSCONNECTOR_PHASE_REQUEST_HEADERS:
        return "P1";
    case MSCONNECTOR_PHASE_REQUEST_BODY:
        return "P2";
    case MSCONNECTOR_PHASE_RESPONSE_HEADERS:
        return "P3";
    case MSCONNECTOR_PHASE_RESPONSE_BODY:
        return "P4";
    default:
        return NULL;
    }
}

static int sidecar_write_allow_receipt(
    const msconnector_runtime_transaction_snapshot *snapshot, int visible_status) {
    const char *path = getenv("STOCK_SIDECAR_RECEIPT_PATH");
    const char *binding = getenv("STOCK_SIDECAR_RECEIPT_BINDING");
    char encoded[4096];
    char transaction_digest[SIDECAR_RECEIPT_HEX_SIZE + 1U];
    char binding_digest[SIDECAR_RECEIPT_HEX_SIZE + 1U];
    int length;

    if (path == NULL || *path == '\0') return 1;
    if (snapshot == NULL || !sidecar_receipt_binding_valid(binding) ||
        snapshot->contract.completed_phase_mask != MSCONNECTOR_TRANSACTION_PHASE_MASK_ALL ||
        snapshot->contract.engine_decision != MSCONNECTOR_TRANSACTION_DECISION_ALLOW ||
        snapshot->contract.action != MSCONNECTOR_DECISION_ACTION_ALLOW ||
        snapshot->contract.status != MSCONNECTOR_TRANSACTION_STATUS_CLEANED ||
        !snapshot->contract.cleanup_started || !snapshot->contract.cleanup_complete ||
        !snapshot->finished || !snapshot->response_headers_processed ||
        !snapshot->response_headers_sent || !snapshot->response_body.finished ||
        !snapshot->contract.response_committed || visible_status < 100 ||
        visible_status > 599 ||
        !sidecar_receipt_sha256(snapshot->contract.transaction_id, transaction_digest) ||
        !sidecar_receipt_sha256(binding, binding_digest)) return 0;
    length = snprintf(encoded, sizeof(encoded),
        "{\"schema_version\":1,\"connector\":\"lighttpd\","
        "\"connector_profile\":\"lighttpd-stock-sidecar\","
        "\"integration_mode\":\"traffic-owning-sidecar\","
        "\"transport_version\":\"HTTP/1.1\","
        "\"phase_observation\":\"runtime_snapshot_after_cleanup\","
        "\"observed_phase_sequence\":[\"P1\",\"P2\",\"P3\",\"P4\"],"
        "\"transaction_id_sha256\":\"%s\","
        "\"receipt_binding_sha256\":\"%s\","
        "\"request_body_bytes\":%" PRIu64 ",\"response_body_bytes\":%" PRIu64 ","
        "\"engine_decision\":\"allow\",\"actual_host_action\":\"allow\","
        "\"original_http_status\":%d,\"visible_http_status\":%d,"
        "\"response_committed\":true,\"cleanup_status\":\"complete\","
        "\"cleanup_complete\":true,"
        "\"payloads_persisted\":false,\"opaque_handles_persisted\":false}\n",
        transaction_digest, binding_digest, snapshot->request_body.bytes_seen,
        snapshot->response_body.bytes_seen, snapshot->response_original_status,
        visible_status);
    if (length < 0 || (size_t)length >= sizeof(encoded)) return 0;
    return sidecar_publish_receipt(path, encoded, length);
}

static int sidecar_write_non_allow_receipt(
    const msconnector_runtime_transaction_snapshot *snapshot) {
    const char *path = getenv("STOCK_SIDECAR_RECEIPT_PATH");
    const char *binding = getenv("STOCK_SIDECAR_RECEIPT_BINDING");
    const char *phase_sequence;
    const char *last_phase;
    const char *engine_decision;
    const char *contract_action;
    const char *error_class;
    const char *mode;
    char encoded[4096];
    char transaction_digest[SIDECAR_RECEIPT_HEX_SIZE + 1U];
    char binding_digest[SIDECAR_RECEIPT_HEX_SIZE + 1U];
    int length;

    if (path == NULL || *path == '\0') return 1;
    if (snapshot == NULL || !sidecar_receipt_binding_valid(binding) ||
        snapshot->contract.status != MSCONNECTOR_TRANSACTION_STATUS_CLEANED ||
        !snapshot->contract.cleanup_started || !snapshot->contract.cleanup_complete ||
        !snapshot->finished || snapshot->response_original_status < 0 ||
        snapshot->response_original_status > 599) return 0;
    phase_sequence = sidecar_receipt_phase_sequence(snapshot->contract.completed_phase_mask);
    last_phase = sidecar_receipt_last_completed_phase(snapshot->contract.last_completed_phase);
    engine_decision = msconnector_transaction_decision_kind_name(
        snapshot->contract.engine_decision);
    contract_action = msconnector_decision_action_name(snapshot->contract.action);
    error_class = msconnector_transaction_error_class_name(snapshot->contract.error_class);
    if (snapshot->contract.mode == MSCONNECTOR_TRANSACTION_MODE_SAFE) {
        mode = "safe";
    } else if (snapshot->contract.mode == MSCONNECTOR_TRANSACTION_MODE_STRICT) {
        mode = "strict";
    } else {
        mode = NULL;
    }
    if (phase_sequence == NULL || last_phase == NULL || mode == NULL ||
        strcmp(engine_decision, "unknown") == 0 ||
        strcmp(contract_action, "unknown") == 0 ||
        strcmp(error_class, "unknown") == 0 ||
        (snapshot->contract.engine_decision == MSCONNECTOR_TRANSACTION_DECISION_ALLOW &&
         snapshot->contract.action == MSCONNECTOR_DECISION_ACTION_ALLOW &&
         snapshot->contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE) ||
        !sidecar_receipt_sha256(snapshot->contract.transaction_id, transaction_digest) ||
        !sidecar_receipt_sha256(binding, binding_digest)) return 0;
    length = snprintf(encoded, sizeof(encoded),
        "{\"schema_version\":2,\"receipt_kind\":\"non_allow\","
        "\"connector\":\"lighttpd\","
        "\"connector_profile\":\"lighttpd-stock-sidecar\","
        "\"integration_mode\":\"traffic-owning-sidecar\","
        "\"transport_version\":\"HTTP/1.1\","
        "\"phase_observation\":\"runtime_snapshot_after_cleanup\","
        "\"observed_phase_sequence\":%s,\"last_completed_phase\":\"%s\","
        "\"transaction_id_sha256\":\"%s\","
        "\"receipt_binding_sha256\":\"%s\","
        "\"request_body_bytes\":%" PRIu64 ",\"request_body_truncated\":%s,"
        "\"response_body_bytes\":%" PRIu64 ",\"response_body_truncated\":%s,"
        "\"engine_decision\":\"%s\",\"contract_action\":\"%s\","
        "\"error_class\":\"%s\",\"mode\":\"%s\","
        "\"original_http_status\":%d,\"response_committed\":%s,"
        "\"response_headers_processed\":%s,\"response_headers_sent\":%s,"
        "\"response_body_finished\":%s,"
        "\"created_at_ms\":%llu,\"completed_at_ms\":%llu,"
        "\"cleanup_at_ms\":%llu,\"cleanup_status\":\"complete\","
        "\"cleanup_complete\":true,\"payloads_persisted\":false,"
        "\"opaque_handles_persisted\":false}\n",
        phase_sequence, last_phase, transaction_digest, binding_digest,
        snapshot->request_body.bytes_seen,
        snapshot->request_body.truncated ? "true" : "false",
        snapshot->response_body.bytes_seen,
        snapshot->response_body.truncated ? "true" : "false",
        engine_decision, contract_action, error_class, mode,
        snapshot->response_original_status,
        snapshot->contract.response_committed ? "true" : "false",
        snapshot->response_headers_processed ? "true" : "false",
        snapshot->response_headers_sent ? "true" : "false",
        snapshot->response_body.finished ? "true" : "false",
        (unsigned long long)snapshot->contract.created_at_ms,
        (unsigned long long)snapshot->contract.completed_at_ms,
        (unsigned long long)snapshot->contract.cleanup_at_ms);
    if (length < 0 || (size_t)length >= sizeof(encoded)) return 0;
    return sidecar_publish_receipt(path, encoded, length);
}

static int sidecar_exchange_request(sidecar_exchange_state *state) {
    msconnector_request request;
    const char *host = "";
    if (!sidecar_read_header_block(state->client, &state->deadline, state->header_limit,
                                   &state->payload.request_block, &state->payload.request_size) ||
        !sidecar_parse_headers(state->payload.request_block, state->payload.request_size, state->header_limit,
                                state->count_limit, 1, 0, &state->payload.request_headers) ||
        state->payload.request_headers.upgrade) {
        (void)sidecar_write_error(state->client,
            state->payload.request_headers.too_large ||
                state->payload.request_size >= state->header_limit ? 431 : 400,
            &state->deadline);
        state->handled = 1;
        return 0;
    }
    if (sidecar_headers_has_name(&state->payload.request_headers, "Expect")) {
        (void)sidecar_write_error(state->client, 417, &state->deadline);
        state->handled = 1;
        return 0;
    }
    state->request_is_head = strcmp(state->payload.request_headers.method, "HEAD") == 0;
    for (size_t i = 0U; i < state->payload.request_headers.count; ++i) {
        if (strcasecmp(state->payload.request_headers.items[i].name, "Host") == 0) {
            host = state->payload.request_headers.items[i].value;
            break;
        }
    }
    if (!sidecar_capture_request_endpoints(state)) return 0;
    memset(&request, 0, sizeof(request));
    request.method = state->payload.request_headers.method;
    request.uri = state->payload.request_headers.uri;
    request.http_version = state->payload.request_headers.version;
    request.hostname = host;
    request.client.address = state->endpoints.client_address;
    request.client.port = state->endpoints.client_port;
    request.server.address = state->endpoints.server_address;
    request.server.port = state->endpoints.server_port;
    request.headers = state->payload.request_headers.items;
    request.header_count = state->payload.request_headers.count;
    if (msconnector_runtime_transaction_begin_request_stream(state->dependencies.runtime, &request, NULL,
                                               &state->transaction, &state->decision,
                                               &state->error) != 1) {
        return 0;
    }
    if (msconnector_decision_is_disruptive(&state->decision)) {
        sidecar_finish_decision(state);
        return 0;
    }
    if (state->payload.request_headers.chunked) {
        if (!sidecar_read_chunked_request_body(state)) return 0;
    } else if (state->payload.request_headers.content_length > 0U &&
        (!sidecar_admit_request_spool(state) || !sidecar_read_request_body(state))) return 0;
    if (msconnector_runtime_transaction_finish_request_body(state->transaction,
                                                              &state->decision,
                                                              &state->error) != 1) return 0;
    if (msconnector_decision_is_disruptive(&state->decision)) {
        sidecar_finish_decision(state);
        return 0;
    }
    return 1;
}

static int sidecar_finish_strict_response(sidecar_exchange_state *state) {
    if (sidecar_shutdown_owned_socket(state->client, &state->client_stop)) {
        (void)msconnector_runtime_transaction_record_host_action(
            state->transaction, &state->decision,
            MSCONNECTOR_DECISION_ACTION_ABORT_CONNECTION,
            0, "connection_aborted", 1, &state->error);
    } else {
        sidecar_record_decision_delivery_failure(state->client, &state->client_stop,
            state->transaction, &state->decision, &state->error);
    }
    (void)msconnector_runtime_transaction_finish(state->transaction, &state->error);
    state->handled = 1;
    return 0;
}

static int sidecar_exchange_response(sidecar_exchange_state *state) {
    msconnector_response response;
    state->deadline.client_monitor = &state->client_monitor;
    state->upstream = sidecar_connect(state->dependencies.options->upstream,
                                      &state->deadline);
    if (state->upstream < 0) {
        state->failure_origin = SIDECAR_FAILURE_UPSTREAM;
        return 0;
    }
    {
        char request_line[MSCONNECTOR_TRANSACTION_CONTRACT_METHOD_SIZE +
            MSCONNECTOR_TRANSACTION_CONTRACT_URI_SIZE + sizeof(" HTTP/1.1\r\n")];
        int request_line_size = snprintf(request_line, sizeof(request_line),
            "%s %s HTTP/1.1\r\n", state->payload.request_headers.method,
            state->payload.request_headers.uri);
        if (request_line_size < 0 || (size_t)request_line_size >= sizeof(request_line)) {
            state->failure_origin = SIDECAR_FAILURE_PROTOCOL;
            return 0;
        }
        if (!sidecar_write_upstream_request(state->upstream, request_line,
                &state->payload.request_headers, NULL, 0U,
                &state->deadline)) {
            state->failure_origin = SIDECAR_FAILURE_UPSTREAM;
            return 0;
        }
    }
    if (!sidecar_replay_request_body(state)) { state->failure_origin = SIDECAR_FAILURE_UPSTREAM; return 0; }
    if (!sidecar_read_final_response_headers(state)) return 0;
    memset(&response, 0, sizeof(response));
    response.status = state->payload.response_headers.status_code;
    response.http_version = state->payload.response_headers.version;
    response.headers = state->payload.response_headers.items;
    response.header_count = state->payload.response_headers.count;
    if (msconnector_runtime_transaction_process_response_headers(state->transaction,
            &response, &state->decision, &state->error) != 1) return 0;
    state->response_blocked = msconnector_decision_is_disruptive(&state->decision);
    if (state->response_blocked) {
        sidecar_finish_decision(state);
        return 0;
    }
    sidecar_begin_response_hold(state);
    if (!state->response_held && !sidecar_forward_response(state)) return 0;
    state->payload.body_read = 0U;
    if (!state->payload.response_headers.no_body && !sidecar_read_response_body(state)) return 0;
    if (msconnector_runtime_transaction_finish_response_body(state->transaction,
            &state->decision, &state->error) != 1) return 0;
    if (msconnector_decision_is_disruptive(&state->decision)) {
        enum msconnector_phase4_mode phase4_mode =
            msconnector_runtime_phase4_mode(state->dependencies.runtime);
        msconnector_late_intervention_action action;

        state->decision.late_intervention = state->client_response_started != 0;
        /* A native body-limit Reject is not a late rule decision, so no mode
         * downgrades it to a log entry. */
        if (state->response_rejected && state->client_response_started) {
            return sidecar_finish_strict_response(state);
        }
        /* C07: OFF does not apply this late engine decision. Preserve the
         * requested action, but record the unchanged host response. */
        action = phase4_mode == MSCONNECTOR_PHASE4_MODE_OFF ?
            MSCONNECTOR_LATE_INTERVENTION_LOG_ONLY :
            sidecar_phase4_action(state->client_response_started, phase4_mode);
        if (action == MSCONNECTOR_LATE_INTERVENTION_ABORT_CONNECTION) {
            return sidecar_finish_strict_response(state);
        }
        if (action != MSCONNECTOR_LATE_INTERVENTION_LOG_ONLY) {
            sidecar_finish_decision(state);
            return 0;
        }
        if (msconnector_runtime_transaction_record_host_action(
                state->transaction, &state->decision,
                MSCONNECTOR_DECISION_ACTION_LOG_ONLY,
                state->payload.response_headers.status_code, "log_only", 0,
                &state->error) != 1) return 0;
        state->commit_state_final = 1;
    }
    return sidecar_release_held_response(state);
}

static void sidecar_exchange_error(sidecar_exchange_state *state) {
    int status;
    msconnector_error completion_error;
    int response_written = 0;
    if (state->handled) return;
    state->handled = 1;
    if (state->client_monitor.cancelled && state->error.code == MSCONNECTOR_ERROR_NONE &&
        state->failure_status != 503) {
        state->failure_origin = SIDECAR_FAILURE_CLIENT;
    }
    msconnector_error_init(&completion_error);
    /* A later deadline must not replace the first typed failure or its status.
     * Completion APIs use scratch diagnostics to retain that original error. */
    if (state->failure_status == 503) {
        status = 503;
    } else if (state->error.code != MSCONNECTOR_ERROR_NONE) {
        status = msconnector_runtime_error_http_status(state->dependencies.runtime,
            state->error.code);
    } else if (!state->client_monitor.cancelled && sidecar_remaining(&state->deadline) == 0) {
        status = 504;
    } else {
        status = state->transaction == NULL ? 502 : state->failure_status;
    }
    if (state->transaction == NULL) {
        (void)sidecar_write_error(state->client, status, &state->deadline);
        return;
    }
    if (state->failure_status != 503 && state->error.code == MSCONNECTOR_ERROR_NONE &&
            !state->client_monitor.cancelled && sidecar_remaining(&state->deadline) == 0) {
        (void)msconnector_runtime_transaction_timeout(state->transaction, &completion_error);
    } else {
        (void)msconnector_runtime_transaction_fail(state->transaction,
            sidecar_failure_error_class(state->failure_origin), &completion_error);
    }
    if (!state->client_response_started) {
        response_written = sidecar_write_error(state->client, status, &state->deadline);
    }
    sidecar_record_failure_action(state->client, &state->client_stop, state->transaction, status, response_written, &completion_error);
    (void)msconnector_runtime_transaction_finish(state->transaction, &completion_error);
}

static int sidecar_exchange(int client, const sidecar_options *options,
                            msconnector_runtime *runtime, sidecar_spool_budget *budget,
                            sidecar_client_progress *progress) {
    sidecar_exchange_state state;
    msconnector_runtime_transaction_snapshot receipt_snapshot;
    int receipt_ready = 0;
    sidecar_exchange_state_init(&state, client, options, runtime);
    state.dependencies.spool_budget = budget;
    state.deadline.client_progress = progress;
    state.result = sidecar_exchange_request(&state) && sidecar_exchange_response(&state) &&
        sidecar_chunked_finish_response(&state);
    if (!state.result && !state.handled) {
        sidecar_exchange_error(&state);
    }
    if (state.transaction != NULL) {
        receipt_ready = msconnector_runtime_transaction_finalize_and_snapshot(
            &state.transaction, &receipt_snapshot, &state.error) == 1;
        if (!receipt_ready) state.result = 0;
    }
    if (state.upstream >= 0) close(state.upstream);
    if (receipt_ready) {
        state.result = receipt_snapshot.contract.engine_decision ==
                MSCONNECTOR_TRANSACTION_DECISION_ALLOW &&
                receipt_snapshot.contract.action == MSCONNECTOR_DECISION_ACTION_ALLOW &&
                receipt_snapshot.contract.error_class == MSCONNECTOR_TRANSACTION_ERROR_NONE ?
            state.result && sidecar_write_allow_receipt(&receipt_snapshot,
                state.payload.response_headers.status_code) : 0;
        if (!state.result) (void)sidecar_write_non_allow_receipt(&receipt_snapshot);
    }
    msconnector_runtime_transaction_destroy(&state.transaction);
    sidecar_headers_release(&state.payload.request_headers);
    sidecar_headers_release(&state.payload.response_headers);
    sidecar_release_request_spool(&state);
    free(state.payload.held);
    free(state.payload.response_block);
    free(state.payload.request_block);
    if (!sidecar_shutdown_owned_socket(client, &state.client_stop)) state.result = 0;
    return state.result;
}

/* The caller holds the context lock and has already counted this worker. */
static void sidecar_register_client(sidecar_runtime_context *context,
                                    sidecar_client_progress *progress) {
    for (size_t index = 0U; index < context->max_connections; ++index) {
        if (context->clients[index] == NULL) {
            context->clients[index] = progress;
            return;
        }
    }
}

static void sidecar_unregister_client(sidecar_runtime_context *context,
                                      const sidecar_client_progress *progress) {
    (void)pthread_mutex_lock(&context->lock);
    for (size_t index = 0U; index < context->max_connections; ++index) {
        if (context->clients[index] == progress) context->clients[index] = NULL;
    }
    (void)pthread_mutex_unlock(&context->lock);
}

static void sidecar_release_worker_place(sidecar_runtime_context *context) {
    (void)pthread_mutex_lock(&context->lock);
    --context->active;
    (void)pthread_cond_signal(&context->worker_finished);
    (void)pthread_mutex_unlock(&context->lock);
}

static void *sidecar_worker_main(void *argument) {
    sidecar_worker *worker = argument;
    sidecar_runtime_context *context = worker->context;
    (void)sidecar_exchange(worker->client, context->options, context->runtime,
        &context->spool_budget, &worker->progress);
    /* Only registered descriptors may be stopped by the listener thread, so
     * leave the table before close can release the number for reuse. */
    sidecar_unregister_client(context, &worker->progress);
    /* Exchange owns the single shutdown attempt for normal, rejected and
     * failed requests. Close only releases the descriptor. */
    close(worker->client);
    free(worker);
    sidecar_release_worker_place(context);
    return NULL;
}

/* Reads the option at argv[i] with a decimal value above zero in argv[i + 1].
 * Returns 0 for an unknown option or a value outside its range. */
static int sidecar_parse_number(char **argv, size_t i, sidecar_options *options) {
    size_t number;

    if (!sidecar_decimal(argv[i + 1U], &number) || number == 0U) return 0;
    if (strcmp(argv[i], "--spool-capacity-bytes") == 0) options->spool_capacity_bytes = number;
    else if (strcmp(argv[i], "--spool-free-reserve-bytes") == 0) options->spool_free_reserve_bytes = number;
    else if (strcmp(argv[i], "--timeout-ms") == 0) options->timeout_ms = number;
    else if (strcmp(argv[i], "--max-connections") == 0 &&
        number <= SIDECAR_LIMIT_MAX_CONNECTIONS) options->max_connections = number;
    else return 0;
    return 1;
}

static int sidecar_parse_args(int argc, char **argv, sidecar_options *options) {
    memset(options, 0, sizeof(*options));
    options->timeout_ms = SIDECAR_DEFAULT_TIMEOUT_MS;
    options->spool_directory_fd = -1;
    options->spool_capacity_bytes = SIDECAR_DEFAULT_SPOOL_CAPACITY;
    options->spool_free_reserve_bytes = SIDECAR_DEFAULT_SPOOL_FREE_RESERVE;
    options->max_connections = SIDECAR_DEFAULT_MAX_CONNECTIONS;
    for (size_t i = 1U; i < (size_t)argc; i += 2U) {
        if (i + 1U >= (size_t)argc) return 0;
        if (strcmp(argv[i], "--config") == 0) options->config = argv[i + 1U];
        else if (strcmp(argv[i], "--listen") == 0) options->listen = argv[i + 1U];
        else if (strcmp(argv[i], "--upstream") == 0) options->upstream = argv[i + 1U];
        else if (strcmp(argv[i], "--spool-directory") == 0) options->spool_directory = argv[i + 1U];
        else if (!sidecar_parse_number(argv, i, options)) return 0;
    }
    return options->config != NULL && options->listen != NULL && options->upstream != NULL;
}

static void sidecar_close_client(int client, int write_error) {
    if (write_error) {
        (void)sidecar_write_error(client, 503,
            &(sidecar_deadline){ .at_ms = sidecar_now_ms() + 1000U });
    }
    (void)shutdown(client, SHUT_RDWR);
    close(client);
}

static int sidecar_prepare_client(int client) {
    int flags = fcntl(client, F_GETFD, 0);
    if (flags >= 0) (void)fcntl(client, F_SETFD, flags | FD_CLOEXEC);
    flags = fcntl(client, F_GETFL, 0);
    if (flags < 0 || fcntl(client, F_SETFL, flags | O_NONBLOCK) < 0) {
        sidecar_close_client(client, 1);
        return 0;
    }
    return 1;
}

/* Selects the slowest client its worker is waiting for right now. */
static sidecar_client_progress *sidecar_slowest_client(const sidecar_runtime_context *context) {
    sidecar_client_progress *slowest = NULL;
    uint64_t largest = SIDECAR_SLOW_CLIENT_WAIT_MS * SIDECAR_SLOW_CLIENT_BYTES_PER_MS;
    uint64_t now = sidecar_now_ms();
    for (size_t index = 0U; index < context->max_connections; ++index) {
        sidecar_client_progress *progress = context->clients[index];
        uint64_t backlog;
        if (progress == NULL || progress->yielded || progress->waiting_since_ms == 0U) continue;
        backlog = progress->backlog +
            (now - progress->waiting_since_ms) * SIDECAR_SLOW_CLIENT_BYTES_PER_MS;
        if (backlog >= largest) {
            largest = backlog;
            slowest = progress;
        }
    }
    return slowest;
}

/* Counts one more worker. At capacity a slow client is disconnected first; its
 * worker then ends as after any client disconnect. The caller holds the lock. */
static int sidecar_claim_worker_place(sidecar_runtime_context *context) {
    if (context->active >= context->max_connections) {
        /* Without a clock value this limit has passed, so the wait ends at once. */
        struct timespec limit = {0};
        sidecar_client_progress *slowest = sidecar_slowest_client(context);
        int wait_result = 0;
        if (slowest == NULL) return 0;
        slowest->yielded = 1;
        /* ENOTCONN means the client is already gone and its worker is ending.
         * After any other failure no place becomes free, so do not wait. */
        if (shutdown(slowest->fd, SHUT_RDWR) != 0 && errno != ENOTCONN) return 0;
        (void)clock_gettime(CLOCK_MONOTONIC, &limit);
        limit.tv_nsec += (long)SIDECAR_YIELD_WAIT_MS * 1000000L;
        if (limit.tv_nsec >= 1000000000L) {
            limit.tv_nsec -= 1000000000L;
            ++limit.tv_sec;
        }
        while (context->active >= context->max_connections && wait_result == 0) {
            wait_result = pthread_cond_timedwait(&context->worker_finished, &context->lock, &limit);
        }
        if (context->active >= context->max_connections) return 0;
    }
    ++context->active;
    return 1;
}

static int sidecar_start_worker(sidecar_runtime_context *context, int client) {
    pthread_t thread;
    sidecar_worker *worker = calloc(1U, sizeof(*worker));
    if (worker == NULL) return 0;
    worker->context = context;
    worker->client = client;
    worker->progress.lock = &context->lock;
    worker->progress.fd = client;
    (void)pthread_mutex_lock(&context->lock);
    sidecar_register_client(context, &worker->progress);
    (void)pthread_mutex_unlock(&context->lock);
    if (pthread_create(&thread, NULL, sidecar_worker_main, worker) != 0) {
        sidecar_unregister_client(context, &worker->progress);
        free(worker);
        return 0;
    }
    (void)pthread_detach(thread);
    return 1;
}

static int sidecar_dispatch_client(sidecar_runtime_context *context, int client) {
    int claimed;
    (void)pthread_mutex_lock(&context->lock);
    claimed = sidecar_claim_worker_place(context);
    (void)pthread_mutex_unlock(&context->lock);
    if (claimed && sidecar_start_worker(context, client)) return 1;
    if (claimed) sidecar_release_worker_place(context);
    sidecar_close_client(client, 1);
    return 0;
}

static int sidecar_worker_condition_init(pthread_cond_t *condition) {
    pthread_condattr_t attributes;
    int result;
    if (pthread_condattr_init(&attributes) != 0) return 0;
    result = pthread_condattr_setclock(&attributes, CLOCK_MONOTONIC) == 0 &&
        pthread_cond_init(condition, &attributes) == 0;
    (void)pthread_condattr_destroy(&attributes);
    return result;
}

static void sidecar_wait_for_workers(sidecar_runtime_context *context) {
    for (;;) {
        size_t active;
        struct timespec pause = { 0, 1000000L };
        (void)pthread_mutex_lock(&context->lock);
        active = context->active;
        (void)pthread_mutex_unlock(&context->lock);
        if (active == 0U) return;
        (void)nanosleep(&pause, NULL);
    }
}

int msconnector_stock_sidecar_main(int argc, char **argv) {
    sidecar_options options;
    msconnector_runtime *runtime = NULL;
    msconnector_error error;
    int listener;
    sidecar_runtime_context context;
    if (!sidecar_parse_args(argc, argv, &options)) return 64;
    if (!msconnector_runtime_create(SIDECAR_RUNTIME_CONNECTOR, options.config, &runtime, (char[256]){0}, 256U) ||
        !msconnector_runtime_set_event_integration_mode(runtime, "stock-lighttpd-sidecar") ||
        !msconnector_runtime_set_transaction_profile(runtime,
            msconnector_profile_registry_find("lighttpd-stock"))) {
        msconnector_runtime_destroy(&runtime);
        return 78;
    }
    if (msconnector_runtime_request_body_mode(runtime) != MSCONNECTOR_BODY_MODE_STREAMING ||
        msconnector_runtime_response_body_mode(runtime) != MSCONNECTOR_BODY_MODE_STREAMING ||
        !sidecar_runtime_limits_supported(runtime)) {
        msconnector_runtime_destroy(&runtime);
        return 78;
    }
    if (!sidecar_prepare_spool_directory(&options)) {
        (void)fprintf(stderr, "private request spool unavailable; supply --spool-directory with a canonical effective-UID-owned 0700 writable directory\n");
        msconnector_runtime_destroy(&runtime);
        return 78;
    }
    memset(&context, 0, sizeof(context));
    context.max_connections = options.max_connections;
    context.clients = calloc(context.max_connections, sizeof(*context.clients));
    if (context.clients == NULL ||
        !sidecar_worker_condition_init(&context.worker_finished)) {
        free(context.clients);
        close(options.spool_directory_fd);
        msconnector_runtime_destroy(&runtime);
        return 71;
    }
    listener = sidecar_listener(options.listen);
    if (listener < 0) {
        (void)pthread_cond_destroy(&context.worker_finished);
        free(context.clients);
        close(options.spool_directory_fd);
        msconnector_runtime_destroy(&runtime);
        return 69;
    }
    context.options = &options;
    context.runtime = runtime;
    context.spool_budget.capacity = options.spool_capacity_bytes;
    context.spool_budget.free_reserve = options.spool_free_reserve_bytes;
    (void)pthread_mutex_init(&context.spool_budget.lock, NULL);
    (void)pthread_mutex_init(&context.lock, NULL);
    (void)signal(SIGPIPE, SIG_IGN);
    int accept_status = 0;
    unsigned int accept_shortages = 0U;
    for (;;) {
        int client = accept(listener, NULL, NULL);
        if (client < 0) {
            const int accept_error = errno;
            const int shortage = msconnector_accept_error_is_shortage(accept_error);
            if (!shortage && msconnector_accept_error_is_transient(accept_error)) continue;
            if (!shortage || msconnector_accept_shortage_should_log(&accept_shortages)) {
                (void)fprintf(stderr, "accept failed: %s\n", strerror(accept_error));
            }
            if (shortage) {
                msconnector_accept_pause();
                continue;
            }
            accept_status = 69;
            break;
        }
        accept_shortages = 0U;
        if (!sidecar_prepare_client(client)) continue;
        (void)sidecar_dispatch_client(&context, client);
    }
    close(listener);
    sidecar_wait_for_workers(&context);
    close(options.spool_directory_fd);
    (void)pthread_mutex_destroy(&context.spool_budget.lock);
    (void)pthread_mutex_destroy(&context.lock);
    (void)pthread_cond_destroy(&context.worker_finished);
    free(context.clients);
    msconnector_error_init(&error);
    msconnector_runtime_destroy(&runtime);
    return accept_status;
}

#ifdef MSCONNECTOR_STOCK_SIDECAR_MAIN
int main(int argc, char **argv) { return msconnector_stock_sidecar_main(argc, argv); }
#endif
