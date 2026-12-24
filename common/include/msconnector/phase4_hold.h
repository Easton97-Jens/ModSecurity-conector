/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_PHASE4_HOLD_H
#define MSCONNECTOR_PHASE4_HOLD_H

#include <stddef.h>
#include <stdint.h>

#include "msconnector/options.h"

/*
 * Phase 4 can change a response only while nothing has reached the client.
 * In safe and strict mode every connector therefore keeps back the headers and
 * up to this many body bytes. A response that ends within the limit gets the
 * status that the rule asks for. A longer one is released at the limit and
 * then follows the late-intervention policy of its mode.
 *
 * This is a delivery buffer, not an inspection limit. The engine still sees
 * every byte, and SecResponseBodyLimit stays the only inspection limit.
 */
#define MSCONNECTOR_PHASE4_HOLD_BYTES ((size_t)65536U)

static inline int msconnector_phase4_hold_type_equals(
    const char *value, size_t size, const char *expected, size_t expected_size) {
    size_t index;

    if (size < expected_size) {
        return 0;
    }
    for (index = 0U; index < expected_size; ++index) {
        const char character = value[index];
        const char lower = character >= 'A' && character <= 'Z' ?
            (char)(character - 'A' + 'a') : character;
        if (lower != expected[index]) {
            return 0;
        }
    }
    return 1;
}

/* Event streams and gRPC have no end that a client could wait for. */
static inline int msconnector_phase4_hold_is_endless_type(
    const char *content_type, size_t size) {
    static const char event_stream[] = "text/event-stream";
    static const char grpc[] = "application/grpc";

    if (content_type == NULL) {
        return 0;
    }
    while (size > 0U && (*content_type == ' ' || *content_type == '\t')) {
        ++content_type;
        --size;
    }
    return msconnector_phase4_hold_type_equals(content_type, size,
            event_stream, sizeof(event_stream) - 1U) ||
        msconnector_phase4_hold_type_equals(content_type, size,
            grpc, sizeof(grpc) - 1U);
}

/* content_length is negative when the response does not declare one. A declared
 * length above the limit is released at once, because its end, and with it the
 * Phase 4 decision, always comes after the release. */
static inline int msconnector_phase4_hold_applies(
    enum msconnector_phase4_mode mode,
    const char *content_type,
    size_t content_type_size,
    int64_t content_length) {
    return (mode == MSCONNECTOR_PHASE4_MODE_SAFE ||
            mode == MSCONNECTOR_PHASE4_MODE_STRICT) &&
        content_length <= (int64_t)MSCONNECTOR_PHASE4_HOLD_BYTES &&
        !msconnector_phase4_hold_is_endless_type(content_type, content_type_size);
}

#endif
