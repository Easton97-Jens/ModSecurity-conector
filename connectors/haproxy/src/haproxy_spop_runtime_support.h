/* SPDX-License-Identifier: Apache-2.0 */
/*
 * Signals, serialized log lines, private files and deadline socket I/O.
 *
 * Private part of haproxy_spop_diagnostic_runtime.c, which includes its
 * parts in a fixed order as one translation unit. Include it nowhere
 * else: it uses the definitions of the parts before it.
 */

static volatile sig_atomic_t stop_requested = 0;
static const unsigned char empty_value[1] = {0};
/* Multiple peer workers can produce runtime evidence concurrently. Keep every
 * timestamp/message/newline/flush sequence one complete operator-visible line.
 * The legacy evaluator uses its own lock because its compatibility binding has
 * no documented concurrent-engine ownership contract. */
static pthread_mutex_t runtime_log_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_mutex_t legacy_evaluation_lock = PTHREAD_MUTEX_INITIALIZER;
static uint64_t last_peer_failure_log_ms = 0U;

static void on_signal(int signum) {
    (void)signum;
    stop_requested = 1;
}

static int install_signal_handlers(void) {
    struct sigaction action;

    memset(&action, 0, sizeof(action));
    action.sa_handler = on_signal;
    sigemptyset(&action.sa_mask);
    action.sa_flags = 0;
    if (sigaction(SIGTERM, &action, 0) != 0) {
        return -1;
    }
    if (sigaction(SIGINT, &action, 0) != 0) {
        return -1;
    }
    return 0;
}

static int begin_log_line(FILE *log) {
    time_t now = time(0);

    if (log == 0) {
        return 0;
    }
    fprintf(log, "%ld ", (long)now);
    return 1;
}

static void end_log_line(FILE *log) {
    fputc('\n', log);
    fflush(log);
}

#define log_line(log, ...) \
    do { \
        if ((log) != 0) { \
            (void)pthread_mutex_lock(&runtime_log_lock); \
            if (begin_log_line(log)) { \
                (void)fprintf((log), __VA_ARGS__); \
                end_log_line(log); \
            } \
            (void)pthread_mutex_unlock(&runtime_log_lock); \
        } \
    } while (0)

static int bounded_cstring_length(const char *value, size_t max_len, size_t *out_len) {
    if (value == 0 || out_len == 0 || max_len == 0) {
        return -1;
    }
    for (size_t len = 0; len < max_len; ++len) {
        if (value[len] == '\0') {
            *out_len = len;
            return 0;
        }
    }
    return -1;
}

static size_t safe_cstring_length(const char *value, size_t max_len) {
    size_t len = 0;

    if (bounded_cstring_length(value, max_len, &len) != 0) {
        return 0;
    }
    return len;
}

static int close_owned_stream(FILE **stream, int owns_stream) {
    int rc = 0;

    if (stream == 0 || *stream == 0) {
        return 0;
    }
    if (owns_stream) {
        rc = msconnector_event_file_close(stream, NULL) ? 0 : -1;
    }
    *stream = 0;
    return rc;
}

static FILE *open_private_file(const char *path, int append) {
    int flags = O_WRONLY | O_CREAT | (append ? O_APPEND : O_TRUNC);
    int fd;
    FILE *file;

    if (path == 0 || path[0] == '\0') {
        return 0;
    }
    fd = open(path, flags, S_IRUSR | S_IWUSR);
    if (fd < 0) {
        return 0;
    }
    file = fdopen(fd, append ? "a" : "w");
    if (file == 0) {
        close(fd);
        return 0;
    }
    return file;
}

static int mkdir_p(const char *path) {
    char tmp[4096];
    size_t len;

    if (path == 0 || path[0] == '\0') {
        return -1;
    }
    if (bounded_cstring_length(path, sizeof(tmp), &len) != 0) {
        return -1;
    }
    if (len == 0) {
        return -1;
    }
    memcpy(tmp, path, len + 1);
    if (tmp[len - 1] == '/') {
        tmp[len - 1] = '\0';
    }
    for (char *p = tmp + 1; *p != '\0'; ++p) {
        if (*p == '/') {
            *p = '\0';
            if (mkdir(tmp, S_IRWXU) != 0 && errno != EEXIST) {
                return -1;
            }
            *p = '/';
        }
    }
    if (mkdir(tmp, S_IRWXU) != 0 && errno != EEXIST) {
        return -1;
    }
    return 0;
}

static int dirname_to_buffer(const char *path, char *out, size_t out_len) {
    const char *slash;
    size_t len;

    slash = strrchr(path, '/');
    if (slash == 0) {
        if (out_len < 2) {
            return -1;
        }
        out[0] = '.';
        out[1] = '\0';
        return 0;
    }
    len = (size_t)(slash - path);
    if (len == 0) {
        len = 1;
    }
    if (len + 1 > out_len) {
        return -1;
    }
    memcpy(out, path, len);
    out[len] = '\0';
    return 0;
}

