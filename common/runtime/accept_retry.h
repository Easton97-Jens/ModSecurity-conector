/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_ACCEPT_RETRY_H
#define MSCONNECTOR_ACCEPT_RETRY_H

#include <errno.h>
#include <poll.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Pause after a shortage of file descriptors, memory or threads. The pending
 * connection stays in the backlog, so a retry without a pause would spin. */
#define MSCONNECTOR_ACCEPT_PAUSE_MS 100

/* The process or the system lacks a resource that running workers release. */
static inline int msconnector_accept_error_is_shortage(int error_number) {
    return error_number == EMFILE || error_number == ENFILE ||
        error_number == ENOBUFS || error_number == ENOMEM;
}

/* accept(2) reports these for one failed connection or an interrupted wait.
 * The listener itself stays usable. Every other error is permanent. */
static inline int msconnector_accept_error_is_transient(int error_number) {
    switch (error_number) {
    case EINTR:
    case EAGAIN:
#if EWOULDBLOCK != EAGAIN
    case EWOULDBLOCK:
#endif
    case ECONNABORTED:
    case EPROTO:
    case EPERM:
    case ENETDOWN:
    case ENETUNREACH:
    case EHOSTUNREACH:
    case ETIMEDOUT:
        return 1;
    default:
        return msconnector_accept_error_is_shortage(error_number);
    }
}

/* A signal ends the pause early, so a stop request is not delayed. */
static inline void msconnector_accept_pause(void) {
    (void)poll(NULL, 0U, MSCONNECTOR_ACCEPT_PAUSE_MS);
}

/* One log line for a series of shortages: returns 1 for the first one and
 * then for every 50th, which is about every 5 seconds. A successful accept
 * resets the counter to 0. */
static inline int msconnector_accept_shortage_should_log(unsigned int *count) {
    const unsigned int current = (*count)++;

    return current % 50U == 0U;
}

#ifdef __cplusplus
}
#endif

#endif
