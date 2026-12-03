/* SPDX-License-Identifier: Apache-2.0 */
/*
 * SPOP varint and typed-data encoding and decoding primitives.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

static int append_byte(spop_buffer *buf, unsigned int value) {
    if (buf->len >= sizeof(buf->data)) {
        return -1;
    }
    buf->data[buf->len++] = (unsigned char)value;
    return 0;
}

static int append_bytes(spop_buffer *buf, const void *data, size_t data_len, size_t len) {
    if (buf == 0) {
        return -1;
    }
    if (len > data_len || buf->len > sizeof(buf->data) || len > sizeof(buf->data) - buf->len) {
        return -1;
    }
    if (len == 0U) {
        return 0;
    }
    if (data == 0) {
        return -1;
    }
    memcpy(buf->data + buf->len, data, len);
    buf->len += len;
    return 0;
}

static int append_uint32(spop_buffer *buf, uint32_t value) {
    uint32_t net = htonl(value);
    return append_bytes(buf, &net, sizeof(net), sizeof(net));
}

static size_t varint_encoded_length(uint64_t value) {
    size_t encoded_len = 1U;

    if (value >= 240U) {
        encoded_len++;
        value = (value - 240U) >> 4;
        while (value >= 128U) {
            encoded_len++;
            value = (value - 128U) >> 7;
        }
    }
    return encoded_len;
}

static int append_varint(spop_buffer *buf, uint64_t value) {
    if (value < 240U) {
        return append_byte(buf, (unsigned int)value);
    }
    if (append_byte(buf, ((unsigned int)value & 0xffU) | 240U) != 0) {
        return -1;
    }
    value = (value - 240U) >> 4;
    while (value >= 128U) {
        if (append_byte(buf, ((unsigned int)value & 0xffU) | 128U) != 0) {
            return -1;
        }
        value = (value - 128U) >> 7;
    }
    return append_byte(buf, (unsigned int)value);
}

static int read_byte(const unsigned char *data, size_t len, size_t *pos,
        unsigned char *value) {
    size_t cursor;

    if (data == 0 || pos == 0 || value == 0) {
        return -1;
    }
    cursor = *pos;
    if (cursor > len || len - cursor < sizeof(*value)) {
        return -1;
    }
    *value = data[cursor];
    cursor += sizeof(*value);
    *pos = cursor;
    return 0;
}

static int read_varint(const unsigned char *data, size_t len, size_t *pos, uint64_t *value) {
    size_t cursor;
    uint64_t decoded;
    unsigned int shift;

    if (data == 0 || pos == 0 || value == 0 || *pos >= len) {
        return -1;
    }
    cursor = *pos;
    decoded = data[cursor++];
    if (decoded < 240U) {
        *pos = cursor;
        *value = decoded;
        return 0;
    }
    shift = 4U;
    for (unsigned int group = 0U; group < 9U; ++group) {
        unsigned int byte;
        uint64_t contribution;

        if (cursor >= len || shift >= 64U) {
            return -1;
        }
        byte = data[cursor++];
        if ((uint64_t)byte > (UINT64_MAX >> shift)) {
            return -1;
        }
        contribution = (uint64_t)byte << shift;
        if (decoded > UINT64_MAX - contribution) {
            return -1;
        }
        decoded += contribution;
        if (byte < 128U) {
            *pos = cursor;
            *value = decoded;
            return 0;
        }
        /* A continuation at shift 60 would require an eleventh byte and
         * cannot represent a value in the 64-bit SPOP form. */
        if (shift > 57U) {
            return -1;
        }
        shift += 7U;
    }
    return -1;
}

static int append_string(spop_buffer *buf, const char *value) {
    size_t len;
    size_t encoded_len;
    size_t remaining;

    if (buf == 0 || bounded_cstring_length(value, SPOP_FRAME_MAX, &len) != 0 ||
            buf->len > sizeof(buf->data)) {
        return -1;
    }
    encoded_len = varint_encoded_length(len);
    remaining = sizeof(buf->data) - buf->len;
    if (encoded_len > remaining || len > remaining - encoded_len) {
        return -1;
    }
    if (append_varint(buf, len) != 0) {
        return -1;
    }
    for (size_t index = 0; index < len; ++index) {
        if (append_byte(buf, (unsigned int)(unsigned char)value[index]) != 0) {
            return -1;
        }
    }
    return 0;
}

static int append_typed_string(spop_buffer *buf, const char *value) {
    if (append_byte(buf, SPOP_DATA_STR) != 0) {
        return -1;
    }
    return append_string(buf, value);
}

static int append_typed_empty_string(spop_buffer *buf) {
    if (append_byte(buf, SPOP_DATA_STR) != 0) {
        return -1;
    }
    return append_varint(buf, 0U);
}

static int append_typed_uint32(spop_buffer *buf, unsigned int value) {
    if (append_byte(buf, SPOP_DATA_UINT32) != 0) {
        return -1;
    }
    return append_varint(buf, value);
}

static int append_typed_bool(spop_buffer *buf, int value) {
    return append_byte(buf, SPOP_DATA_BOOL | (value ? SPOP_BOOL_TRUE : 0U));
}

static int append_kv_string(spop_buffer *buf, const char *key, const char *value) {
    return append_string(buf, key) == 0 && append_typed_string(buf, value) == 0 ? 0 : -1;
}

