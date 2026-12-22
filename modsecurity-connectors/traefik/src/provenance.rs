// SPDX-License-Identifier: Apache-2.0
//! Owner-driven MTP1 private reservations, matching traefik_provenance.c.
//! poll performs bounded nonblocking work; the outer service scheduler must
//! call it regularly alongside HTTP/MRC1 work. Native registry confirmation
//! stays on that same owner thread. This is not a service/CLI by itself.

use super::provenance_wire::{self as wire, SecretFrame};
use modsecurity_core::{
    error::{Error, ErrorCode},
    limits::MAX_HEADER_COUNT,
    memory, os,
    request::Request,
    runtime::{
        connector_runtime::{CompanionRegistry, ResponseHandle, RuntimeOps},
        http_authorization_service::{Attestation, TrustedBinding},
        private_unix::PrivateListener,
    },
    transaction_contract::clock_now_ms,
};
use std::{
    cell::RefCell,
    io::{ErrorKind, Read},
    marker::PhantomData,
    os::fd::AsFd,
    os::unix::net::UnixStream,
    path::Path,
    rc::Rc,
};
use subtle::ConstantTimeEq;

/// HTTP selector for a private reservation; removed before native P1.
pub const TOKEN_HEADER: &str = "X-Msconnector-Trusted-Reservation";
const CAPACITY: usize = 128;
const TTL_MS: u64 = 5_000;
const IO_MS: u64 = 1_000;
const SOURCE: &str = "traefik_provenance";

fn failure(code: ErrorCode, message: &'static str) -> Error {
    Error::with(code, message, SOURCE)
}
fn now_ms() -> Result<u64, Error> {
    let now = clock_now_ms();
    if now == 0 {
        Err(failure(
            ErrorCode::Timeout,
            "private provenance clock is unavailable",
        ))
    } else {
        Ok(now)
    }
}
fn deadline(now: u64, budget: u64) -> Result<u64, Error> {
    now.checked_add(budget)
        .ok_or_else(|| failure(ErrorCode::Timeout, "private provenance deadline is invalid"))
}

