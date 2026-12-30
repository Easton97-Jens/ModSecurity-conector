// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/adapter.c`, `common/include/msconnector/adapter.h`
//! and `common/include/msconnector/transaction.h`.
//!
//! A connector adapter is a table of optional callbacks plus the adapter's
//! own state. C passes that state as `void *userdata` to every callback;
//! here it is the generic `U` held by [`Adapter`], and every callback is a
//! plain `fn` pointer that receives it. `None` is a C `NULL` callback.
//!
//! Mapping decisions:
//! - `metadata` and `capabilities` receive `&U` and may borrow their answer
//!   from it; `None` is a C `NULL` return.
//! - `init`, `cleanup`, the five `process_*` callbacks and `finish` receive
//!   `&mut U` and non-null references. C passes nullable pointers, but no C
//!   code calls these callbacks (only the Framework helper test installs
//!   them), so a `NULL` argument has no defined meaning; a Rust driver always
//!   passes all of them.
//! - Their `int` return stays `i32`: C does not define its meaning and no C
//!   caller reads it.
//! - [`supports_phase`] is exhaustive over the closed [`Phase`] enum; C's
//!   `default: return 0` branch for a value outside the enum is not
//!   reachable.

use crate::adapter_metadata::AdapterMetadata;
use crate::capabilities::Capabilities;
use crate::config::Config;
use crate::decision::Decision;
use crate::error::Error;
use crate::intervention::Intervention;
use crate::phase::Phase;
use crate::request::Request;
use crate::response::Response;

/// `msconnector_transaction_view` (from `transaction.h`): the transaction
/// a phase callback sees. The C pointers are borrowed and nullable; `None`
/// is C `NULL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransactionView<'a> {
    /// Transaction id.
    pub transaction_id: Option<&'a str>,
    /// Request view.
    pub request: Option<&'a Request<'a>>,
    /// Response view.
    pub response: Option<&'a Response<'a>>,
    /// Current intervention.
    pub intervention: Intervention<'a>,
}

