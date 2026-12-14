/* SPDX-License-Identifier: Apache-2.0 */

#include <assert.h>
#include "msconnector/phase_release.h"

#define P1 MSCONNECTOR_PHASE_REQUEST_HEADERS
#define P2 MSCONNECTOR_PHASE_REQUEST_BODY
#define P3 MSCONNECTOR_PHASE_RESPONSE_HEADERS
#define P4 MSCONNECTOR_PHASE_RESPONSE_BODY

static void ordered_release(void) {
    msconnector_phase_release gate;

    msconnector_phase_release_init(&gate);
    assert(msconnector_phase_release_check(&gate, P2) == MSCONNECTOR_RELEASE_WAIT);
    assert(msconnector_phase_release_check(&gate, P3) == MSCONNECTOR_RELEASE_WAIT);
    assert(msconnector_phase_release_record(&gate, P1, 1));
    assert(msconnector_phase_release_check(&gate, P2) == MSCONNECTOR_RELEASE_WAIT);
    assert(msconnector_phase_release_record(&gate, P2, 1));
    assert(msconnector_phase_release_check(&gate, P2) == MSCONNECTOR_RELEASE_READY);
    assert(msconnector_phase_release_check(&gate, P3) == MSCONNECTOR_RELEASE_WAIT);
    assert(msconnector_phase_release_record(&gate, P3, 1));
    /* No P4 verdict is needed for either response boundary. */
    assert(msconnector_phase_release_check(&gate, P3) == MSCONNECTOR_RELEASE_READY);
    assert(msconnector_phase_release_check(&gate, P4) == MSCONNECTOR_RELEASE_STOP);
}

static void rejected_verdicts(void) {
    const enum msconnector_phase phases[] = {P1, P2, P3};
    msconnector_phase_release gate;
    unsigned int reject;
    unsigned int phase;

    for (reject = 0U; reject < 3U; ++reject) {
        msconnector_phase_release_init(&gate);
        for (phase = 0U; phase < reject; ++phase) {
            assert(msconnector_phase_release_record(&gate, phases[phase], 1));
        }
        assert(!msconnector_phase_release_record(&gate, phases[reject], 0));
        assert(msconnector_phase_release_check(&gate, P2) == MSCONNECTOR_RELEASE_STOP);
        assert(msconnector_phase_release_check(&gate, P3) == MSCONNECTOR_RELEASE_STOP);
        assert(!msconnector_phase_release_record(&gate, phases[reject], 1));
    }
}

static void invalid_or_interrupted(void) {
    msconnector_phase_release gate = {MSCONNECTOR_PHASE_CONNECTION, 0};

    assert(msconnector_phase_release_check(&gate, P2) == MSCONNECTOR_RELEASE_STOP);
    assert(msconnector_phase_release_check(0, P2) == MSCONNECTOR_RELEASE_STOP);
    assert(!msconnector_phase_release_record(0, P1, 1));

    msconnector_phase_release_init(&gate);
    assert(!msconnector_phase_release_record(&gate, P2, 1));
    assert(!msconnector_phase_release_record(&gate, P1, 1));

    msconnector_phase_release_init(&gate);
    assert(msconnector_phase_release_record(&gate, P1, 1));
    assert(!msconnector_phase_release_record(&gate, P1, 1));
    assert(msconnector_phase_release_check(&gate, P3) == MSCONNECTOR_RELEASE_STOP);

    msconnector_phase_release_init(&gate);
    assert(!msconnector_phase_release_record(&gate, P1, -1));
    assert(msconnector_phase_release_check(&gate, P2) == MSCONNECTOR_RELEASE_STOP);

    msconnector_phase_release_init(&gate);
    assert(msconnector_phase_release_record(&gate, P1, 1));
    msconnector_phase_release_stop(&gate);
    msconnector_phase_release_stop(&gate);
    assert(msconnector_phase_release_check(&gate, P2) == MSCONNECTOR_RELEASE_STOP);
}

int main(void) {
    ordered_release();
    rejected_verdicts();
    invalid_or_interrupted();
    return 0;
}
