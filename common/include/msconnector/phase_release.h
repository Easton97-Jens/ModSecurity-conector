/* SPDX-License-Identifier: Apache-2.0 */
#ifndef MSCONNECTOR_PHASE_RELEASE_H
#define MSCONNECTOR_PHASE_RELEASE_H

#include "msconnector/phase.h"

#ifdef __cplusplus
extern "C" {
#endif

/*
 * Optional blocking-profile gate. The host owns buffering, resource limits,
 * timeouts, framing, transport, and the lifetime of this per-transaction
 * state. This code never receives body bytes.
 *
 * Record P1, P2, P3 in order only after each final, non-disruptive result.
 * An empty body still needs its final P2 verdict. A partial-inspection result,
 * failure, limit, incomplete input, or deny must never be recorded as allow.
 * P4 is not an input to this gate: use the host's late-action policy.
 */

typedef struct msconnector_phase_release {
    enum msconnector_phase next_phase;
    int stopped;
} msconnector_phase_release;

typedef enum msconnector_phase_release_result {
    MSCONNECTOR_RELEASE_STOP = -1,
    MSCONNECTOR_RELEASE_WAIT = 0,
    MSCONNECTOR_RELEASE_READY = 1
} msconnector_phase_release_result;

static inline void msconnector_phase_release_init(msconnector_phase_release *gate) {
    if (gate != 0) {
        gate->next_phase = MSCONNECTOR_PHASE_REQUEST_HEADERS;
        gate->stopped = 0;
    }
}

static inline void msconnector_phase_release_stop(msconnector_phase_release *gate) {
    if (gate != 0) {
        gate->stopped = 1;
    }
}

/* Returns nonzero only when that final verdict advanced the gate. */
static inline int msconnector_phase_release_record(
    msconnector_phase_release *gate, enum msconnector_phase phase, int final_allow) {
    if (gate == 0 || gate->stopped) {
        return 0;
    }
    if (final_allow != 1 || phase != gate->next_phase ||
        phase < MSCONNECTOR_PHASE_REQUEST_HEADERS ||
        phase > MSCONNECTOR_PHASE_RESPONSE_HEADERS) {
        msconnector_phase_release_stop(gate);
        return 0;
    }
    switch (phase) {
    case MSCONNECTOR_PHASE_REQUEST_HEADERS:
        gate->next_phase = MSCONNECTOR_PHASE_REQUEST_BODY;
        return 1;
    case MSCONNECTOR_PHASE_REQUEST_BODY:
        gate->next_phase = MSCONNECTOR_PHASE_RESPONSE_HEADERS;
        return 1;
    case MSCONNECTOR_PHASE_RESPONSE_HEADERS:
        gate->next_phase = MSCONNECTOR_PHASE_RESPONSE_BODY;
        return 1;
    default:
        msconnector_phase_release_stop(gate);
        return 0;
    }
}

static inline msconnector_phase_release_result msconnector_phase_release_check(
    const msconnector_phase_release *gate, enum msconnector_phase through) {
    if (gate == 0 || gate->stopped ||
        gate->next_phase < MSCONNECTOR_PHASE_REQUEST_HEADERS ||
        gate->next_phase > MSCONNECTOR_PHASE_RESPONSE_BODY ||
        (through != MSCONNECTOR_PHASE_REQUEST_BODY &&
         through != MSCONNECTOR_PHASE_RESPONSE_HEADERS)) {
        return MSCONNECTOR_RELEASE_STOP;
    }
    return gate->next_phase > through ? MSCONNECTOR_RELEASE_READY :
        MSCONNECTOR_RELEASE_WAIT;
}

#ifdef __cplusplus
}
#endif

#endif