struct Reply {
    status: u16,
    handle: Option<ResponseHandle>,
}
enum OutputKind {
    Token,
    Completion,
}
struct Output {
    frame: SecretFrame,
    offset: usize,
    kind: OutputKind,
}
enum Stage {
    Receiving,
    Sending(Box<Output>),
    Reserved,
    Claimed,
    Completed(Reply),
    ReceivingQuery(Reply),
    Queried,
    Invalid,
}
struct Slot {
    stream: UnixStream,
    token: [u8; 64],
    metadata: Option<Attestation>,
    stage: Stage,
    expires: u64,
    io_deadline: u64,
    input: [u8; wire::MAX_FRAME],
    used: usize,
    needed: usize,
}
impl Drop for Slot {
    fn drop(&mut self) {
        memory::secure_zero(&mut self.token);
        memory::secure_zero(&mut self.input);
    }
}
impl Slot {
    fn new(stream: UnixStream, now: u64) -> Result<Self, Error> {
        Ok(Self {
            stream,
            token: [0; 64],
            metadata: None,
            stage: Stage::Receiving,
            expires: deadline(now, IO_MS)?,
            io_deadline: deadline(now, IO_MS)?,
            input: [0; wire::MAX_FRAME],
            used: 0,
            needed: wire::HEADER_SIZE,
        })
    }
    fn idle(&self) -> bool {
        matches!(
            os::socket_readiness(self.stream.as_fd()),
            Ok(os::SocketReadiness::Idle)
        )
    }
    fn clear_input(&mut self, needed: usize) {
        memory::secure_zero(&mut self.input);
        self.used = 0;
        self.needed = needed;
    }
    fn fill(&mut self) -> Result<bool, Error> {
        if self.used == self.needed {
            return Ok(true);
        }
        match self.stream.read(&mut self.input[self.used..self.needed]) {
            Ok(0) => Err(failure(ErrorCode::Io, "private provenance peer closed")),
            Ok(size) => {
                self.used += size;
                Ok(self.used == self.needed)
            }
            Err(error)
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) =>
            {
                Ok(false)
            }
            Err(_) => Err(failure(ErrorCode::Io, "private provenance read failed")),
        }
    }
    fn random_token(&mut self) -> Result<(), Error> {
        let mut random = [0; 32];
        let result = os::fill_random(&mut random);
        if result.is_ok() {
            const HEX: &[u8; 16] = b"0123456789abcdef";
            for (index, byte) in random.iter().copied().enumerate() {
                self.token[index * 2] = HEX[usize::from(byte >> 4)];
                self.token[index * 2 + 1] = HEX[usize::from(byte & 15)];
            }
        }
        memory::secure_zero(&mut random);
        result.map_err(|_| {
            failure(
                ErrorCode::RuntimeUnavailable,
                "private provenance random source failed",
            )
        })
    }
    fn advance<O: RuntimeOps>(
        &mut self,
        now: u64,
        registry: &CompanionRegistry<'_, O>,
    ) -> Result<bool, Error> {
        if now >= self.expires {
            return Err(failure(
                ErrorCode::Timeout,
                "private provenance reservation expired",
            ));
        }
        let stage = std::mem::replace(&mut self.stage, Stage::Invalid);
        self.stage = match stage {
            Stage::Receiving => {
                if now >= self.io_deadline {
                    return Err(failure(
                        ErrorCode::Timeout,
                        "private provenance input expired",
                    ));
                }
                if !self.fill()? {
                    self.stage = Stage::Receiving;
                    return Ok(false);
                }
                if self.needed == wire::HEADER_SIZE {
                    self.needed =
                        wire::reservation_frame_size(&self.input[..self.used]).map_err(|_| {
                            failure(
                                ErrorCode::Protocol,
                                "private provenance reservation header is invalid",
                            )
                        })?;
                    Stage::Receiving
                } else {
                    let metadata =
                        wire::decode_reservation(&self.input[..self.used]).map_err(|_| {
                            failure(
                                ErrorCode::Protocol,
                                "private provenance reservation is invalid",
                            )
                        })?;
                    self.metadata = Some(Attestation {
                        run_id: metadata.run_id.to_owned().into(),
                        transport_case_id: metadata.transport_case_id.to_owned().into(),
                        connection_id: metadata.connection_id.to_owned().into(),
                        connection_reused: false,
                    });
                    self.clear_input(wire::HEADER_SIZE);
                    self.random_token()?;
                    self.expires = deadline(now, TTL_MS)?;
                    self.io_deadline = deadline(now, IO_MS)?;
                    let frame = wire::encode_reservation_result(&self.token).map_err(|_| {
                        failure(
                            ErrorCode::Internal,
                            "private provenance result cannot be encoded",
                        )
                    })?;
                    Stage::Sending(Box::new(Output {
                        frame,
                        offset: 0,
                        kind: OutputKind::Token,
                    }))
                }
            }
            Stage::Sending(mut output) => {
                if now >= self.io_deadline {
                    return Err(failure(
                        ErrorCode::Timeout,
                        "private provenance output expired",
                    ));
                }
                let bytes = &output.frame.as_bytes()[output.offset..];
                match os::send_no_signal(self.stream.as_fd(), bytes) {
                    Ok(0) => {
                        return Err(failure(
                            ErrorCode::Io,
                            "private provenance output peer closed",
                        ))
                    }
                    Ok(size) => output.offset += size,
                    Err(error)
                        if matches!(
                            error.kind(),
                            ErrorKind::WouldBlock | ErrorKind::Interrupted
                        ) => {}
                    Err(_) => {
                        return Err(failure(ErrorCode::Io, "private provenance output failed"))
                    }
                }
                if output.offset == output.frame.as_bytes().len() {
                    match output.kind {
                        OutputKind::Token => Stage::Reserved,
                        OutputKind::Completion => Stage::Queried,
                    }
                } else {
                    Stage::Sending(output)
                }
            }
            Stage::Completed(reply) => {
                match os::socket_readiness(self.stream.as_fd()) {
                    Ok(os::SocketReadiness::Idle) => {
                        self.stage = Stage::Completed(reply);
                        return Ok(false);
                    }
                    Ok(os::SocketReadiness::Data) => {}
                    _ => {
                        return Err(failure(
                            ErrorCode::Io,
                            "private provenance session is unavailable",
                        ))
                    }
                }
                self.clear_input(wire::HEADER_SIZE);
                self.io_deadline = deadline(now, IO_MS)?;
                Stage::ReceivingQuery(reply)
            }
            Stage::ReceivingQuery(reply) => {
                if now >= self.io_deadline {
                    return Err(failure(
                        ErrorCode::Timeout,
                        "private provenance query expired",
                    ));
                }
                if !self.fill()? {
                    self.stage = Stage::ReceivingQuery(reply);
                    return Ok(false);
                }
                wire::decode_query(&self.input[..self.used]).map_err(|_| {
                    failure(ErrorCode::Protocol, "private provenance query is invalid")
                })?;
                if let Some(handle) = &reply.handle {
                    if !(200..300).contains(&reply.status) {
                        return Err(failure(
                            ErrorCode::HostApiFailure,
                            "private provenance reply is not successful",
                        ));
                    }
                    registry.confirm_preclaim(handle)?;
                }
                let handle = reply
                    .handle
                    .as_ref()
                    .map(|value| value.as_str().as_bytes().try_into())
                    .transpose()
                    .map_err(|_| {
                        failure(
                            ErrorCode::Internal,
                            "private provenance reply handle is invalid",
                        )
                    })?;
                let frame = wire::encode_completion(&wire::Completion {
                    status: reply.status,
                    handle,
                })
                .map_err(|_| {
                    failure(
                        ErrorCode::Internal,
                        "private provenance completion cannot be encoded",
                    )
                })?;
                self.clear_input(wire::HEADER_SIZE);
                self.io_deadline = deadline(now, IO_MS)?;
                Stage::Sending(Box::new(Output {
                    frame,
                    offset: 0,
                    kind: OutputKind::Completion,
                }))
            }
            Stage::Reserved | Stage::Claimed | Stage::Queried => {
                if !self.idle() {
                    return Err(failure(
                        ErrorCode::HostApiFailure,
                        "private provenance session is not idle",
                    ));
                }
                self.stage = stage;
                return Ok(false);
            }
            Stage::Invalid => {
                return Err(failure(
                    ErrorCode::Internal,
                    "private provenance state is invalid",
                ))
            }
        };
        Ok(true)
    }
}

