// SPDX-License-Identifier: Apache-2.0
//! The existing response, commit/outcome and completion payload contracts.
use super::{ClientError, HostOutcome, ResponseDecision, ResponseHead};
use crate::{
    engine_request::{
        payload::{decode_result, encode_headers, field},
        PendingDecision,
    },
    engine_wire::Frame,
};
use zeroize::Zeroizing;

pub(super) fn encode_headers_command(
    head: &ResponseHead<'_>,
) -> Result<Zeroizing<Vec<u8>>, ClientError> {
    if !(100..=999).contains(&head.status) {
        return Err(ClientError::InvalidInput);
    }
    let mut out = Zeroizing::new(head.status.to_be_bytes().to_vec());
    field(&mut out, head.http_version.as_bytes(), 32, true)?;
    encode_headers(&mut out, head.headers)?;
    Ok(out)
}

pub(super) struct ParsedDecision<'a> {
    pub(super) id: &'a str,
    pub(super) phase: u8,
    pub(super) decision: ResponseDecision,
}

pub(super) fn parse_decision(
    frame: &Frame,
    command: u8,
    flags: u16,
    connection_begin: bool,
    committed: bool,
) -> Result<ParsedDecision<'_>, ClientError> {
    let r = decode_result(frame, command)?;
    let phase_valid = match command {
        4 => r.phase == 4 || (r.phase == 0 && connection_begin && r.action == 0),
        5 => r.phase == 5,
        6 => r.phase == 5 || (r.phase == 0 && r.action == 0),
        _ => false,
    };
    let disruptive = matches!(r.action, 2 | 3);
    let late = command == 6 && r.phase == 5 && committed && disruptive;
    if !phase_valid || r.flags & !2 != flags | u16::from(disruptive) || (r.flags & 2 != 0 && !late)
    {
        return Err(ClientError::Protocol);
    }
    let decision = match r.action {
        0 | 1 if r.status == 0 && r.redirect.is_empty() && (command != 5 || r.action == 0) => {
            if r.action == 0 {
                ResponseDecision::Allow
            } else {
                ResponseDecision::LogOnly
            }
        }
        2 if command != 5 && (400..=599).contains(&r.status) && r.redirect.is_empty() => {
            ResponseDecision::Deny { status: r.status }
        }
        3 if command != 5 && (300..=399).contains(&r.status) => ResponseDecision::Redirect {
            status: r.status,
            location: Zeroizing::new(r.redirect.to_owned()),
        },
        _ => return Err(ClientError::Protocol),
    };
    Ok(ParsedDecision {
        id: r.transaction_id,
        phase: r.phase,
        decision,
    })
}

pub(super) struct Ack<'a> {
    pub(super) command: u8,
    pub(super) action: u8,
    pub(super) phase: u8,
    pub(super) status: u16,
    pub(super) flags: u16,
    pub(super) id: &'a str,
    pub(super) redirect: &'a str,
}
pub(super) fn check_ack(frame: &Frame, expected: Ack<'_>) -> Result<(), ClientError> {
    let r = decode_result(frame, expected.command)?;
    if r.action != expected.action
        || r.phase != expected.phase
        || r.status != expected.status
        || r.flags != expected.flags
        || r.transaction_id != expected.id
        || r.redirect != expected.redirect
    {
        return Err(ClientError::Protocol);
    }
    Ok(())
}

pub(super) struct OutcomeContext<'a> {
    pub(super) pending: &'a PendingDecision,
    pub(super) committed: bool,
    pub(super) http1: bool,
    pub(super) visible_status: u16,
    pub(super) flags: u16,
}
pub(super) struct EncodedOutcome {
    pub(super) data: [u8; 4],
    action: u8,
    phase: u8,
    status: u16,
    flags: u16,
    redirect: Zeroizing<String>,
}
impl EncodedOutcome {
    pub(super) fn acknowledgement<'a>(&'a self, id: &'a str) -> Ack<'a> {
        Ack {
            command: 10,
            action: self.action,
            phase: self.phase,
            status: self.status,
            flags: self.flags,
            id,
            redirect: &self.redirect,
        }
    }
}

pub(super) fn encode_outcome(
    outcome: HostOutcome,
    ctx: OutcomeContext<'_>,
) -> Result<EncodedOutcome, ClientError> {
    let late = ctx.pending.phase == 5 && ctx.committed;
    let (action, applied, visible, ack_status, ack_flags) = match (&ctx.pending.decision, outcome) {
        (ResponseDecision::Deny { status }, HostOutcome::Denied { status: visible })
            if !late && *status == visible =>
        {
            (2, 1, visible, visible, ctx.flags | 1)
        }
        (
            ResponseDecision::Redirect { status, .. },
            HostOutcome::Redirected { status: visible },
        ) if !late && *status == visible => (3, 1, visible, visible, ctx.flags | 1),
        (_, HostOutcome::LogOnly { visible_status })
            if late && visible_status == ctx.visible_status =>
        {
            (1, 0, visible_status, 0, ctx.flags | 2)
        }
        (_, HostOutcome::Http1ConnectionAborted { visible_status })
            if late && ctx.http1 && visible_status == ctx.visible_status =>
        {
            (5, 1, visible_status, visible_status, ctx.flags | 3)
        }
        _ => return Err(ClientError::InvalidInput),
    };
    let redirect = if action != 1 {
        match &ctx.pending.decision {
            ResponseDecision::Redirect { location, .. } => location.clone(),
            _ => Zeroizing::new(String::new()),
        }
    } else {
        Zeroizing::new(String::new())
    };
    let [hi, lo] = visible.to_be_bytes();
    Ok(EncodedOutcome {
        data: [action, applied, hi, lo],
        action,
        phase: ctx.pending.phase,
        status: ack_status,
        flags: ack_flags,
        redirect,
    })
}
