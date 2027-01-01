//! Actual control policies shared by pure tests and the native ABI adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fault {
    Range,
    Io,
    Host,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Handler {
    Go,
    Finished,
    Wait,
    Error,
    Comeback,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppendKind {
    Append,
    Accumulate,
    Discard,
    Decode,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppendPlan {
    pub kind: AppendKind,
    pub remaining: i64,
    pub take: usize,
    pub eos: bool,
}
pub fn append_plan(
    remaining: i64,
    n: usize,
    accumulate: bool,
    last_tempfile: bool,
    decode: bool,
) -> Result<AppendPlan, Fault> {
    let count = i64::try_from(n).map_err(|_| Fault::Range)?;
    let mut p = AppendPlan {
        kind: AppendKind::Append,
        remaining,
        take: n,
        eos: false,
    };
    if decode {
        p.kind = AppendKind::Decode;
        return Ok(p);
    }
    if remaining > 0 {
        p.remaining = remaining - count;
        if p.remaining > 0 {
            if accumulate && last_tempfile && n < 32768 {
                p.kind = AppendKind::Accumulate;
                p.remaining = remaining;
            }
        } else {
            p.eos = true;
            p.take = n.min(remaining as usize);
            p.remaining = 0;
        }
    } else if remaining == 0 {
        p.kind = AppendKind::Discard;
        p.take = 0;
    } else if accumulate && last_tempfile && n < 32768 {
        p.kind = AppendKind::Accumulate;
    }
    Ok(p)
}
pub fn append_execute(
    p: AppendPlan,
    append: impl FnOnce(usize) -> Result<(), Fault>,
    close: impl FnOnce() -> Result<(), Fault>,
) -> Result<(), Fault> {
    match p.kind {
        AppendKind::Append => {
            append(p.take)?;
            if p.eos {
                close()?
            }
            Ok(())
        }
        AppendKind::Accumulate | AppendKind::Discard => Ok(()),
        AppendKind::Decode => Err(Fault::Host),
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RequestRange {
    pub queue: i64,
    pub length: i64,
    pub stream: i64,
    pub eos: bool,
}
pub fn request_range(
    before: i64,
    after: i64,
    out: i64,
    total: i64,
    sent: bool,
) -> Result<Option<RequestRange>, Fault> {
    if before < 0 || after < before || out < 0 {
        return Err(Fault::Range);
    }
    let eos = !sent && total >= 0 && after == total;
    if after == before && !eos {
        return Ok(None);
    }
    let queue = before
        .checked_sub(out)
        .filter(|n| *n >= 0)
        .ok_or(Fault::Range)?;
    Ok(Some(RequestRange {
        queue,
        length: after - before,
        stream: before,
        eos,
    }))
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FinishRoute {
    Truncated,
    Authorize,
    Close,
}
pub fn finish_route(
    started: bool,
    remaining: i64,
    incomplete_decoder: bool,
    decoder_done: bool,
    authorizer: bool,
    status: i32,
) -> FinishRoute {
    if started && (remaining > 0 || (incomplete_decoder && !decoder_done)) {
        FinishRoute::Truncated
    } else if authorizer && matches!(status, 0 | 200) {
        FinishRoute::Authorize
    } else {
        FinishRoute::Close
    }
}
pub trait PrepareHost {
    fn step(&self) -> u32;
    fn set_step(&mut self, n: u32);
    fn row_size(&self) -> usize;
    fn invoke(&mut self, relative: u32) -> Result<Handler, Fault>;
}
pub fn prepare(host: &mut impl PrepareHost) -> Result<Handler, Fault> {
    let size = u32::try_from(host.row_size())
        .ok()
        .filter(|n| *n > 0)
        .ok_or(Fault::Range)?;
    let mut relative = host.step();
    loop {
        let result = host.invoke(relative)?;
        if result != Handler::Go {
            return Ok(result);
        }
        host.set_step(host.step().checked_add(size).ok_or(Fault::Range)?);
        relative = relative.checked_add(size).ok_or(Fault::Range)?;
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadBudget {
    Read {
        prepare: usize,
        clear_interest: bool,
    },
    Defer {
        clear_interest: bool,
    },
    NotReady,
}
#[allow(clippy::too_many_arguments)]
pub fn read_budget(
    avail: usize,
    queued: i64,
    fionread: Result<u32, ()>,
    max: u32,
    started: bool,
    writable: bool,
    bufmin: bool,
    read_event_or_poll: bool,
) -> Result<ReadBudget, Fault> {
    read_budget_with_length(
        avail,
        0,
        queued,
        fionread,
        max,
        started,
        writable,
        bufmin,
        read_event_or_poll,
    )
}
#[allow(clippy::too_many_arguments)]
pub fn read_budget_with_length(
    avail: usize,
    buffer_len: u32,
    queued: i64,
    fionread: Result<u32, ()>,
    max: u32,
    started: bool,
    writable: bool,
    bufmin: bool,
    read_event_or_poll: bool,
) -> Result<ReadBudget, Fault> {
    if queued < 0 || max == 0 {
        return Err(Fault::Range);
    }
    let mut toread = match fionread {
        Ok(mut n) => {
            if avail < n as usize {
                if n.checked_add(buffer_len).ok_or(Fault::Range)? < 4096 {
                    n = 4095 - buffer_len
                } else if n > max {
                    n = max
                }
                if n > 8192 && !started {
                    n = 8192
                }
            } else if n == 0 {
                if !read_event_or_poll {
                    return Ok(ReadBudget::NotReady);
                }
                if avail == 0 {
                    n = 1024
                }
            }
            n as usize
        }
        Err(()) => {
            if avail < 1024 {
                4095 - avail
            } else {
                0
            }
        }
    };
    let mut clear = false;
    if bufmin && queued.checked_add(toread as i64).ok_or(Fault::Range)? > 65536 - 4096 {
        clear = !writable;
        if queued >= 65536 - 1 {
            return Ok(ReadBudget::Defer {
                clear_interest: clear,
            });
        }
        toread = 65536 - 1 - queued as usize;
    }
    let prepare = if avail < toread {
        if toread < (max as usize) && avail != 0 {
            avail - 1 + toread
        } else {
            toread
        }
    } else {
        0
    };
    Ok(ReadBudget::Read {
        prepare,
        clear_interest: clear,
    })
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AfterRead {
    CustomParse,
    Eof,
    Headers,
    Body,
}
pub fn after_read(custom: bool, n: usize, started: bool) -> AfterRead {
    if custom {
        AfterRead::CustomParse
    } else if n == 0 {
        AfterRead::Eof
    } else if !started {
        AfterRead::Headers
    } else {
        AfterRead::Body
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(i32)]
pub enum Cause {
    Hook = 1,
    Io = 2,
    Range = 3,
    Panic = 4,
    Protocol = 5,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OwnerOutcome {
    ErrorResponse,
    Abort,
}
pub trait FailureHost {
    fn owner_failure(&mut self, cause: Cause) -> Result<Option<OwnerOutcome>, Fault>;
    fn retain_error_response(&mut self) -> Result<(), Fault>;
    fn abort_transport(&mut self) -> Result<(), Fault>;
    fn schedule(&mut self) -> Result<(), Fault>;
}
pub fn fail_body(host: &mut impl FailureHost, cause: Cause) -> Result<(), Fault> {
    match host.owner_failure(cause) {
        Ok(Some(OwnerOutcome::ErrorResponse)) => {
            if host.retain_error_response().is_err() {
                host.abort_transport()?
            }
        }
        _ => host.abort_transport()?,
    }
    host.schedule()
}
