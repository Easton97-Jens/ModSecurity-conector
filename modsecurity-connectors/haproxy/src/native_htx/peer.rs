// SPDX-License-Identifier: Apache-2.0
//! Host-independent ownership of the existing Core MRC1 client.

use modsecurity_core::{
    decision::DecisionKind,
    decision_action::DecisionAction,
    late_intervention::{self, LateInterventionAction},
    response::Response,
    runtime::{
        response_companion_client::{Client, CompanionResult},
        response_companion_protocol::CancelCause,
    },
};
use std::os::unix::net::UnixStream;
use zeroize::{Zeroize, Zeroizing};

use super::Config;

pub(super) enum Action {
    Continue,
    Deny(u16),
    Redirect(u16, Zeroizing<Vec<u8>>),
    LogOnly,
    Stop,
}

/// No Drop IPC: dropping the actual socket reports an unfinished owner as a
/// connector failure. Core Client::close would instead invent ClientCancel.
pub(super) struct Peer {
    client: Client<UnixStream>,
    result: CompanionResult,
    committed: bool,
}

impl Drop for Peer {
    fn drop(&mut self) {
        self.clear_result();
    }
}

impl Peer {
    fn clear_result(&mut self) {
        if let Some(value) = self.result.redirect_url.as_mut() {
            value.zeroize();
        }
        if let Some(value) = self.result.rule_id.as_mut() {
            value.zeroize();
        }
        self.result.destroy();
    }

    pub(super) fn claim(config: &Config, handle: &str) -> Result<Self, ()> {
        let mut peer = Self {
            client: Client::default(),
            result: CompanionResult::default(),
            committed: false,
        };
        if !peer.client.open(
            &config.socket,
            config.timeout_ms,
            config.uid,
            config.gid,
            None,
        ) || !peer.client.claim(handle, &mut peer.result, None)
        {
            return Err(());
        }
        Ok(peer)
    }

    pub(super) fn headers(&mut self, response: &Response<'_>) -> Result<Action, ()> {
        self.clear_result();
        if !self
            .client
            .response_headers(response, &mut self.result, None)
        {
            return Err(());
        }
        self.action()
    }

    pub(super) fn commit(&mut self) -> Result<(), ()> {
        if !self.committed {
            self.clear_result();
            if !self.client.commit(1, 0, &mut self.result, None) {
                return Err(());
            }
            self.committed = true;
        }
        Ok(())
    }

    pub(super) fn body(&mut self, data: &[u8]) -> Result<(), ()> {
        self.commit()?;
        for chunk in data.chunks(16 * 1024) {
            self.clear_result();
            if !self.client.body_chunk(chunk, &mut self.result, None)
                || !matches!(
                    self.result.decision,
                    DecisionKind::Allow | DecisionKind::LogOnly
                )
            {
                return Err(());
            }
        }
        Ok(())
    }

    pub(super) fn end(&mut self) -> Result<Action, ()> {
        self.commit()?;
        self.clear_result();
        if !self.client.body_eos(&mut self.result, None) {
            return Err(());
        }
        self.action()
    }

    fn action(&self) -> Result<Action, ()> {
        if self.result.body_limit {
            return Ok(Action::Stop);
        }
        match self.result.decision {
            DecisionKind::Allow => Ok(Action::Continue),
            DecisionKind::LogOnly => Ok(Action::Continue),
            DecisionKind::Deny | DecisionKind::Redirect if self.committed => {
                // This role refuses Strict at configuration. Passing the actual
                // commitment boundary to Core therefore selects ordinary Off/Safe.
                match late_intervention::resolve(None, true, false, false) {
                    LateInterventionAction::LogOnly => Ok(Action::LogOnly),
                    _ => Err(()),
                }
            }
            DecisionKind::Deny
                if modsecurity_core::block_statuses::is_allowed(i32::from(self.result.status)) =>
            {
                Ok(Action::Deny(self.result.status))
            }
            DecisionKind::Redirect => {
                let url = self.result.redirect_url.as_ref().ok_or(())?;
                if !matches!(self.result.status, 301 | 302 | 303 | 307 | 308)
                    || url.is_empty()
                    || url.len() > 4096
                    || url.iter().any(|b| *b <= 32 || *b == 127)
                {
                    return Err(());
                }
                Ok(Action::Redirect(
                    self.result.status,
                    Zeroizing::new(url.clone()),
                ))
            }
            DecisionKind::Drop | DecisionKind::ConnectionAbort => Ok(Action::Stop),
            _ => Err(()),
        }
    }

    pub(super) fn outcome(&mut self, action: DecisionAction, status: u16, aborted: bool) -> bool {
        self.clear_result();
        self.client.outcome(
            action,
            i32::from(status),
            i32::from(aborted),
            &mut self.result,
            None,
        )
    }

    pub(super) fn release(&mut self) -> bool {
        self.clear_result();
        self.client.release(&mut self.result, None)
    }

    pub(super) fn cancel(&mut self, cause: CancelCause) {
        self.clear_result();
        let _ = self.client.cancel_with_cause(cause, &mut self.result, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn peer(kind: DecisionKind, committed: bool, body_limit: bool) -> Peer {
        Peer {
            client: Client::default(),
            committed,
            result: CompanionResult {
                success: true,
                decision: kind,
                body_limit,
                status: 403,
                ..CompanionResult::default()
            },
        }
    }

    #[test]
    fn native_response_limit_remains_terminal_under_ordinary_late_policy() {
        let ordinary = peer(DecisionKind::Deny, true, false);
        assert!(matches!(ordinary.action(), Ok(Action::LogOnly)));
        let native_limit = peer(DecisionKind::Deny, true, true);
        assert!(matches!(native_limit.action(), Ok(Action::Stop)));
        let precommit = peer(DecisionKind::Deny, false, false);
        assert!(matches!(precommit.action(), Ok(Action::Deny(403))));
    }

    #[test]
    fn literal_redirect_rejects_control_bytes_and_unavailable_status() {
        let mut peer = peer(DecisionKind::Redirect, false, false);
        peer.result.status = 302;
        peer.result.redirect_url = Some(b"https://example.test/next?x=%[src]".to_vec());
        assert!(matches!(peer.action(), Ok(Action::Redirect(302, _))));
        peer.result.redirect_url = Some(b"/next\r\nX-Test: value".to_vec());
        assert!(peer.action().is_err());
        peer.result.redirect_url = Some(b"/next".to_vec());
        peer.result.status = 200;
        assert!(peer.action().is_err());
    }
}
