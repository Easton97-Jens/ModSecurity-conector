// SPDX-License-Identifier: Apache-2.0
//! Scalar companion shares; constructing this plan never loads a native engine.
#![forbid(unsafe_code)]

use super::{invalid, Error};
use modsecurity_core::runtime::connector_runtime::{CompanionLimits, RuntimeConfig};
use std::num::NonZeroUsize;

pub(super) const PENDING: &str = "ENGVOYEXT_PROC_INTERNAL_COMPOSITE_PENDING";
pub(super) const TOTAL: &str = "ENGVOYEXT_PROC_INTERNAL_COMPOSITE_TOTAL";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Capacity {
    pub(super) pending: usize,
    pub(super) total: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Plan {
    workers: usize,
    capacity: Capacity,
}

impl Plan {
    pub(super) fn configured(
        workers: NonZeroUsize,
        active: usize,
        runtime: Option<&str>,
    ) -> Result<Self, Error> {
        let defaults = CompanionLimits::default();
        let (pending, total) = if let Some(path) = runtime {
            let config = RuntimeConfig::load("envoy", path)
                .map_err(|_| invalid("composite worker configuration failed"))?;
            (
                config.response_companion_pending_limit(),
                config.response_companion_total_limit(),
            )
        } else {
            (defaults.pending_limit, defaults.total_limit)
        };
        Self::new(workers.get(), active, pending, total)
    }

    fn new(workers: usize, active: usize, pending: usize, total: usize) -> Result<Self, Error> {
        let total = total.min(active);
        let pending = pending.min(total);
        if workers == 0 || workers > pending {
            return Err(invalid(
                "composite worker shares cannot fund one pending transaction each",
            )
            .into());
        }
        Ok(Self {
            workers,
            capacity: Capacity { pending, total },
        })
    }

    pub(super) fn share(self, index: usize) -> Result<Capacity, Error> {
        if index >= self.workers {
            return Err(invalid("composite worker share index is invalid").into());
        }
        let split = |limit| limit / self.workers + usize::from(index < limit % self.workers);
        Ok(Capacity {
            pending: split(self.capacity.pending),
            total: split(self.capacity.total),
        })
    }
}

/// Internal child fields are required together and never configure a public parent.
pub(super) fn child(
    composite: bool,
    active: usize,
    pending: Option<&str>,
    total: Option<&str>,
) -> Result<Option<Capacity>, Error> {
    if !composite {
        return if pending.is_none() && total.is_none() {
            Ok(None)
        } else {
            Err(invalid("companion shares require a composite private child").into())
        };
    }
    let positive = |raw: Option<&str>| -> Result<usize, Error> {
        let raw = raw.ok_or_else(|| invalid("composite private child share is missing"))?;
        let value: usize = raw.parse()?;
        if value == 0 || value > active || raw != value.to_string() {
            return Err(invalid("composite private child share is invalid").into());
        }
        Ok(value)
    };
    let capacity = Capacity {
        pending: positive(pending)?,
        total: positive(total)?,
    };
    if capacity.pending > capacity.total {
        return Err(invalid("pending companion share exceeds total share").into());
    }
    Ok(Some(capacity))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_preserve_the_clamped_global_pending_and_total_limits() {
        for active in [1, 2, 3, 7, 128] {
            for total in [1, 2, 6, 128, 1024] {
                for pending in [1, 2, 5, total] {
                    for workers in 1..=active {
                        let effective_total = total.min(active);
                        let effective_pending = pending.min(effective_total);
                        let plan = Plan::new(workers, active, pending, total);
                        if workers > effective_pending {
                            assert!(plan.is_err());
                            continue;
                        }
                        let plan = plan.unwrap();
                        let shares: Vec<_> = (0..workers).map(|i| plan.share(i).unwrap()).collect();
                        assert_eq!(
                            shares.iter().map(|s| s.total).sum::<usize>(),
                            effective_total
                        );
                        assert_eq!(
                            shares.iter().map(|s| s.pending).sum::<usize>(),
                            effective_pending
                        );
                        for (i, share) in shares.iter().enumerate() {
                            let active_share = active / workers + usize::from(i < active % workers);
                            assert!(share.pending > 0 && share.pending <= share.total);
                            assert!(share.total <= active_share);
                        }
                        assert!(plan.share(workers).is_err());
                    }
                }
            }
        }
        assert!(Plan::new(0, 2, 2, 2).is_err());
        assert!(Plan::new(1, 0, 1, 1).is_err());
    }

    #[test]
    fn private_fields_are_paired_canonical_bounded_and_composite_only() {
        assert_eq!(child(false, 2, None, None).unwrap(), None);
        assert_eq!(
            child(true, 2, Some("1"), Some("2")).unwrap(),
            Some(Capacity {
                pending: 1,
                total: 2
            })
        );
        for (pending, total) in [
            (None, None),
            (Some("1"), None),
            (None, Some("1")),
            (Some("0"), Some("1")),
            (Some("01"), Some("2")),
            (Some("+1"), Some("2")),
            (Some("2"), Some("1")),
            (Some("1"), Some("3")),
        ] {
            assert!(child(true, 2, pending, total).is_err());
        }
        assert!(child(false, 2, Some("1"), Some("1")).is_err());
    }
}
