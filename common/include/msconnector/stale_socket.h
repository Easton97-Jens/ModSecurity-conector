/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_STALE_SOCKET_H
#define MSCONNECTOR_STALE_SOCKET_H

#include <errno.h>
#include <fcntl.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <unistd.h>

/*
 * A process that crashes leaves the pathname of its Unix socket behind, and
 * bind() then fails until somebody removes it. This function removes such a
 * leftover so that a restarted service can listen again.
 *
 * The caller must have verified that only the effective user can write to the
 * parent directory. The function removes nothing but a socket of that user on
 * which no process listens: connect() reports ECONNREFUSED only then. A live
 * listener, even one with a full backlog, and every other file stay in place.
 *
 * Returns 1 when the path is free afterwards, otherwise 0.
 */
static inline int msconnector_remove_stale_socket(const char *socket_path)
{
    struct sockaddr_un address;
    struct stat before;
    struct stat after;
    size_t path_size;
    int probe_fd;
    int refused;

    if (socket_path == NULL) {
        return 0;
    }
    if (lstat(socket_path, &before) != 0) {
        return errno == ENOENT;
    }
    path_size = strlen(socket_path);
    if (!S_ISSOCK(before.st_mode) || before.st_uid != geteuid() ||
        path_size == 0U || path_size >= sizeof(address.sun_path)) {
        return 0;
    }
    probe_fd = socket(AF_UNIX, SOCK_STREAM, 0);
    if (probe_fd < 0) {
        return 0;
    }
    if (fcntl(probe_fd, F_SETFD, FD_CLOEXEC) != 0 ||
        fcntl(probe_fd, F_SETFL, O_NONBLOCK) != 0) {
        (void)close(probe_fd);
        return 0;
    }
    memset(&address, 0, sizeof(address));
    address.sun_family = AF_UNIX;
    memcpy(address.sun_path, socket_path, path_size + 1U);
    refused = connect(probe_fd, (const struct sockaddr *)&address,
        sizeof(address)) != 0 && errno == ECONNREFUSED;
    (void)close(probe_fd);
    if (!refused || lstat(socket_path, &after) != 0 ||
        after.st_dev != before.st_dev || after.st_ino != before.st_ino) {
        return 0;
    }
    return unlink(socket_path) == 0 || errno == ENOENT;
}

#endif
