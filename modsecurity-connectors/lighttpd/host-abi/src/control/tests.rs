use super::policy::*;

#[test]
fn content_length_excess_is_trimmed_and_eos_waits_for_append_success() {
    let p = append_plan(4, 6, false, false, false).unwrap();
    assert_eq!(
        p,
        AppendPlan {
            kind: AppendKind::Append,
            remaining: 0,
            take: 4,
            eos: true
        }
    );
    let mut seen = Vec::new();
    assert!(append_execute(
        p,
        |n| {
            seen.push(n);
            Err(Fault::Io)
        },
        || { panic!("no EOS after failed append") }
    )
    .is_err());
    assert_eq!(seen, vec![4]);
}
#[test]
fn successful_exact_content_length_sends_eos_once_after_append() {
    let p = append_plan(3, 3, false, false, false).unwrap();
    let trace = std::cell::RefCell::new(Vec::new());
    append_execute(
        p,
        |n| {
            trace.borrow_mut().push(n);
            Ok(())
        },
        || {
            trace.borrow_mut().push(99);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(*trace.borrow(), vec![3, 99]);
}
#[test]
fn small_tempfile_accumulation_restores_the_original_remaining_count() {
    assert_eq!(
        append_plan(20, 3, true, true, false).unwrap(),
        AppendPlan {
            kind: AppendKind::Accumulate,
            remaining: 20,
            take: 3,
            eos: false
        }
    );
    assert_eq!(
        append_plan(-1, 3, true, true, false).unwrap().kind,
        AppendKind::Accumulate
    );
}
#[test]
fn already_complete_content_length_discards_extra_data_without_an_eos() {
    let p = append_plan(0, 8, false, false, false).unwrap();
    assert_eq!(p.kind, AppendKind::Discard);
    assert!(!p.eos);
    append_execute(
        p,
        |_| panic!("excess must not append"),
        || panic!("not a new completion"),
    )
    .unwrap();
}
#[test]
fn real_dechunk_path_is_not_reclassified_as_plain_content_length() {
    let p = append_plan(0, 9, false, false, true).unwrap();
    assert_eq!(p.kind, AppendKind::Decode);
    assert_eq!(p.take, 9);
}
#[test]
fn request_hook_sees_the_actual_new_logical_queue_range() {
    assert_eq!(
        request_range(3, 7, 2, 7, false).unwrap(),
        Some(RequestRange {
            queue: 1,
            length: 4,
            stream: 3,
            eos: true
        })
    );
    assert_eq!(request_range(7, 7, 2, 7, true).unwrap(), None);
    assert_eq!(
        request_range(0, 0, 0, 0, false).unwrap(),
        Some(RequestRange {
            queue: 0,
            length: 0,
            stream: 0,
            eos: true
        })
    );
}
#[test]
fn consumed_or_reversed_request_range_is_not_fabricated() {
    assert_eq!(request_range(2, 4, 3, 7, false), Err(Fault::Range));
    assert_eq!(request_range(4, 3, 0, 7, false), Err(Fault::Range));
}
#[test]
fn premature_content_length_finish_wins_before_authorizer_handoff() {
    assert_eq!(
        finish_route(true, 1, false, false, true, 200),
        FinishRoute::Truncated
    );
    assert_eq!(
        finish_route(true, 0, false, false, true, 200),
        FinishRoute::Authorize
    );
}
#[test]
fn decoder_presence_and_done_are_distinct_from_unknown_length_eof() {
    assert_eq!(
        finish_route(true, -1, true, false, false, 200),
        FinishRoute::Truncated
    );
    assert_eq!(
        finish_route(true, -1, true, true, false, 200),
        FinishRoute::Close
    );
    assert_eq!(
        finish_route(true, -1, false, false, false, 200),
        FinishRoute::Close
    );
}
#[derive(Default)]
struct Prep {
    step: u32,
    calls: Vec<u32>,
    wait: bool,
}
impl PrepareHost for Prep {
    fn step(&self) -> u32 {
        self.step
    }
    fn set_step(&mut self, n: u32) {
        self.step = n
    }
    fn row_size(&self) -> usize {
        16
    }
    fn invoke(&mut self, at: u32) -> Result<Handler, Fault> {
        self.calls.push(at);
        Ok(if at == 16 && self.wait {
            Handler::Wait
        } else if at == 32 {
            Handler::Finished
        } else {
            Handler::Go
        })
    }
}
#[test]
fn prepare_resumes_at_the_same_callback_and_advances_by_row_bytes() {
    let mut p = Prep {
        wait: true,
        ..Prep::default()
    };
    assert_eq!(prepare(&mut p).unwrap(), Handler::Wait);
    assert_eq!(p.step, 16);
    p.wait = false;
    assert_eq!(prepare(&mut p).unwrap(), Handler::Finished);
    assert_eq!(p.calls, vec![0, 16, 16, 32]);
    assert_eq!(p.step, 32);
}
#[test]
fn read_budget_keeps_header_cap_and_buffer_min_backpressure() {
    assert_eq!(
        read_budget(0, 0, Ok(20000), 131072, false, true, false, false).unwrap(),
        ReadBudget::Read {
            prepare: 8192,
            clear_interest: false
        }
    );
    assert_eq!(
        read_budget(0, 65535, Ok(20000), 131072, true, false, true, true).unwrap(),
        ReadBudget::Defer {
            clear_interest: true
        }
    );
    assert_eq!(
        read_budget(128, 0, Ok(0), 131072, true, false, false, false).unwrap(),
        ReadBudget::NotReady
    );
}
#[test]
fn protocol_parse_callback_precedes_generic_eof_handling() {
    assert_eq!(after_read(true, 0, false), AfterRead::CustomParse);
    assert_eq!(after_read(false, 0, false), AfterRead::Eof);
    assert_eq!(after_read(false, 3, false), AfterRead::Headers);
    assert_eq!(after_read(false, 3, true), AfterRead::Body);
}
#[derive(Default)]
struct FailureFixture {
    outcome: Option<OwnerOutcome>,
    calls: Vec<&'static str>,
}
impl FailureHost for FailureFixture {
    fn owner_failure(&mut self, _cause: Cause) -> Result<Option<OwnerOutcome>, Fault> {
        self.calls.push("owner");
        Ok(self.outcome)
    }
    fn retain_error_response(&mut self) -> Result<(), Fault> {
        self.calls.push("retain");
        Ok(())
    }
    fn abort_transport(&mut self) -> Result<(), Fault> {
        self.calls.push("abort");
        Ok(())
    }
    fn schedule(&mut self) -> Result<(), Fault> {
        self.calls.push("schedule");
        Ok(())
    }
}
#[test]
fn void_error_retains_only_an_actual_owner_produced_error_response() {
    let mut h = FailureFixture {
        outcome: Some(OwnerOutcome::ErrorResponse),
        ..FailureFixture::default()
    };
    fail_body(&mut h, Cause::Io).unwrap();
    assert_eq!(h.calls, vec!["owner", "retain", "schedule"]);
}
#[test]
fn missing_or_committed_owner_has_real_abort_effect_not_success() {
    let mut h = FailureFixture::default();
    fail_body(&mut h, Cause::Protocol).unwrap();
    assert_eq!(h.calls, vec!["owner", "abort", "schedule"]);
    let mut h = FailureFixture {
        outcome: Some(OwnerOutcome::Abort),
        ..FailureFixture::default()
    };
    fail_body(&mut h, Cause::Hook).unwrap();
    assert_eq!(h.calls, vec!["owner", "abort", "schedule"]);
}