/// C `metadata` callback type.
pub type MetadataFn<U> = for<'u> fn(&'u U) -> Option<&'u AdapterMetadata<'u>>;
/// C `capabilities` callback type.
pub type CapabilitiesFn<U> = for<'u> fn(&'u U) -> Option<&'u Capabilities<'u>>;
/// C `init` callback type.
pub type InitFn<U> = fn(&mut U, &Config<'_>, &mut Error) -> i32;
/// C `cleanup` callback type.
pub type CleanupFn<U> = fn(&mut U);
/// C `process_*` callback type (one per phase).
pub type PhaseFn<U> = fn(&mut U, &mut TransactionView<'_>, &mut Decision<'_>, &mut Error) -> i32;
/// C `finish` callback type.
pub type FinishFn<U> = fn(&mut U, &mut TransactionView<'_>, &mut Error) -> i32;

/// `msconnector_adapter`: optional callbacks plus the adapter state
/// (`userdata`).
#[derive(Debug, Clone)]
pub struct Adapter<U> {
    /// Returns the adapter metadata.
    pub metadata: Option<MetadataFn<U>>,
    /// Returns the declared capabilities.
    pub capabilities: Option<CapabilitiesFn<U>>,
    /// Initializes the adapter from the configuration.
    pub init: Option<InitFn<U>>,
    /// Releases the adapter state.
    pub cleanup: Option<CleanupFn<U>>,
    /// Connection phase.
    pub process_connection: Option<PhaseFn<U>>,
    /// Request headers phase.
    pub process_request_headers: Option<PhaseFn<U>>,
    /// Request body phase.
    pub process_request_body: Option<PhaseFn<U>>,
    /// Response headers phase.
    pub process_response_headers: Option<PhaseFn<U>>,
    /// Response body phase.
    pub process_response_body: Option<PhaseFn<U>>,
    /// Logging phase (end of the transaction).
    pub finish: Option<FinishFn<U>>,
    /// The adapter state (C `void *userdata`).
    pub userdata: U,
}

impl<U> Adapter<U> {
    /// `msconnector_adapter_init`: every callback `None`. C also sets
    /// `userdata` to `NULL`; here the caller supplies the state.
    #[must_use]
    pub const fn new(userdata: U) -> Self {
        Self {
            metadata: None,
            capabilities: None,
            init: None,
            cleanup: None,
            process_connection: None,
            process_request_headers: None,
            process_request_body: None,
            process_response_headers: None,
            process_response_body: None,
            finish: None,
            userdata,
        }
    }
}

impl<U: Default> Default for Adapter<U> {
    fn default() -> Self {
        Self::new(U::default())
    }
}

/// `msconnector_adapter_has_metadata`: the adapter is present and has a
/// `metadata` callback.
#[must_use]
pub fn has_metadata<U>(adapter: Option<&Adapter<U>>) -> bool {
    adapter.is_some_and(|adapter| adapter.metadata.is_some())
}

/// `msconnector_adapter_has_capabilities`: the adapter is present and has a
/// `capabilities` callback.
#[must_use]
pub fn has_capabilities<U>(adapter: Option<&Adapter<U>>) -> bool {
    adapter.is_some_and(|adapter| adapter.capabilities.is_some())
}

/// `msconnector_adapter_supports_phase`: the adapter is present and has the
/// callback for `phase` (`finish` for [`Phase::Logging`]). [`Phase::Uri`]
/// has no callback and is never supported.
#[must_use]
pub fn supports_phase<U>(adapter: Option<&Adapter<U>>, phase: Phase) -> bool {
    let Some(adapter) = adapter else {
        return false;
    };
    match phase {
        Phase::Connection => adapter.process_connection.is_some(),
        Phase::RequestHeaders => adapter.process_request_headers.is_some(),
        Phase::RequestBody => adapter.process_request_body.is_some(),
        Phase::ResponseHeaders => adapter.process_response_headers.is_some(),
        Phase::ResponseBody => adapter.process_response_body.is_some(),
        Phase::Logging => adapter.finish.is_some(),
        Phase::Uri => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use crate::intervention;

    const ALL_PHASES: [Phase; 7] = [
        Phase::Connection,
        Phase::Uri,
        Phase::RequestHeaders,
        Phase::RequestBody,
        Phase::ResponseHeaders,
        Phase::ResponseBody,
        Phase::Logging,
    ];

    #[derive(Default)]
    struct State {
        calls: u32,
    }

    fn phase(
        state: &mut State,
        _: &mut TransactionView<'_>,
        _: &mut Decision<'_>,
        _: &mut Error,
    ) -> i32 {
        state.calls += 1;
        1
    }

    fn finish(state: &mut State, _: &mut TransactionView<'_>, _: &mut Error) -> i32 {
        state.calls += 1;
        1
    }

    #[test]
    fn new_adapter_has_no_callbacks() {
        let adapter = Adapter::<State>::default();
        assert!(!has_metadata(Some(&adapter)));
        assert!(!has_capabilities(Some(&adapter)));
        for phase in ALL_PHASES {
            assert!(!supports_phase(Some(&adapter), phase));
        }
    }

    #[test]
    fn missing_adapter_supports_nothing() {
        assert!(!has_metadata::<()>(None));
        assert!(!has_capabilities::<()>(None));
        for phase in ALL_PHASES {
            assert!(!supports_phase::<()>(None, phase));
        }
    }

    #[test]
    fn each_phase_maps_to_its_callback() {
        type Setter = fn(&mut Adapter<State>);
        let setters: [(Phase, Setter); 6] = [
            (Phase::Connection, |a| a.process_connection = Some(phase)),
            (Phase::RequestHeaders, |a| {
                a.process_request_headers = Some(phase)
            }),
            (Phase::RequestBody, |a| a.process_request_body = Some(phase)),
            (Phase::ResponseHeaders, |a| {
                a.process_response_headers = Some(phase)
            }),
            (Phase::ResponseBody, |a| {
                a.process_response_body = Some(phase)
            }),
            (Phase::Logging, |a| a.finish = Some(finish)),
        ];
        for (expected, set) in setters {
            let mut adapter = Adapter::<State>::default();
            set(&mut adapter);
            for phase in ALL_PHASES {
                assert_eq!(supports_phase(Some(&adapter), phase), phase == expected);
            }
        }
    }

    #[test]
    fn callbacks_receive_the_state() {
        let mut adapter = Adapter::new(State::default());
        adapter.process_request_headers = Some(phase);
        adapter.finish = Some(finish);
        let mut view = TransactionView {
            transaction_id: Some("tx-1"),
            request: None,
            response: None,
            intervention: intervention::none(),
        };
        let mut decision = Decision::default();
        let mut error = Error::new(ErrorCode::None);
        let headers = adapter.process_request_headers.unwrap();
        assert_eq!(
            headers(&mut adapter.userdata, &mut view, &mut decision, &mut error),
            1
        );
        let finish = adapter.finish.unwrap();
        assert_eq!(finish(&mut adapter.userdata, &mut view, &mut error), 1);
        assert_eq!(adapter.userdata.calls, 2);
    }
}
