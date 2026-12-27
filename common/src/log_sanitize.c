/* SPDX-License-Identifier: Apache-2.0 */
#include "msconnector/log_sanitize.h"
#include <stdio.h>

size_t msconnector_sanitize_log_message(
    const char *src,
    size_t src_size,
    char *dst,
    size_t dst_size,
    int *truncated)
{
    return msconnector_log_copy_text(src, src_size, dst, dst_size, truncated);
}

size_t msconnector_redact_body_snippet(
    const unsigned char *src,
    size_t src_size,
    char *dst,
    size_t dst_size,
    int *truncated)
{
    char marker[64];
    int written;

    (void)src;
    if (truncated != 0) {
        *truncated = 0;
    }
    if (dst != 0 && dst_size > 0U) {
        dst[0] = '\0';
    }

    written = snprintf(marker, sizeof(marker), "[redacted body: %zu bytes]", src_size);
    if (written < 0) {
        return 0;
    }
    if (dst != 0 && dst_size > 0U) {
        (void)snprintf(dst, dst_size, "%s", marker);
    }
    if (truncated != 0 && (dst_size == 0U || (size_t)written >= dst_size)) {
        *truncated = 1;
    }
    return (size_t)written;
}
