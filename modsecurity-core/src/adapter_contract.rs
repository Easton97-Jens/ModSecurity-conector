// SPDX-License-Identifier: Apache-2.0
//! Port of `common/src/adapter_contract.c` and
//! `common/include/msconnector/adapter_contract.h`.
//!
//! Checks that an [`Adapter`] is usable: both descriptive callbacks exist,
//! their answers are complete, and every phase the capabilities declare has
//! its callback.
//!
//! Mapping decisions:
//! - C writes the outcome into a nullable result pointer and also returns
//!   it; [`validate`] returns a [`ContractResult`] instead. Every C path
//!   overwrites the result, so a fresh value is equivalent.
//! - `ok` is a `bool`: C only ever stores `0` or `1`.
//! - "Non-empty" for the capabilities' connector name follows C (the first
//!   byte is not NUL), as in [`crate::adapter_metadata`].

use crate::adapter::Adapter;
use crate::adapter_metadata;
use crate::capabilities::{self, Capabilities, CapabilityFlag};

/// `msconnector_adapter_contract_result`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContractResult {
    /// The contract holds.
    pub ok: bool,
    /// Why it does not hold, or `"adapter contract ok"`.
    pub message: &'static str,
}

impl ContractResult {
    const fn new(ok: bool, message: &'static str) -> Self {
        Self { ok, message }
    }
}

impl Default for ContractResult {
    /// `msconnector_adapter_contract_result_init`: not ok, `"not checked"`.
    fn default() -> Self {
        Self::new(false, "not checked")
    }
}

/// `validate_phase_callbacks`: each declared phase capability needs its
/// callback. The first missing one is reported, in C order.
fn validate_phase_callbacks<U>(
    adapter: &Adapter<U>,
    capabilities: &Capabilities<'_>,
) -> Option<ContractResult> {
    let has = |flag| capabilities::has(Some(capabilities), flag);
    let missing = |message| Some(ContractResult::new(false, message));
    if has(CapabilityFlag::ConnectionMetadata) && adapter.process_connection.is_none() {
        return missing("connection capability requires process_connection");
    }
    if has(CapabilityFlag::RequestHeaders) && adapter.process_request_headers.is_none() {
        return missing("request headers capability requires process_request_headers");
    }
    if (has(CapabilityFlag::RequestBodyBuffered) || has(CapabilityFlag::RequestBodyStreaming))
        && adapter.process_request_body.is_none()
    {
        return missing("request body capability requires process_request_body");
    }
    if has(CapabilityFlag::ResponseHeaders) && adapter.process_response_headers.is_none() {
        return missing("response headers capability requires process_response_headers");
    }
    if (has(CapabilityFlag::ResponseBodyBuffered) || has(CapabilityFlag::ResponseBodyStreaming))
        && adapter.process_response_body.is_none()
    {
        return missing("response body capability requires process_response_body");
    }
    None
}

