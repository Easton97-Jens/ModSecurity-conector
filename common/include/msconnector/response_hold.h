/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_RESPONSE_HOLD_H
#define MSCONNECTOR_RESPONSE_HOLD_H

#include <stddef.h>

/* Every connector keeps a response of up to this many body bytes back until
 * Phase 4 is decided, so that a rule can still change the status. A larger
 * response is released and gets the late intervention of its phase4 mode. */
#define MSCONNECTOR_RESPONSE_HOLD_LIMIT 65536U

/* Whether a media type is delivered piece by piece by intent. Such a response
 * can stay open without ever reaching the limit and must not be held. */
static inline int msconnector_response_hold_exempt_type(
    const char *type, size_t length)
{
    static const char *const prefixes[] = {
        "text/event-stream", "application/grpc", "multipart/x-mixed-replace"
    };

    for (size_t item = 0U; type != NULL &&
            item < sizeof(prefixes) / sizeof(prefixes[0]); ++item) {
        const char *prefix = prefixes[item];
        size_t index = 0U;

        while (index < length && prefix[index] != '\0') {
            const char byte = type[index] >= 'A' && type[index] <= 'Z' ?
                (char)(type[index] - 'A' + 'a') : type[index];

            if (byte != prefix[index]) {
                break;
            }
            ++index;
        }
        if (prefix[index] == '\0') {
            return 1;
        }
    }
    return 0;
}

#endif
