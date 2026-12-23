/* SPDX-License-Identifier: Apache-2.0 */
#include "msconnector/json_escape.h"
#include <stdint.h>
#include <string.h>

static void terminate_at_current(
    char *dst,
    size_t dst_size,
    size_t position) {
    if (dst != 0 && dst_size != 0) {
        dst[position < dst_size ? position : dst_size - 1U] = '\0';
    }
}

static void append_json_char(
    char value,
    char *dst,
    size_t dst_size,
    size_t *position) {
    if (dst != 0 && dst_size != 0 && *position < dst_size - 1U) {
        dst[*position] = value;
    } else {
        terminate_at_current(dst, dst_size, *position);
    }

    if (*position != SIZE_MAX) {
        ++(*position);
    }
}

static void append_json_bytes(
    const char *value,
    size_t value_size,
    char *dst,
    size_t dst_size,
    size_t *position) {
    if (dst != 0 && dst_size != 0 && *position < dst_size &&
        value_size <= dst_size - 1U - *position &&
        *position + value_size < dst_size) {
        memcpy(dst + *position, value, value_size);
    } else {
        terminate_at_current(dst, dst_size, *position);
    }
    if (value_size > SIZE_MAX - *position) {
        *position = SIZE_MAX;
    } else {
        *position += value_size;
    }
}

static void append_json_escape_sequence(
    char escape,
    char *dst,
    size_t dst_size,
    size_t *position) {
    char sequence[2] = {'\\', escape};

    append_json_bytes(sequence, sizeof(sequence), dst, dst_size, position);
}

static void append_json_byte_escape(
    unsigned char value,
    char *dst,
    size_t dst_size,
    size_t *position) {
    static const char hex[] = "0123456789abcdef";
    char sequence[6] = {
        '\\',
        'u',
        '0',
        '0',
        hex[(value >> 4U) & 0x0fU],
        hex[value & 0x0fU],
    };

    append_json_bytes(sequence, sizeof(sequence), dst, dst_size, position);
}

/* A byte that is not part of a valid UTF-8 sequence has no code point. Write it
 * as the visible text \xHH, so a reader cannot take it for the character with
 * the same number. */
static void append_json_invalid_byte(
    unsigned char value,
    char *dst,
    size_t dst_size,
    size_t *position) {
    static const char hex[] = "0123456789abcdef";
    char sequence[5] = {
        '\\',
        '\\',
        'x',
        hex[(value >> 4U) & 0x0fU],
        hex[value & 0x0fU],
    };

    append_json_bytes(sequence, sizeof(sequence), dst, dst_size, position);
}

static int utf8_continuation(unsigned char value) {
    return value >= 0x80U && value <= 0xbfU;
}
static int valid_utf8_three_byte_sequence(const unsigned char *value, size_t remaining) {
    if (remaining < 3U || !utf8_continuation(value[2])) {
        return 0;
    }
    if (value[0] == 0xe0U) {
        return value[1] >= 0xa0U && value[1] <= 0xbfU;
    }
    if (value[0] == 0xedU) {
        return value[1] >= 0x80U && value[1] <= 0x9fU;
    }
    return value[0] >= 0xe1U && value[0] <= 0xefU &&
        utf8_continuation(value[1]);
}

static int valid_utf8_four_byte_sequence(const unsigned char *value, size_t remaining) {
    if (remaining < 4U || !utf8_continuation(value[2]) || !utf8_continuation(value[3])) {
        return 0;
    }
    if (value[0] == 0xf0U) {
        return value[1] >= 0x90U && value[1] <= 0xbfU;
    }
    if (value[0] == 0xf4U) {
        return value[1] >= 0x80U && value[1] <= 0x8fU;
    }
    return value[0] >= 0xf1U && value[0] <= 0xf3U && utf8_continuation(value[1]);
}

static size_t valid_utf8_sequence_size(
    const unsigned char *value,
    size_t remaining) {
    if (value == NULL || remaining == 0U) {
        return 0U;
    }
    if (value[0] >= 0xc2U && value[0] <= 0xdfU) {
        return remaining >= 2U && utf8_continuation(value[1]) ? 2U : 0U;
    }
    if (value[0] >= 0xe0U && value[0] <= 0xefU) {
        return valid_utf8_three_byte_sequence(value, remaining) ? 3U : 0U;
    }
    if (value[0] >= 0xf0U && value[0] <= 0xf4U) {
        return valid_utf8_four_byte_sequence(value, remaining) ? 4U : 0U;
    }
    return 0U;
}

