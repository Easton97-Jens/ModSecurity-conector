// SPDX-License-Identifier: Apache-2.0
//! Preserve the no-body caller contract when the original204/304 becomes403.
use super::*;

#[test]
fn no_body_header_plan_stops_original_input_and_owns_no_second_body_eos() {
    assert_eq!(
        http_output_plan(FilterPhase::Header),
        HttpOutputPlan::HeaderOnly
    );
    assert_eq!(
        http_output_plan(FilterPhase::Body),
        HttpOutputPlan::HeaderAndEmptyBody
    );
}
