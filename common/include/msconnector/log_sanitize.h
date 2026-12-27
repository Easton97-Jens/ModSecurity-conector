/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_LOG_SANITIZE_H
#define MSCONNECTOR_LOG_SANITIZE_H
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
/* Length of the valid UTF-8 character at src, or 0 for a malformed byte. */
static inline size_t msconnector_log_utf8_length(const unsigned char *src, size_t remaining)
{
    const unsigned char lead = src[0];
    unsigned char low = 0x80U;
    unsigned char high = 0xBFU;
    size_t length = 2U;

    if (lead < 0x80U) { return 1U; }
    if (lead < 0xC2U || lead > 0xF4U) { return 0U; }
    if (lead >= 0xE0U) { length = lead < 0xF0U ? 3U : 4U; }
    if (length > remaining) { return 0U; }
    if (lead == 0xE0U) { low = 0xA0U; }
    if (lead == 0xEDU) { high = 0x9FU; }
    if (lead == 0xF0U) { low = 0x90U; }
    if (lead == 0xF4U) { high = 0x8FU; }
    if (src[1] < low || src[1] > high) { return 0U; }
    for (size_t index = 2U; index < length; ++index) {
        if (src[index] < 0x80U || src[index] > 0xBFU) { return 0U; }
    }
    return length;
}

/* True for a character of the given length that can start a new line, control a
 * terminal, or reorder the visible text: C0, DEL, C1, line and paragraph
 * separators, and the bidirectional formatting characters. */
static inline int msconnector_log_character_is_unsafe(const unsigned char *src, size_t length)
{
    if (length == 0U) { return src[0] >= 0x80U && src[0] <= 0x9FU; }
    if (length == 1U) { return src[0] < 0x20U || src[0] == 0x7FU; }
    if (length == 2U) {
        return (src[0] == 0xC2U && src[1] <= 0x9FU) ||
            (src[0] == 0xD8U && src[1] == 0x9CU);
    }
    return length == 3U && src[0] == 0xE2U &&
        ((src[1] == 0x80U && (src[2] == 0x8EU || src[2] == 0x8FU ||
            (src[2] >= 0xA8U && src[2] <= 0xAEU))) ||
         (src[1] == 0x81U && src[2] >= 0xA6U && src[2] <= 0xA9U));
}

/* Copy text for a log line. Every byte of an unsafe character becomes a space,
 * so the result is as long as the input. Returns the untruncated length. */
static inline size_t msconnector_log_copy_text(const char *src, size_t src_size, char *dst, size_t dst_size, int *truncated)
{
    size_t kept = 0U;
    size_t index = 0U;

    if (src != 0 && dst != 0 && dst_size > 0U) {
        kept = src_size < dst_size ? src_size : dst_size - 1U;
    }
    if (truncated != 0) { *truncated = 0; }
    if (dst != 0 && dst_size > 0U) { dst[kept] = '\0'; }
    if (src == 0) { return 0U; }
    if (truncated != 0 && kept < src_size) { *truncated = 1; }
    while (index < kept) {
        const unsigned char *character = (const unsigned char *)src + index;
        const size_t length = msconnector_log_utf8_length(character, src_size - index);
        const int unsafe = msconnector_log_character_is_unsafe(character, length);

        for (size_t end = index + (length == 0U ? 1U : length); index < end; ++index) {
            if (index < kept) { dst[index] = unsafe ? ' ' : src[index]; }
        }
    }
    return src_size;
}

size_t msconnector_sanitize_log_message(const char *src, size_t src_size, char *dst, size_t dst_size, int *truncated);
size_t msconnector_redact_body_snippet(const unsigned char *src, size_t src_size, char *dst, size_t dst_size, int *truncated);
#ifdef __cplusplus
}
#endif
#endif