int msconnector_json_utf8_is_valid_n(const char *src, size_t src_size) {
    const unsigned char *bytes;
    size_t index = 0U;
    if (src == NULL) {
        return src_size == 0U;
    }
    bytes = (const unsigned char *)src;
    while (index < src_size) {
        const unsigned char value = bytes[index];
        size_t sequence_size;
        if (value < 0x80U) {
            ++index;
            continue;
        }
        sequence_size = valid_utf8_sequence_size(bytes + index,
            src_size - index);
        if (sequence_size == 0U) {
            return 0;
        }
        index += sequence_size;
    }
    return 1;
}

/* U+2028 and U+2029 are valid in JSON strings, but log viewers and JavaScript
 * consumers treat them as line breaks. */
static int is_line_separator_sequence(const unsigned char *bytes, size_t size) {
    return size == 3U && bytes[0] == 0xe2U && bytes[1] == 0x80U &&
        (bytes[2] == 0xa8U || bytes[2] == 0xa9U);
}

static size_t append_json_default_value(
    const unsigned char *bytes,
    size_t remaining,
    unsigned char value,
    char *dst,
    size_t dst_size,
    size_t *position) {
    const size_t sequence_size = valid_utf8_sequence_size(bytes, remaining);

    if (value < 0x20U || value == 0x7fU) {
        append_json_byte_escape(value, dst, dst_size, position);
        return 1U;
    }
    if (value < 0x80U) {
        append_json_char((char)value, dst, dst_size, position);
        return 1U;
    }
    if (sequence_size == 0U) {
        append_json_invalid_byte(value, dst, dst_size, position);
        return 1U;
    }
    if (is_line_separator_sequence(bytes, sequence_size)) {
        append_json_bytes(bytes[2] == 0xa8U ? "\\u2028" : "\\u2029", 6U,
            dst, dst_size, position);
        return sequence_size;
    }

    append_json_bytes((const char *)bytes, sequence_size, dst, dst_size, position);
    return sequence_size;
}

/* Append one input character and return the number of input bytes used. */
static size_t append_json_value(
    const unsigned char *bytes,
    size_t remaining,
    char *dst,
    size_t dst_size,
    size_t *position) {
    switch (bytes[0]) {
    case '"':
        append_json_escape_sequence('"', dst, dst_size, position);
        return 1U;
    case '\\':
        append_json_escape_sequence('\\', dst, dst_size, position);
        return 1U;
    case '\n':
        append_json_escape_sequence('n', dst, dst_size, position);
        return 1U;
    case '\r':
        append_json_escape_sequence('r', dst, dst_size, position);
        return 1U;
    case '\t':
        append_json_escape_sequence('t', dst, dst_size, position);
        return 1U;
    default:
        return append_json_default_value(bytes, remaining, bytes[0], dst,
            dst_size, position);
    }
}

size_t msconnector_json_escape_n(
    const char *src,
    size_t src_size,
    char *dst,
    size_t dst_size) {
    size_t position = 0;
    size_t index = 0U;
    const unsigned char *bytes;

    if (src == 0) {
        src_size = 0U;
    }
    bytes = (const unsigned char *)(src == NULL ? "" : src);

    while (index < src_size) {
        index += append_json_value(bytes + index, src_size - index, dst,
            dst_size, &position);
    }

    if (dst != 0 && dst_size != 0) {
        dst[position < dst_size ? position : dst_size - 1U] = '\0';
    }

    return position;
}

size_t msconnector_json_escaped_prefix_n(
    const char *src,
    size_t src_size,
    size_t max_escaped) {
    size_t position = 0U;
    size_t index = 0U;

    if (src == NULL) {
        return 0U;
    }
    while (index < src_size) {
        const size_t used = append_json_value(
            (const unsigned char *)src + index, src_size - index, NULL, 0U,
            &position);

        if (position > max_escaped) {
            break;
        }
        index += used;
    }
    return index;
}

size_t msconnector_json_escape(
    const char *src,
    char *dst,
    size_t dst_size) {
    return msconnector_json_escape_n(
        src,
        src == NULL ? 0U : strlen(src),
        dst,
        dst_size);
}
