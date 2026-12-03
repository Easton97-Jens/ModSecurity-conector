/* SPDX-License-Identifier: Apache-2.0 */
/*
 * ACK set-var payloads, HELLO negotiation and frame send/receive.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

static int append_set_var_bool(spop_buffer *payload, const char *name, int value) {
    if (append_byte(payload, SPOP_ACT_SET_VAR) != 0 ||
            append_byte(payload, 3U) != 0 ||
            append_byte(payload, SPOP_SCOPE_TXN) != 0 ||
            append_string(payload, name) != 0 ||
            append_typed_bool(payload, value) != 0) {
        return -1;
    }
    return 0;
}

static int append_set_var_uint32(spop_buffer *payload, const char *name, unsigned int value) {
    if (append_byte(payload, SPOP_ACT_SET_VAR) != 0 ||
            append_byte(payload, 3U) != 0 ||
            append_byte(payload, SPOP_SCOPE_TXN) != 0 ||
            append_string(payload, name) != 0 ||
            append_typed_uint32(payload, value) != 0) {
        return -1;
    }
    return 0;
}

static int append_set_var_string(spop_buffer *payload, const char *name, const char *value) {
    if (append_byte(payload, SPOP_ACT_SET_VAR) != 0 ||
            append_byte(payload, 3U) != 0 ||
            append_byte(payload, SPOP_SCOPE_TXN) != 0 ||
            append_string(payload, name) != 0 ||
            append_typed_string(payload, value != 0 ? value : "") != 0) {
        return -1;
    }
    return 0;
}

static int build_set_var_blocked_payload(spop_buffer *payload) {
    payload->len = 0;
    return append_set_var_bool(payload, "blocked", 1);
}

static int build_decision_ack_payload(
        spop_buffer *payload,
        const haproxy_modsecurity_decision *decision,
        const char *error_text,
        int enforce_disruptive,
        const char *response_handle) {
    const char *action;
    int blocked;
    unsigned int status;

    if (payload == 0) {
        return -1;
    }
    payload->len = 0;
    if (decision == 0) {
        return 0;
    }
    blocked = enforce_disruptive && decision->disruptive != 0;
    action = blocked && decision->action[0] != '\0' ? decision->action : "pass";
    status = decision->status > 0 ? (unsigned int)decision->status : 0U;
    if (append_set_var_bool(payload, "blocked", blocked) != 0 ||
            append_set_var_string(payload, "action", action) != 0 ||
            append_set_var_uint32(payload, "status", status) != 0 ||
            append_set_var_uint32(payload, "phase", decision->phase > 0 ?
                (unsigned int)decision->phase : 0U) != 0 ||
            append_set_var_uint32(payload, "rule_id", decision->rule_id > 0 ?
                (unsigned int)decision->rule_id : 0U) != 0 ||
            append_set_var_string(payload, "redirect_url",
                decision->redirect_url) != 0 ||
            append_set_var_string(payload, "error",
                error_text != 0 ? error_text : "") != 0 ||
            (response_handle != NULL && response_handle[0] != '\0' &&
             append_set_var_string(payload, "response_handle", response_handle) != 0)) {
        return -1;
    }
    return 0;
}

static int parse_hello_supported_versions(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        hello_info *hello) {
    const unsigned char *value;
    size_t value_len;

    if (read_string_ref(data, len, pos, &value, &value_len) != 0) {
        return -1;
    }
    if (contains_bytes(value, value_len, "1.") || contains_bytes(value, value_len, "2.")) {
        hello->has_supported_versions = 1;
    }
    return 0;
}

static int parse_hello_max_frame_size(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        hello_info *hello) {
    uint64_t value;

    if (read_varint(data, len, pos, &value) != 0 || value < SPOP_MIN_FRAME_SIZE) {
        return -1;
    }
    hello->max_frame_size = SPOP_FRAME_MAX;
    if (value < SPOP_FRAME_MAX) {
        hello->max_frame_size = (unsigned int)value;
    }
    hello->has_max_frame_size = 1;
    return 0;
}

static int parse_hello_capabilities(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        hello_info *hello) {
    const unsigned char *value;
    size_t value_len;

    if (read_string_ref(data, len, pos, &value, &value_len) != 0) {
        return -1;
    }
    hello->has_capabilities = 1;
    return 0;
}

static int parse_hello_attribute(
        const unsigned char *data,
        size_t len,
        size_t *pos,
        const unsigned char *key,
        size_t key_len,
        hello_info *hello) {
    size_t value_pos = *pos;
    unsigned int type;

    if (*pos >= len) {
        return -1;
    }
    type = data[(*pos)++] & SPOP_DATA_TYPE_MASK;
    if (KEY_EQUALS_LITERAL(key, key_len, "supported-versions") && type == SPOP_DATA_STR) {
        return parse_hello_supported_versions(data, len, pos, hello);
    }
    if (KEY_EQUALS_LITERAL(key, key_len, "max-frame-size") && type == SPOP_DATA_UINT32) {
        return parse_hello_max_frame_size(data, len, pos, hello);
    }
    if (KEY_EQUALS_LITERAL(key, key_len, "capabilities") && type == SPOP_DATA_STR) {
        return parse_hello_capabilities(data, len, pos, hello);
    }
    if (KEY_EQUALS_LITERAL(key, key_len, "healthcheck") && type == SPOP_DATA_BOOL) {
        hello->healthcheck = (data[value_pos] & SPOP_BOOL_TRUE) != 0;
        return 0;
    }
    *pos = value_pos;
    return skip_typed_data(data, len, pos);
}

static int parse_hello_payload(const unsigned char *data, size_t len, hello_info *hello) {
    size_t pos = 0;

    memset(hello, 0, sizeof(*hello));
    hello->max_frame_size = SPOP_FRAME_MAX;
    while (pos < len) {
        const unsigned char *key;
        size_t key_len;

        if (read_string_ref(data, len, &pos, &key, &key_len) != 0 ||
                parse_hello_attribute(data, len, &pos, key, key_len, hello) != 0) {
            return -1;
        }
    }
    if (!hello->has_supported_versions || !hello->has_max_frame_size ||
            !hello->has_capabilities) {
        return -1;
    }
    return 0;
}

static int build_frame_with_flags(unsigned int type, uint32_t flags,
        uint64_t stream_id, uint64_t frame_id, const spop_buffer *payload,
        spop_buffer *frame) {
    frame->len = 0;
    if (append_byte(frame, type) != 0 ||
        append_uint32(frame, flags) != 0 ||
        append_varint(frame, stream_id) != 0 ||
        append_varint(frame, frame_id) != 0) {
        return -1;
    }
    if (payload != 0 && append_bytes(frame, payload->data, sizeof(payload->data), payload->len) != 0) {
        return -1;
    }
    return 0;
}

static int send_frame_with_flags(int fd, unsigned int type, uint32_t flags,
        uint64_t stream_id, uint64_t frame_id, const spop_buffer *payload) {
    spop_buffer frame;
    uint32_t net_len;
    uint64_t now;
    uint64_t deadline;

    if (build_frame_with_flags(type, flags, stream_id, frame_id, payload,
            &frame) != 0) {
        return -1;
    }
    net_len = htonl((uint32_t)frame.len);
    now = monotonic_milliseconds();
    if (now == 0U) {
        return -1;
    }
    deadline = now + 2000U;
    if (deadline < now) {
        deadline = UINT64_MAX;
    }
    return write_full_until(fd, &net_len, sizeof(net_len), deadline) == 0 &&
        write_full_until(fd, frame.data, frame.len, deadline) == 0 ? 0 : -1;
}

static int send_frame(int fd, unsigned int type, uint64_t stream_id,
        uint64_t frame_id, const spop_buffer *payload) {
    return send_frame_with_flags(fd, type, SPOP_FIN_FLAG, stream_id, frame_id,
        payload);
}

static int send_frame_timeout(int fd, unsigned int type, uint64_t stream_id,
        uint64_t frame_id, const spop_buffer *payload, unsigned int timeout_ms) {
    spop_buffer frame;
    uint32_t net_len;
    uint64_t now;
    uint64_t deadline;

    if (build_frame_with_flags(type, SPOP_FIN_FLAG, stream_id, frame_id,
            payload, &frame) != 0) {
        return -1;
    }
    net_len = htonl((uint32_t)frame.len);
    now = monotonic_milliseconds();
    if (now == 0U) {
        return -1;
    }
    deadline = now + (uint64_t)(timeout_ms == 0U ? 1U : timeout_ms);
    if (deadline < now) {
        deadline = UINT64_MAX;
    }
    return write_full_until(fd, &net_len, sizeof(net_len), deadline) == 0 &&
        write_full_until(fd, frame.data, frame.len, deadline) == 0 ? 0 : -1;
}

static int recv_frame(int fd, spop_frame *frame, unsigned int timeout_ms) {
    uint32_t net_len;
    uint32_t len;
    unsigned char data[SPOP_FRAME_MAX];
    size_t pos;
    uint64_t now;
    uint64_t deadline;
    if (frame == 0) {
        return -1;
    }
    now = monotonic_milliseconds();
    if (now == 0U) {
        return -1;
    }
    deadline = now + (uint64_t)(timeout_ms == 0U ? 1U : timeout_ms);
    if (deadline < now) {
        deadline = UINT64_MAX;
    }
    if (read_full_until(fd, &net_len, sizeof(net_len), deadline) != 0) {
        return -1;
    }
    len = ntohl(net_len);
    if (len == 0 || len > SPOP_FRAME_MAX ||
            read_full_until(fd, data, len, deadline) != 0) {
        return -1;
    }
    pos = 0;
    frame->type = data[pos++];
    if (len - pos < 4U) {
        return -1;
    }
    frame->flags = ((uint32_t)data[pos] << 24) | ((uint32_t)data[pos + 1] << 16) | ((uint32_t)data[pos + 2] << 8) | data[pos + 3];
    pos += 4U;
    /* SPOP 2.0 deprecated payload fragmentation, so every complete frame
     * received by this synchronous agent must carry FIN. Do not pass an
     * incomplete payload to HELLO, NOTIFY, or ModSecurity sinks. */
    if ((frame->flags & SPOP_FIN_FLAG) == 0U) {
        return -1;
    }
    if (read_varint(data, len, &pos, &frame->stream_id) != 0 ||
        read_varint(data, len, &pos, &frame->frame_id) != 0 ||
        len - pos > sizeof(frame->payload)) {
        return -1;
    }
    frame->payload_len = len - pos;
    memcpy(frame->payload, data + pos, frame->payload_len);
    return 0;
}

static int send_agent_hello(int fd, unsigned int max_frame_size,
        unsigned int timeout_ms) {
    spop_buffer payload;

    payload.len = 0;
    if (append_kv_string(&payload, "version", "2.0") != 0 ||
        append_kv_uint32(&payload, "max-frame-size", max_frame_size) != 0 ||
        append_kv_empty_string(&payload, "capabilities") != 0) {
        return -1;
    }
    return send_frame_timeout(fd, SPOP_FRM_AGENT_HELLO, 0, 0, &payload,
        timeout_ms);
}

static int send_agent_disconnect(int fd, unsigned int code, const char *message,
        unsigned int timeout_ms) {
    spop_buffer payload;

    payload.len = 0;
    if (append_kv_uint32(&payload, "status-code", code) != 0 ||
        append_kv_string(&payload, "message", message) != 0) {
        return -1;
    }
    return send_frame_timeout(fd, SPOP_FRM_AGENT_DISCONNECT, 0, 0, &payload,
        timeout_ms);
}
