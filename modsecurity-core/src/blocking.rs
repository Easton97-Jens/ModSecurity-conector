// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/blocking.c` and its header.
//!
//! Block actions and the blocking policy built from an action and a
//! requested status. The C functions accept any integer as the action; the
//! `_raw` functions take that integer and reproduce the C result for values
//! the Rust enum cannot hold.

use crate::block_statuses;

/// `enum msconnector_block_action`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum BlockAction {
    /// `MSCONNECTOR_BLOCK_ACTION_DENY`
    Deny = 0,
    /// `MSCONNECTOR_BLOCK_ACTION_REDIRECT`
    Redirect = 1,
    /// `MSCONNECTOR_BLOCK_ACTION_DROP`
    Drop = 2,
    /// `MSCONNECTOR_BLOCK_ACTION_LOG_ONLY`
    LogOnly = 3,
    /// `MSCONNECTOR_BLOCK_ACTION_ABORT_CONNECTION`
    AbortConnection = 4,
}

impl BlockAction {
    /// Maps a raw C `enum msconnector_block_action` value to the enum;
    /// `None` for a value outside the C enum. No C counterpart.
    #[must_use]
    pub const fn from_raw(raw: i32) -> Option<Self> {
        match raw {
            0 => Some(Self::Deny),
            1 => Some(Self::Redirect),
            2 => Some(Self::Drop),
            3 => Some(Self::LogOnly),
            4 => Some(Self::AbortConnection),
            _ => None,
        }
    }
}

/// `msconnector_blocking_policy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockingPolicy {
    /// The block action.
    pub action: BlockAction,
    /// The normalized response status; `0` for a non-disruptive action.
    pub status: i32,
}

impl BlockingPolicy {
    /// `msconnector_blocking_policy_make`: the action with
    /// [`block_statuses::normalize`]d `requested_status`, or status `0` when
    /// the action is not disruptive.
    #[must_use]
    pub fn make(action: BlockAction, requested_status: i32) -> Self {
        Self {
            action,
            status: policy_status_raw(action as i32, requested_status),
        }
    }
}

/// `msconnector_block_action_name`.
#[must_use]
pub const fn action_name(action: BlockAction) -> &'static str {
    match action {
        BlockAction::Deny => "deny",
        BlockAction::Redirect => "redirect",
        BlockAction::Drop => "drop",
        BlockAction::LogOnly => "log_only",
        BlockAction::AbortConnection => "abort_connection",
    }
}

/// `msconnector_block_action_name` over the raw C value: a value outside
/// the C enum is `"deny"`, as in C (even though
/// [`action_is_disruptive_raw`] is `false` for it).
#[must_use]
pub const fn action_name_raw(action: i32) -> &'static str {
    match BlockAction::from_raw(action) {
        Some(action) => action_name(action),
        None => "deny",
    }
}

/// `msconnector_block_action_is_disruptive`: every action except
/// [`BlockAction::LogOnly`].
#[must_use]
pub const fn action_is_disruptive(action: BlockAction) -> bool {
    matches!(
        action,
        BlockAction::Deny
            | BlockAction::Redirect
            | BlockAction::Drop
            | BlockAction::AbortConnection
    )
}

/// `msconnector_block_action_is_disruptive` over the raw C value: a value
/// outside the C enum is not disruptive, as in C.
#[must_use]
pub const fn action_is_disruptive_raw(action: i32) -> bool {
    match BlockAction::from_raw(action) {
        Some(action) => action_is_disruptive(action),
        None => false,
    }
}

/// The `status` field `msconnector_blocking_policy_make` computes for a raw
/// C action value; C copies the action itself into the policy unchanged. A
/// value outside the C enum is not disruptive, so its status is `0`.
#[must_use]
pub fn policy_status_raw(action: i32, requested_status: i32) -> i32 {
    if action_is_disruptive_raw(action) {
        block_statuses::normalize(requested_status)
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_c() {
        assert_eq!(BlockAction::Deny as i32, 0);
        assert_eq!(BlockAction::AbortConnection as i32, 4);
        assert_eq!(action_name(BlockAction::Deny), "deny");
        assert_eq!(action_name(BlockAction::Redirect), "redirect");
        assert_eq!(action_name(BlockAction::Drop), "drop");
        assert_eq!(action_name(BlockAction::LogOnly), "log_only");
        assert_eq!(
            action_name(BlockAction::AbortConnection),
            "abort_connection"
        );
        assert_eq!(action_name_raw(3), "log_only");
        assert_eq!(action_name_raw(5), "deny");
        assert_eq!(action_name_raw(-1), "deny");
    }

    #[test]
    fn disruptive_matches_c() {
        assert!(action_is_disruptive(BlockAction::Deny));
        assert!(action_is_disruptive(BlockAction::Redirect));
        assert!(action_is_disruptive(BlockAction::Drop));
        assert!(!action_is_disruptive(BlockAction::LogOnly));
        assert!(action_is_disruptive(BlockAction::AbortConnection));
        assert!(!action_is_disruptive_raw(5));
        assert!(!action_is_disruptive_raw(-1));
    }

    #[test]
    fn policy_make_normalizes_disruptive_statuses() {
        assert_eq!(
            BlockingPolicy::make(BlockAction::Deny, 0),
            BlockingPolicy {
                action: BlockAction::Deny,
                status: 403
            }
        );
        assert_eq!(BlockingPolicy::make(BlockAction::Deny, 503).status, 503);
        assert_eq!(BlockingPolicy::make(BlockAction::Deny, 200).status, 500);
        assert_eq!(BlockingPolicy::make(BlockAction::Deny, 99).status, 500);
        assert_eq!(BlockingPolicy::make(BlockAction::Drop, 0).status, 403);
        assert_eq!(
            BlockingPolicy::make(BlockAction::AbortConnection, 429).status,
            429
        );
        // C quirk kept: a redirect status is not a block response, so it
        // normalizes to the default error status.
        assert_eq!(BlockingPolicy::make(BlockAction::Redirect, 302).status, 500);
    }

    #[test]
    fn non_disruptive_actions_force_status_zero() {
        assert_eq!(
            BlockingPolicy::make(BlockAction::LogOnly, 403),
            BlockingPolicy {
                action: BlockAction::LogOnly,
                status: 0
            }
        );
        assert_eq!(BlockingPolicy::make(BlockAction::LogOnly, 0).status, 0);
        assert_eq!(policy_status_raw(5, 403), 0);
        assert_eq!(policy_status_raw(-1, 0), 0);
        assert_eq!(policy_status_raw(0, 0), 403);
    }
}
