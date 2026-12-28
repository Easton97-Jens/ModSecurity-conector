// SPDX-License-Identifier: Apache-2.0
//! Raw UDS transport for the existing MSE1 Read+Write API.
//!
//! The three socket imports are WasmEdgeV2 extensions provided by the selected
//! Traefik WASI host, not WASI Preview1 socket creation. This ABI leaf follows
//! the already exercised SDK fixture's repr(C) address and option contracts.
//! All remaining modules deny unsafe code. No HTTP bridge or native engine is
//! linked into this guest, and one owned FD spans both callbacks.
use crate::{budget::ExchangeBudget, config::valid_unix_path};
use std::io::{self, Read, Write};

#[repr(C)]
struct Address {
    bytes: *const u8,
    length: u32,
}

#[link(wasm_import_module = "wasi_snapshot_preview1")]
unsafe extern "C" {
    fn sock_open(family: i32, kind: i32, fd: *mut u32) -> u16;
    fn sock_connect(fd: u32, address: *const Address, port: u32) -> u16;
    fn sock_getsockopt(fd: u32, level: i32, option: i32, value: *mut i32, length: u32) -> u16;
}

fn failure(value: wasi::Errno) -> io::Error {
    io::Error::from_raw_os_error(i32::from(value.raw()))
}
fn errno(value: u16) -> io::Result<()> {
    if value == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(i32::from(value)))
    }
}
fn now() -> io::Result<u64> {
    // SAFETY: scalar monotonic clock parameters; the generated binding owns its
    // valid output pointer and returns the timestamp synchronously.
    unsafe { wasi::clock_time_get(wasi::CLOCKID_MONOTONIC, 1) }.map_err(failure)
}

pub(crate) struct Stream {
    fd: wasi::Fd,
    budget: ExchangeBudget,
}

impl Stream {
    pub(crate) fn connect(path: &str) -> io::Result<Self> {
        if !valid_unix_path(path) {
            return Err(io::Error::from(io::ErrorKind::InvalidInput));
        }
        let budget = ExchangeBudget::new(now()?)?;
        let mut bytes = [0; 128];
        // WasmEdgeV2 family3=Unix; address length128 includes the family prefix.
        bytes[..2].copy_from_slice(&3_u16.to_le_bytes());
        bytes[2..2 + path.len()].copy_from_slice(path.as_bytes());
        let mut fd = 0;
        // SAFETY: one exclusive wasm32 out-pointer remains valid for the import.
        errno(unsafe { sock_open(3, 2, &mut fd) })?;
        let stream = Self { fd, budget };
        // SAFETY: stream exclusively owns the descriptor created above.
        unsafe { wasi::fd_fdstat_set_flags(fd, wasi::FDFLAGS_NONBLOCK) }.map_err(failure)?;
        let address = Address {
            bytes: bytes.as_ptr(),
            length: 128,
        };
        // SAFETY: repr(C) descriptor and all128 referenced bytes remain live for
        // this synchronous import; Unix sockets have no remote TCP port.
        let result = unsafe { sock_connect(fd, &address, 0) };
        if result != wasi::ERRNO_INPROGRESS.raw() {
            errno(result)?;
        }
        stream.wait(wasi::EVENTTYPE_FD_WRITE)?;
        let mut error = 0;
        // SAFETY: owned FD and an exclusive four-byte output buffer, matching
        // the selected host's level0/option2 socket-error ABI.
        errno(unsafe { sock_getsockopt(fd, 0, 2, &mut error, 4) })?;
        if error != 0 {
            return Err(io::Error::from_raw_os_error(error));
        }
        Ok(stream)
    }