static int write_text_contents(const char *path, const char *contents) {
    char dir[4096];
    FILE *file;
    int close_rc;

    if (contents == 0 || dirname_to_buffer(path, dir, sizeof(dir)) != 0 ||
            mkdir_p(dir) != 0) {
        return -1;
    }
    file = open_private_file(path, 0);
    if (file == 0) {
        return -1;
    }
    if (fputs(contents, file) == EOF) {
        fclose(file);
        return -1;
    }
    close_rc = fclose(file);
    if (close_rc != 0) {
        return -1;
    }
    return 0;
}

static int write_unsigned_text_file(const char *path, unsigned int value) {
    char contents[32];

    if (snprintf(contents, sizeof(contents), "%u\n", value) < 0) {
        return -1;
    }
    return write_text_contents(path, contents);
}

static int write_process_id_file(const char *path, pid_t process_id) {
    char contents[32];

    if (snprintf(contents, sizeof(contents), "%ld\n", (long)process_id) < 0) {
        return -1;
    }
    return write_text_contents(path, contents);
}

static uint64_t monotonic_milliseconds(void) {
    struct timespec value;

    if (clock_gettime(CLOCK_MONOTONIC, &value) != 0) {
        return 0U;
    }
    return (uint64_t)value.tv_sec * 1000U +
        (uint64_t)value.tv_nsec / 1000000U;
}

/* A peer-local protocol or write failure must be observable, but a hostile
 * peer must not turn the runtime log into an unbounded resource consumer. */
static void log_peer_failure_rate_limited(FILE *log) {
    uint64_t now;

    if (log == 0) {
        return;
    }
    now = monotonic_milliseconds();
    (void)pthread_mutex_lock(&runtime_log_lock);
    if (last_peer_failure_log_ms == 0U ||
        now - last_peer_failure_log_ms >= 1000U) {
        if (begin_log_line(log)) {
            (void)fprintf(log,
                "event=spop-peer-session-failed action=close "
                "reason=protocol-or-write-error");
            end_log_line(log);
        }
        last_peer_failure_log_ms = now;
    }
    (void)pthread_mutex_unlock(&runtime_log_lock);
}

static int read_full_until(int fd, void *buf, size_t len, uint64_t deadline) {
    unsigned char *p = (unsigned char *)buf;
    while (len > 0) {
        ssize_t rc;
        struct pollfd descriptor;
        uint64_t now;
        int wait_ms;

        now = monotonic_milliseconds();
        if (now == 0U || now >= deadline) {
            return -1;
        }
        wait_ms = deadline - now > (uint64_t)INT_MAX ? INT_MAX :
            (int)(deadline - now);
        memset(&descriptor, 0, sizeof(descriptor));
        descriptor.fd = fd;
        descriptor.events = POLLIN;
        do {
            rc = poll(&descriptor, 1U, wait_ms);
        } while (rc < 0 && errno == EINTR);
        if (rc <= 0 || (descriptor.revents & (POLLERR | POLLNVAL | POLLHUP)) != 0) {
            return -1;
        }

        do {
            rc = read(fd, p, len);
        } while (rc < 0 && errno == EINTR);
        if (rc == 0) {
            return -1;
        }
        if (rc < 0) {
            return -1;
        }
        p += rc;
        len -= (size_t)rc;
    }
    return 0;
}

static int write_full_until(int fd, const void *buf, size_t len, uint64_t deadline) {
    const unsigned char *p = (const unsigned char *)buf;
    while (len > 0) {
        ssize_t rc;
        struct pollfd descriptor;
        uint64_t now;
        int wait_ms;

        now = monotonic_milliseconds();
        if (now == 0U || now >= deadline) {
            return -1;
        }
        wait_ms = deadline - now > (uint64_t)INT_MAX ? INT_MAX :
            (int)(deadline - now);
        memset(&descriptor, 0, sizeof(descriptor));
        descriptor.fd = fd;
        descriptor.events = POLLOUT;
        do {
            rc = poll(&descriptor, 1U, wait_ms);
        } while (rc < 0 && errno == EINTR);
        if (rc <= 0 || (descriptor.revents &
                (POLLERR | POLLHUP | POLLNVAL)) != 0) {
            return -1;
        }

        /* Keep the absolute deadline authoritative even when a blocking
         * accepted socket becomes non-writable between poll() and send().
         * MSG_NOSIGNAL turns peer close into a connection-local error while
         * MSG_DONTWAIT prevents this worker from becoming stuck in send(). */
        rc = send(fd, p, len, MSG_NOSIGNAL | MSG_DONTWAIT);
        if (rc < 0 && (errno == EINTR || errno == EAGAIN ||
                errno == EWOULDBLOCK)) {
            continue;
        }
        if (rc <= 0) {
            return -1;
        }
        p += rc;
        len -= (size_t)rc;
    }
    return 0;
}