/// `msconnector_adapter_contract_validate`: the adapter is present, has
/// both descriptive callbacks, its metadata is complete
/// ([`adapter_metadata::is_complete`]), its capabilities name the connector,
/// and every declared phase capability has its callback.
///
/// Calls `metadata` and then `capabilities` once each, as C does, before
/// checking either answer.
#[must_use]
pub fn validate<U>(adapter: Option<&Adapter<U>>) -> ContractResult {
    let fail = |message| ContractResult::new(false, message);
    let Some(adapter) = adapter else {
        return fail("adapter is required");
    };
    let Some(metadata) = adapter.metadata else {
        return fail("metadata callback is required");
    };
    let Some(capabilities) = adapter.capabilities else {
        return fail("capabilities callback is required");
    };
    let metadata = metadata(&adapter.userdata);
    let capabilities = capabilities(&adapter.userdata);
    if !adapter_metadata::is_complete(metadata) {
        return fail("metadata is incomplete");
    }
    let Some(capabilities) = capabilities
        .filter(|capabilities| adapter_metadata::is_nonempty(capabilities.connector_name))
    else {
        return fail("capabilities are incomplete");
    };
    if let Some(result) = validate_phase_callbacks(adapter, capabilities) {
        return result;
    }
    ContractResult::new(true, "adapter contract ok")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::{PhaseFn, TransactionView};
    use crate::adapter_metadata::AdapterMetadata;
    use crate::capabilities::CapabilityFlags;
    use crate::decision::Decision;
    use crate::error::Error;

    /// The Framework helper test's fake adapter state.
    #[derive(Default)]
    struct Fake {
        metadata: AdapterMetadata<'static>,
        capabilities: Capabilities<'static>,
        no_metadata: bool,
        no_capabilities: bool,
    }

    fn fake_metadata(fake: &Fake) -> Option<&AdapterMetadata<'_>> {
        (!fake.no_metadata).then_some(&fake.metadata)
    }

    fn fake_capabilities(fake: &Fake) -> Option<&Capabilities<'_>> {
        (!fake.no_capabilities).then_some(&fake.capabilities)
    }

    fn fake_phase(
        _: &mut Fake,
        _: &mut TransactionView<'_>,
        decision: &mut Decision<'_>,
        _: &mut Error,
    ) -> i32 {
        *decision = Decision::new();
        1
    }

    fn complete(flags: CapabilityFlags) -> Adapter<Fake> {
        let mut adapter = Adapter::new(Fake {
            metadata: AdapterMetadata {
                connector_name: Some("common"),
                server_family: Some("none"),
                source_kind: Some("scaffold"),
                imported_path: Some("common"),
                build_status: Some("static"),
                runtime_status: Some("not_integrated"),
                verification_status: Some("smoke"),
                ..AdapterMetadata::default()
            },
            capabilities: Capabilities {
                flags,
                connector_name: Some("common"),
                connector_version: Some("0"),
                server_family: Some("none"),
                notes: Some("common only"),
            },
            ..Fake::default()
        });
        adapter.metadata = Some(fake_metadata);
        adapter.capabilities = Some(fake_capabilities);
        adapter
    }

    fn message(adapter: &Adapter<Fake>) -> &'static str {
        let result = validate(Some(adapter));
        assert_eq!(result.ok, result.message == "adapter contract ok");
        result.message
    }

    #[test]
    fn init_is_not_checked() {
        assert_eq!(
            ContractResult::default(),
            ContractResult {
                ok: false,
                message: "not checked"
            }
        );
    }

    /// Mirrors the Framework helper test sequence.
    #[test]
    fn framework_helper_sequence() {
        let mut adapter = complete(CapabilityFlag::RequestHeaders as u64);
        adapter.process_request_headers = Some(fake_phase);
        assert!(validate(Some(&adapter)).ok);
        adapter.process_request_headers = None;
        assert!(!validate(Some(&adapter)).ok);
        adapter.userdata.capabilities.flags = CapabilityFlag::ResponseBodyBuffered as u64;
        assert!(!validate(Some(&adapter)).ok);
        adapter.process_response_body = Some(fake_phase);
        assert!(validate(Some(&adapter)).ok);
        adapter.userdata.capabilities.flags = CapabilityFlag::CustomTransactionId as u64;
        adapter.process_response_body = None;
        assert!(validate(Some(&adapter)).ok);
    }

    #[test]
    fn structural_failures_in_c_order() {
        assert_eq!(validate::<Fake>(None).message, "adapter is required");
        let mut adapter = complete(0);
        adapter.metadata = None;
        adapter.capabilities = None;
        assert_eq!(message(&adapter), "metadata callback is required");
        adapter.metadata = Some(fake_metadata);
        assert_eq!(message(&adapter), "capabilities callback is required");
        adapter.capabilities = Some(fake_capabilities);
        assert_eq!(message(&adapter), "adapter contract ok");
    }

    #[test]
    fn incomplete_answers() {
        let mut adapter = complete(0);
        adapter.userdata.no_metadata = true;
        adapter.userdata.no_capabilities = true;
        assert_eq!(message(&adapter), "metadata is incomplete");
        adapter.userdata.no_metadata = false;
        assert_eq!(message(&adapter), "capabilities are incomplete");
        adapter.userdata.no_capabilities = false;
        for name in [None, Some(""), Some("\0common")] {
            adapter.userdata.capabilities.connector_name = name;
            assert_eq!(message(&adapter), "capabilities are incomplete", "{name:?}");
        }
        adapter.userdata.capabilities.connector_name = Some("c");
        adapter.userdata.metadata.verification_status = Some("");
        assert_eq!(message(&adapter), "metadata is incomplete");
    }

    #[test]
    fn each_capability_needs_its_callback() {
        type Setter = fn(&mut Adapter<Fake>, Option<PhaseFn<Fake>>);
        let cases: [(CapabilityFlag, Setter, &str); 7] = [
            (
                CapabilityFlag::ConnectionMetadata,
                |a, f| a.process_connection = f,
                "connection capability requires process_connection",
            ),
            (
                CapabilityFlag::RequestHeaders,
                |a, f| a.process_request_headers = f,
                "request headers capability requires process_request_headers",
            ),
            (
                CapabilityFlag::RequestBodyBuffered,
                |a, f| a.process_request_body = f,
                "request body capability requires process_request_body",
            ),
            (
                CapabilityFlag::RequestBodyStreaming,
                |a, f| a.process_request_body = f,
                "request body capability requires process_request_body",
            ),
            (
                CapabilityFlag::ResponseHeaders,
                |a, f| a.process_response_headers = f,
                "response headers capability requires process_response_headers",
            ),
            (
                CapabilityFlag::ResponseBodyBuffered,
                |a, f| a.process_response_body = f,
                "response body capability requires process_response_body",
            ),
            (
                CapabilityFlag::ResponseBodyStreaming,
                |a, f| a.process_response_body = f,
                "response body capability requires process_response_body",
            ),
        ];
        for (flag, set, expected) in cases {
            let mut adapter = complete(flag as u64);
            assert_eq!(message(&adapter), expected);
            set(&mut adapter, Some(fake_phase));
            assert_eq!(message(&adapter), "adapter contract ok");
        }
    }

    #[test]
    fn first_missing_callback_wins() {
        let all = [
            CapabilityFlag::ConnectionMetadata,
            CapabilityFlag::RequestHeaders,
            CapabilityFlag::RequestBodyStreaming,
            CapabilityFlag::ResponseHeaders,
            CapabilityFlag::ResponseBodyBuffered,
        ]
        .iter()
        .fold(0, |flags, &flag| capabilities::add(flags, flag));
        let mut adapter = complete(all);
        assert_eq!(
            message(&adapter),
            "connection capability requires process_connection"
        );
        adapter.process_connection = Some(fake_phase);
        assert_eq!(
            message(&adapter),
            "request headers capability requires process_request_headers"
        );
        adapter.process_request_headers = Some(fake_phase);
        adapter.process_request_body = Some(fake_phase);
        assert_eq!(
            message(&adapter),
            "response headers capability requires process_response_headers"
        );
    }

    /// C checks only the phase flags; a phase-4 capability without the
    /// response body callback passes (as in C).
    #[test]
    fn non_phase_flags_need_no_callback() {
        for flag in [
            CapabilityFlag::Phase4HardAbort,
            CapabilityFlag::Phase4RuleEvaluation,
            CapabilityFlag::LateInterventionAbort,
            CapabilityFlag::AuditLogArtifacts,
        ] {
            assert_eq!(
                message(&complete(flag as u64)),
                "adapter contract ok",
                "{flag:?}"
            );
        }
    }
}