/// Payload-free progress from one bounded nonblocking controller poll.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress {
    /// Connections admitted in this poll (at most one).
    pub accepted: usize,
    /// Sessions making protocol progress.
    pub advanced: usize,
    /// Sessions expired, closed or refused.
    pub closed: usize,
    /// All active reservations, including completed/query states.
    pub occupied: usize,
}

/// A private one-time binding driven on the native registry's owner thread.
/// No listener thread is created; the outer scheduler must poll regularly.
/// Native confirmation is always performed through the supplied actual registry.
pub struct Provenance<'s, 'r, O: RuntimeOps> {
    listener: PrivateListener,
    registry: &'s CompanionRegistry<'r, O>,
    slots: RefCell<Vec<Option<Slot>>>,
    _owner: PhantomData<Rc<()>>,
}
impl<'s, 'r, O: RuntimeOps> Provenance<'s, 'r, O> {
    /// Bind an unused canonical private path for this local UID/GID.
    ///
    /// # Errors
    /// Private path, listener setup or monotonic clock validation failed.
    pub fn bind(registry: &'s CompanionRegistry<'r, O>, path: &Path) -> Result<Self, Error> {
        now_ms()?;
        let listener = PrivateListener::bind(path, CAPACITY as i32).map_err(|_| {
            failure(
                ErrorCode::HostApiFailure,
                "private provenance listener setup failed",
            )
        })?;
        Ok(Self {
            listener,
            registry,
            slots: RefCell::new((0..CAPACITY).map(|_| None).collect()),
            _owner: PhantomData,
        })
    }
    /// Drive at most one accept and one bounded operation per active session.
    /// Protocol/session failures close only their own reservation.
    ///
    /// # Errors
    /// Clock, listener or reentrant controller access failed.
    pub fn poll(&self) -> Result<Progress, Error> {
        let now = now_ms()?;
        let mut slots = self.slots.try_borrow_mut().map_err(|_| {
            failure(
                ErrorCode::HostApiFailure,
                "private provenance controller is busy",
            )
        })?;
        let mut progress = Progress::default();
        for item in slots.iter_mut() {
            if let Some(slot) = item.as_mut() {
                match slot.advance(now, self.registry) {
                    Ok(true) => progress.advanced += 1,
                    Ok(false) => {}
                    Err(_) => {
                        *item = None;
                        progress.closed += 1;
                    }
                }
            }
        }
        if let Some(stream) = self
            .listener
            .accept()
            .map_err(|_| failure(ErrorCode::Io, "private provenance accept failed"))?
        {
            if let Some(item) = slots.iter_mut().find(|item| item.is_none()) {
                *item = Some(Slot::new(stream, now)?);
                progress.accepted = 1;
            } else {
                progress.closed += 1;
            }
        }
        progress.occupied = slots.iter().flatten().count();
        Ok(progress)
    }
    /// Stop new admission and close every private control session.
    /// The external owner separately drains/shuts down its native registry.
    ///
    /// # Errors
    /// Socket cleanup identity changed or unlink failed. Sessions still close.
    pub fn stop(&mut self) -> Result<(), Error> {
        self.slots.get_mut().clear();
        self.listener
            .stop()
            .map_err(|_| failure(ErrorCode::Io, "private provenance listener cleanup failed"))
    }
    fn header<'a>(request: &Request<'a>) -> Result<&'a [u8], Error> {
        if request.headers.len() > MAX_HEADER_COUNT {
            return Err(failure(
                ErrorCode::HostApiFailure,
                "trusted private reservation required",
            ));
        }
        let mut selected = None;
        for header in request.headers {
            if header.name.eq_ignore_ascii_case(TOKEN_HEADER.as_bytes()) {
                if selected.is_some() {
                    return Err(failure(
                        ErrorCode::HostApiFailure,
                        "trusted private reservation required",
                    ));
                }
                selected = Some(header.value);
            }
        }
        selected
            .flatten()
            .filter(|value| value.len() == 64)
            .ok_or_else(|| {
                failure(
                    ErrorCode::HostApiFailure,
                    "trusted private reservation required",
                )
            })
    }
}
impl<O: RuntimeOps> TrustedBinding for Provenance<'_, '_, O> {
    fn token_header(&self) -> &'static str {
        TOKEN_HEADER
    }
    fn claim(&self, request: &Request<'_>) -> Result<Attestation, Error> {
        let token = Self::header(request)?;
        let now = now_ms()?;
        let mut slots = self.slots.try_borrow_mut().map_err(|_| {
            failure(
                ErrorCode::HostApiFailure,
                "private provenance controller is busy",
            )
        })?;
        for item in slots.iter_mut() {
            let Some(slot) = item.as_mut() else { continue };
            if slot.expires <= now {
                *item = None;
                continue;
            }
            if !matches!(slot.stage, Stage::Reserved) || !bool::from(slot.token[..].ct_eq(token)) {
                continue;
            }
            if !slot.idle() {
                *item = None;
                break;
            }
            let metadata = slot.metadata.take().ok_or_else(|| {
                failure(
                    ErrorCode::HostApiFailure,
                    "trusted private reservation required",
                )
            })?;
            slot.stage = Stage::Claimed;
            return Ok(metadata);
        }
        Err(failure(
            ErrorCode::HostApiFailure,
            "trusted private reservation required",
        ))
    }
    fn complete(
        &self,
        request: &Request<'_>,
        status: i32,
        response_handle: Option<&str>,
    ) -> Result<(), Error> {
        let token = Self::header(request)?;
        if !(100..=599).contains(&status) {
            return Err(failure(
                ErrorCode::HostApiFailure,
                "trusted private reply binding failed",
            ));
        }
        let status = u16::try_from(status).map_err(|_| {
            failure(
                ErrorCode::HostApiFailure,
                "trusted private reply binding failed",
            )
        })?;
        let handle = response_handle
            .map(ResponseHandle::try_from)
            .transpose()
            .map_err(|_| {
                failure(
                    ErrorCode::HostApiFailure,
                    "trusted private reply binding failed",
                )
            })?;
        let now = now_ms()?;
        let mut slots = self.slots.try_borrow_mut().map_err(|_| {
            failure(
                ErrorCode::HostApiFailure,
                "private provenance controller is busy",
            )
        })?;
        for item in slots.iter_mut() {
            let Some(slot) = item.as_mut() else { continue };
            if slot.expires <= now {
                *item = None;
                continue;
            }
            if !matches!(slot.stage, Stage::Claimed) || !bool::from(slot.token[..].ct_eq(token)) {
                continue;
            }
            if !slot.idle() {
                *item = None;
                break;
            }
            slot.stage = Stage::Completed(Reply { status, handle });
            return Ok(());
        }
        Err(failure(
            ErrorCode::HostApiFailure,
            "trusted private reply binding failed",
        ))
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests;
