# Traefik Rust components

**Language:** English | [Deutsch](README.de.md)

The crate contains the MSE1 engine service and the MTP1 private forwardAuth
binding. The retained C/Go connector remains the parity reference. This package
does not yet replace Traefik's middleware or supply the complete forwardAuth
controller, CLI and bounded multicore scheduler.

With `native-engine`, `provenance::Provenance` implements Core's `TrustedBinding`.
Create the actual Runtime and CompanionRegistry, bind a distinct unused private
socket, and pass the binding to `http_authorization_service::Service::new`.
The outer owner must regularly call `poll()` alongside authorization and MRC1
work, expire the registry, stop admission and drain before engine teardown.
Native handles retain their existing non-Send/non-Sync boundary. No background
thread or scheduling guarantee is supplied by this binding.

Each poll performs at most one nonblocking operation for each of 128 sessions
and accepts at most one new peer. Partial input cannot block another session.
Reservation lifetime is five seconds; each frame transfer has an absolute
one-second deadline. Admission verifies Linux SO_PEERCRED UID/GID before input.
The socket requires a canonical owned 0700 parent, protected ancestors and an
unused path shorter than 108 bytes; its mode is 0600. Stop/drop removes only the
original socket inode and closes the binding's sessions.

MTP1 v1 uses a 12-byte header and a bounded 391-byte reservation payload:
three validated 1..128-byte identifiers and a false reuse assertion. A reservation
returns a random 64-character capability. HTTP selects it through exactly one
`X-Msconnector-Trusted-Reservation` header. Claim and reply completion require a
live idle private session and occur once. Core removes that selector before P1;
authoritative metadata comes from the private reservation. Tokens, incoming
buffers and outgoing frames are wiped on release; frame Debug is redacted.
Standard constant-time comparison uses the already selected subtle 2.6.1.

After completion, one private query returns the attested authorization status.
A successful response handle is confirmed through the actual owner-thread
registry before output; terminal results carry 64 zero bytes. This confirmation
extends a pending preclaim once. It does not change existing MRC1 authentication
or prove physical HTTP delivery. Early/second queries, EOF and expiry close the
reservation. The owner still controls the corresponding native lease lifetime.

With the explicit libModSecurity SDK selected, run `cargo test -p
modsecurity-connector-traefik --locked` and strict all-target Clippy. Real socket
tests cover one-time use, independent partial input, query/read deadlines,
capacity, expiry and shutdown. A real Runtime test covers private-header removal,
P1/P2 denials, original-handle confirmation/P3/P4 and unwritten-reply revocation.
These are component tests. Actual retained Go/C interoperability, complete
forwardAuth/controller scheduling and all-profile host acceptance remain open.
