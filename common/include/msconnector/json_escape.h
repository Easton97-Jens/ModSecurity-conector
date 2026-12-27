/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_JSON_ESCAPE_H
#define MSCONNECTOR_JSON_ESCAPE_H
#include <stddef.h>
#ifdef __cplusplus
extern "C" {
#endif
/*
 * Deterministic JSON string escaping helpers. Valid UTF-8 is retained;
 * malformed bytes are emitted as \u00XX escapes so the result remains valid
 * UTF-8 JSON. Control characters, DEL, U+2028 and U+2029 are escaped so one
 * record stays one line. NULL input is treated as an empty string.
 */
size_t msconnector_json_escape(const char *src, char *dst, size_t dst_size);
size_t msconnector_json_escape_n(
    const char *src,
    size_t src_size,
    char *dst,
    size_t dst_size);
/* Length of the longest prefix of src whose escaped form has at most
 * max_escaped bytes. A valid UTF-8 character is never split. */
size_t msconnector_json_escaped_prefix_n(
    const char *src,
    size_t src_size,
    size_t max_escaped);
/* True only when src is valid UTF-8 for the supplied byte count. */
int msconnector_json_utf8_is_valid_n(const char *src, size_t src_size);
#ifdef __cplusplus
}
#endif
#endif