static int append_kv_empty_string(spop_buffer *buf, const char *key) {
    return append_string(buf, key) == 0 && append_typed_empty_string(buf) == 0 ? 0 : -1;
}

static int append_kv_uint32(spop_buffer *buf, const char *key, unsigned int value) {
    return append_string(buf, key) == 0 && append_typed_uint32(buf, value) == 0 ? 0 : -1;
}

static int read_string_ref(const unsigned char *data, size_t len, size_t *pos, const unsigned char **str, size_t *str_len) {
    uint64_t value_len;

    if (read_varint(data, len, pos, &value_len) != 0 || value_len > len - *pos) {
        return -1;
    }
    *str = data + *pos;
    *str_len = (size_t)value_len;
    *pos += (size_t)value_len;
    return 0;
}

static int key_equals_literal(const unsigned char *key, size_t key_len, const unsigned char *expected, size_t expected_len) {
    if ((key == 0 && key_len > 0U) || (expected == 0 && expected_len > 0U)) {
        return 0;
    }
    if (key_len != expected_len) {
        return 0;
    }
    return expected_len == 0 || memcmp(key, expected, expected_len) == 0;
}

#define KEY_EQUALS_LITERAL(key, key_len, expected) \
    key_equals_literal((key), (key_len), (const unsigned char *)(expected), sizeof(expected) - 1U)

static int contains_bytes(const unsigned char *value, size_t value_len, const char *needle) {
    size_t needle_len;

    if (bounded_cstring_length(needle, RUNTIME_TEXT_LIMIT, &needle_len) != 0) {
        return 0;
    }
    if ((value == 0 && value_len > 0U) || needle_len == 0 || value_len < needle_len) {
        return 0;
    }
    for (size_t i = 0; i <= value_len - needle_len; ++i) {
        if (memcmp(value + i, needle, needle_len) == 0) {
            return 1;
        }
    }
    return 0;
}

static int skip_typed_data(const unsigned char *data, size_t len, size_t *pos) {
    unsigned int type;
    uint64_t n;

    if (*pos >= len) {
        return -1;
    }
    type = data[(*pos)++] & 0x0fU;
    switch (type) {
        case SPOP_DATA_BOOL:
            return 0;
        case 2U:
        case SPOP_DATA_UINT32:
        case 4U:
        case 5U:
            return read_varint(data, len, pos, &n);
        case 6U:
            if (len - *pos < 4U) {
                return -1;
            }
            *pos += 4U;
            return 0;
        case 7U:
            if (len - *pos < 16U) {
                return -1;
            }
            *pos += 16U;
            return 0;
        case SPOP_DATA_STR:
        case 9U:
            if (read_varint(data, len, pos, &n) != 0 || n > len - *pos) {
                return -1;
            }
            *pos += (size_t)n;
            return 0;
        case 0U:
            return 0;
        default:
            return -1;
    }
}

static void copy_spop_string(char *out, size_t out_len, const unsigned char *value, size_t value_len) {
    size_t copy_len;

    if (out == 0 || out_len == 0) {
        return;
    }
    if (value == 0 && value_len > 0U) {
        out[0] = '\0';
        return;
    }
    copy_len = value_len;
    if (copy_len >= out_len) {
        copy_len = out_len - 1U;
    }
    if (copy_len > 0 && value != 0) {
        for (size_t i = 0; i < copy_len; ++i) {
            out[i] = (char)value[i];
        }
    }
    out[copy_len] = '\0';
}

static void copy_cstring(char *out, size_t out_len, const char *value) {
    size_t len = 0;

    if (out == 0 || out_len == 0) {
        return;
    }
    if (value == 0 || bounded_cstring_length(value, out_len, &len) != 0) {
        out[0] = '\0';
        return;
    }
    copy_spop_string(out, out_len, (const unsigned char *)value, len);
}

static char *dup_bytes_as_cstring(const unsigned char *value, size_t value_len) {
    char *out;

    if (value_len == SIZE_MAX || (value == 0 && value_len > 0U)) {
        return 0;
    }
    out = (char *)calloc(value_len + 1U, 1U);
    if (out == 0) {
        return 0;
    }
    if (value_len > 0) {
        memcpy(out, value, value_len);
    }
    out[value_len] = '\0';
    return out;
}

static char *dup_header_name(const unsigned char *value, size_t value_len) {
    char *out = dup_bytes_as_cstring(value, value_len);
    int word_start = 1;

    if (out == 0) {
        return 0;
    }
    for (size_t i = 0; i < value_len; ++i) {
        unsigned char ch = (unsigned char)out[i];
        if (ch == '-') {
            word_start = 1;
            continue;
        }
        if (ch >= 'a' && ch <= 'z' && word_start) {
            out[i] = (char)(ch - ('a' - 'A'));
        } else if (ch >= 'A' && ch <= 'Z' && !word_start) {
            out[i] = (char)(ch + ('a' - 'A'));
        }
        word_start = 0;
    }
    return out;
}

static int copy_bytes(unsigned char **out, size_t *out_len, const unsigned char *value, size_t value_len) {
    unsigned char *copy;

    if (out == 0 || out_len == 0 || (value == 0 && value_len > 0U)) {
        return -1;
    }
    copy = 0;
    if (value_len > 0) {
        copy = (unsigned char *)malloc(value_len);
        if (copy == 0) {
            return -1;
        }
        memcpy(copy, value, value_len);
    }
    free(*out);
    *out = copy;
    *out_len = value_len;
    return 0;
}
