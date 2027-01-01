// SPDX-License-Identifier: Apache-2.0
//! Pure routing of real generated-denial output; no host API or commit claim.
#![forbid(unsafe_code)]

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum GeneratedDeny {
    #[default]
    Idle,
    Pending,
    Accepted,
    CloseRequested,
    Failed,
}

impl GeneratedDeny {
    /// OK means accepted by the next filter, not completed on the transport.
    pub(crate) fn from_filter_result(result: isize, ok: isize, again: isize) -> Self {
        if result == again {
            Self::Pending
        } else if result == ok {
            Self::Accepted
        } else {
            Self::Failed
        }
    }

    pub(crate) fn can_drain(self) -> bool {
        matches!(self, Self::Pending | Self::Accepted)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StatusRoute {
    Http,
    Close,
    Invalid,
}

pub(crate) fn status_route(status: isize, close: isize) -> StatusRoute {
    if status == close {
        StatusRoute::Close
    } else if (200..=599).contains(&status) {
        StatusRoute::Http
    } else {
        StatusRoute::Invalid
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BodyRoute {
    Continue,
    DrainGenerated,
    Reject,
}

pub(crate) fn body_route(
    terminal_p4: bool,
    safe_continuation: bool,
    failed_after_headers: bool,
    generated: GeneratedDeny,
    has_bytes: bool,
    eos: bool,
) -> BodyRoute {
    if failed_after_headers
        || matches!(
            generated,
            GeneratedDeny::Failed | GeneratedDeny::CloseRequested
        )
    {
        return BodyRoute::Reject;
    }
    if generated.can_drain() {
        // Drain only the downstream-owned generated response, never another
        // original chain or another EOS. No Core commit state is reopened.
        return if terminal_p4 && !has_bytes && !eos {
            BodyRoute::DrainGenerated
        } else {
            BodyRoute::Reject
        };
    }
    if terminal_p4 && !safe_continuation {
        BodyRoute::Reject
    } else {
        BodyRoute::Continue
    }
}

#[cfg(test)]
#[path = "response_output/tests.rs"]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FilterPhase {
    Header,
    Body,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DecisionEffect {
    Http,
    Close(isize),
    InternalFailure,
}

pub(crate) fn decision_effect(
    status: isize,
    close: isize,
    error: isize,
    phase: FilterPhase,
) -> DecisionEffect {
    match status_route(status, close) {
        StatusRoute::Http => DecisionEffect::Http,
        // The header caller handles positive444; the body/event-pipe caller
        // only aborts on NGX_ERROR. Merely returning444 from a body filter
        // does not request termination. The variant records close intent,
        // never a fabricated successful transport result.
        StatusRoute::Close => DecisionEffect::Close(match phase {
            FilterPhase::Header => status,
            FilterPhase::Body => error,
        }),
        StatusRoute::Invalid => DecisionEffect::InternalFailure,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoBodyRoute {
    ExistingHeaderDecision,
    OwnedGenerated,
}

pub(crate) fn no_body_route(terminal_p4: bool) -> NoBodyRoute {
    if terminal_p4 {
        // Avoid the legacy finalizer's reentrant special-response body and
        // intentional NGX_ERROR unwind; use the same owned empty output.
        NoBodyRoute::OwnedGenerated
    } else {
        NoBodyRoute::ExistingHeaderDecision
    }
}

#[cfg(test)]
#[path = "response_output/tests_v3.rs"]
mod tests_v3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum HttpOutputPlan {
    HeaderOnly,
    HeaderAndEmptyBody,
}

pub(crate) fn http_output_plan(phase: FilterPhase) -> HttpOutputPlan {
    match phase {
        FilterPhase::Header => HttpOutputPlan::HeaderOnly,
        FilterPhase::Body => HttpOutputPlan::HeaderAndEmptyBody,
    }
}

#[cfg(test)]
#[path = "response_output/tests_v3_header.rs"]
mod tests_v3_header;