    fn wait(&self, event: wasi::Eventtype) -> io::Result<()> {
        self.budget.check(now()?)?;
        let descriptor = wasi::SubscriptionFdReadwrite {
            file_descriptor: self.fd,
        };
        let descriptor_subscription = if event == wasi::EVENTTYPE_FD_READ {
            wasi::SubscriptionUU {
                fd_read: descriptor,
            }
        } else {
            wasi::SubscriptionUU {
                fd_write: descriptor,
            }
        };
        let subscriptions = [
            wasi::Subscription {
                userdata: 0,
                u: wasi::SubscriptionU {
                    tag: wasi::EVENTTYPE_CLOCK.raw(),
                    u: wasi::SubscriptionUU {
                        clock: wasi::SubscriptionClock {
                            id: wasi::CLOCKID_MONOTONIC,
                            timeout: self.budget.deadline(),
                            precision: 1,
                            flags: wasi::SUBCLOCKFLAGS_SUBSCRIPTION_CLOCK_ABSTIME,
                        },
                    },
                },
            },
            wasi::Subscription {
                userdata: 1,
                u: wasi::SubscriptionU {
                    tag: event.raw(),
                    u: descriptor_subscription,
                },
            },
        ];
        let blank = wasi::Event {
            userdata: 0,
            error: wasi::ERRNO_SUCCESS,
            type_: wasi::EVENTTYPE_CLOCK,
            fd_readwrite: wasi::EventFdReadwrite {
                nbytes: 0,
                flags: 0,
            },
        };
        let mut events = [blank; 2];
        // SAFETY: both tagged input unions match their discriminants; two live
        // initialized inputs and two disjoint output slots cover the call.
        let count = unsafe { wasi::poll_oneoff(subscriptions.as_ptr(), events.as_mut_ptr(), 2) }
            .map_err(failure)?;
        if count == 0 || count > 2 {
            return Err(io::Error::other("invalid poll event count"));
        }
        if events[..count].iter().any(|entry| entry.userdata == 0) {
            return Err(io::Error::from(io::ErrorKind::TimedOut));
        }
        if !events[..count].iter().all(|entry| {
            entry.userdata == 1 && entry.error == wasi::ERRNO_SUCCESS && entry.type_ == event
        }) {
            return Err(io::Error::other("socket readiness failed"));
        }
        self.budget.check(now()?)
    }
}

impl Read for Stream {
    fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        loop {
            self.wait(wasi::EVENTTYPE_FD_READ)?;
            let vectors = [wasi::Iovec {
                buf: data.as_mut_ptr(),
                buf_len: data.len(),
            }];
            // SAFETY: owned FD and one exclusive live output slice cover fd_read.
            match unsafe { wasi::fd_read(self.fd, &vectors) } {
                Ok(n) if n <= data.len() => return Ok(n),
                Ok(_) => return Err(io::Error::other("read exceeded provided buffer")),
                Err(error) if error == wasi::ERRNO_AGAIN || error == wasi::ERRNO_INTR => continue,
                Err(error) => return Err(failure(error)),
            }
        }
    }
}

impl Write for Stream {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        // First write after the previous frame's flush rearms the finite budget.
        // Partial writes and reply reads keep exactly this absolute deadline.
        self.budget.before_write(now()?)?;
        loop {
            self.wait(wasi::EVENTTYPE_FD_WRITE)?;
            let vectors = [wasi::Ciovec {
                buf: data.as_ptr(),
                buf_len: data.len(),
            }];
            // SAFETY: owned FD and one immutable live input slice cover fd_write.
            match unsafe { wasi::fd_write(self.fd, &vectors) } {
                Ok(n) if n <= data.len() => return Ok(n),
                Ok(_) => return Err(io::Error::other("write exceeded provided buffer")),
                Err(error) if error == wasi::ERRNO_AGAIN || error == wasi::ERRNO_INTR => continue,
                Err(error) => return Err(failure(error)),
            }
        }
    }
    fn flush(&mut self) -> io::Result<()> {
        self.budget.flushed();
        Ok(())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: this non-Clone owner closes its one FD exactly once. Failure
        // does not generate native OUTCOME/FINISH or an observed HTTP-write claim.
        let _ = unsafe { wasi::fd_close(self.fd) };
    }
}
