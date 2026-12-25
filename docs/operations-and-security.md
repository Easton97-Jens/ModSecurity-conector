# Operations and security

**Language:** English | [Deutsch](operations-and-security.de.md)

## Quick orientation

Use this guide before running a connector outside a disposable local test.
The safest baseline is simple:

- keep listeners, admin endpoints, processors, and private companions on
  loopback or private UDS unless exposure is explicitly designed;
- keep generated runtime/build/evidence data outside the source checkout;
- use bounded request/response, header, message/frame, timeout, and storage
  limits rather than removing safeguards;
- protect rules files, sockets, logs, event files, credentials, and service
  identities with least privilege;
- never place secrets, cookies, authorization values, private keys, or
  request/response bodies into run IDs or review evidence.

An example configuration is not a secure deployment by itself. Host exposure,
TLS, service accounts, filesystem permissions, logging/retention, and network
policy remain deployment-specific decisions.

## Scope

This guide consolidates repository-level operational and security boundaries.
It is not a production deployment guide and does not claim that a connector is
production-ready, runtime-secure, security-verified, CRS-verified, or complete
for every protocol or test case.

## Deployment boundary

Run a selected connector only with its documented host build, configuration,
rules, and runtime prerequisites. Build, cache, runtime, log, and evidence
directories must be writable locations outside the checkout. The repository
does not prescribe a developer-specific absolute path.

| Area | Required practice | Boundary |
| --- | --- | --- |
| Build/cache | Use documented externally writable roots and pinned/selected inputs | A successful build is not host traffic evidence |
| Runtime | Start only the selected host/profile with explicit inputs | A start check is not a request/response test |
| Evidence | Use a non-secret run ID and scoped evidence root | One run does not generalize to another profile |
| Configuration | Load only reviewed host, runtime, and rule inputs | A config check is not a lifecycle result |

## Logs, artifacts, and privacy

Logs and artifacts should contain the minimum metadata necessary to explain a
selected observation. Result and event records must remain payload-safe. Do not
store credentials, session material, cookies, authorization headers, private
keys, certificates, request bodies, response bodies, or a host-private path in
checked-in documentation or artifacts.

Rotate or bound log output in the operational environment. Preserve the run ID,
selected profile, effective non-secret configuration, connector identity, and
artifact provenance required by the applicable validator.

## Limits, timeouts, and buffering

| Control | Operational purpose | Security boundary |
| --- | --- | --- |
| Header and body limits | Bound resource consumption before processing | A higher limit is not evidence of safe buffering |
| Request/response timeouts | Bound a host or bridge wait | A timeout setting does not prove cancellation semantics |
| Response-body scope | Restrict engine inspection and bytes | Do not introduce a connector-owned complete response buffer except where a documented host security gate requires it; Apache retains normalized output through EOS under a finite fail-closed limit |
| Event/log limits | Keep diagnostics bounded and payload-safe | Truncation must be represented truthfully |

The exact parser defaults and host contexts belong in the complete connector
configuration references, not in this operational overview.

### HTTP authorization-service admission

The shared HTTP authorization service requires an explicit `--listen` value.
It accepts only `127.0.0.1` and `localhost` (normalized to loopback); every
other address is rejected. The default `--max-connections` value is `128`; a
caller can select a value from `1` through `1024`. Each admitted socket keeps the
existing absolute read and response deadlines. When every admission slot is in
use, the service closes a newly accepted connection immediately instead of
creating an unbounded queue or worker set. A later connection is admitted after
a slot is released.

Admitted connections run their Common Runtime transactions in parallel. Only
calls into the host binding and writes to the shared event output are
serialized. This gives no throughput or cancellation guarantee for a slow engine
transaction. The service has no TLS, client authentication, or network policy,
so it must stay on loopback next to an authenticated, network-restricted host
integration.

### Private sockets left after a crash

The response companion, the Envoy response observer, and the Traefik engine
service create their private UDS themselves and remove it on a normal stop. After
a crash or `SIGKILL` the socket file stays. The next start removes this leftover
itself, but only if all of these conditions are met: the parent directory is
private, the path is a socket of the same user, and no process listens on it. Every
other file and the socket of a running service stay in place, and the start fails.

Give each service its own `0700` directory, for example systemd `RuntimeDirectory=`
with `RuntimeDirectoryMode=0700`. Do not start two instances with the same socket
path at the same moment.

## Updates, origin, and dependency handling

Keep source attribution, licenses, origin metadata, pinned component inputs,
and adapter metadata consistent with the checked-in source. Update a component
only through its documented source/build process and re-run the relevant
configuration, contract, and evidence checks. A changed source revision does
not itself promote any historical result.

The repository and Framework distinguish a missing optional prerequisite from a
silent fallback. Do not install global components, fall back to an arbitrary
system binary, or download a runtime dependency unless the invoked documented
workflow explicitly allows and records that action.

Connector-local <code>ORIGIN.md</code>, source maps, license material, and
adapter metadata remain the detailed provenance records. Retain enough
repository-level context here to explain that an imported/upstream path is not
an implementation or runtime claim.

| Component | Source URL | Observed commit | Observed version | License |
| --- | --- | --- | --- | --- |
| ModSecurity-apache | https://github.com/owasp-modsecurity/ModSecurity-apache | <code>0488c77f69669584324b70460614a382224b4883</code> | <code>v0.0.9-beta1-26-g0488c77</code> | Apache-2.0 |
| ModSecurity-nginx | https://github.com/owasp-modsecurity/ModSecurity-nginx | <code>9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846</code> | <code>v1.0.4-14-g9eb44fd</code> | Apache-2.0 |

Apache attribution is retained under <code>licenses/apache/</code> and
<code>connectors/apache/ORIGIN.md</code>; productive Apache source and
Autotools/APXS inputs are adapter-owned. NGINX attribution is retained under
<code>licenses/nginx/</code> and <code>connectors/nginx/ORIGIN.md</code>;
productive module source and configuration are adapter-owned. The recorded
NGINX phase-4 source change from
https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/377 at
<code>3d72b004ff27a78ea19c6b945870e2cae62a97ac</code> does not promote
<code>RESPONSE_BODY</code>.

| Engine reference | Source URL | Observed commit | Observed version | License |
| --- | --- | --- | --- | --- |
| ModSecurity v2 | https://github.com/owasp-modsecurity/ModSecurity | <code>02eed22d74667b32091eece088a8ebdf64b6ba67</code> | <code>v2.9.13</code> | Apache-2.0 |
| ModSecurity v3 | https://github.com/owasp-modsecurity/ModSecurity | <code>0fb4aff98b4980cf6426697d5605c424e3d5bb60</code> | <code>v3.0.15</code> | Apache-2.0 |

Do not import upstream Git directories or generated build artifacts. Update
origin maps and license copies when imported files change. Any future source
reduction requires retained attribution and the applicable isolated
build/smoke evidence; Git history retains the removed planning chronology.

## Troubleshooting

| Symptom | First check | Do not infer |
| --- | --- | --- |
| Build or config failure | Selected compiler/build guide and host config-check output | A source defect without inspecting the reported stage |
| Missing runtime component | Declared component/root variable and blocked prerequisite output | That an unrelated system binary is equivalent |
| Unexpected P4 result | Connector guide, phase event, commit/EOS metadata, and selected profile | A strict client action from a rule match alone |
| Report/status mismatch | Run ID, effective configuration, normalized records, and validator output | That a generated summary is raw runtime proof |

## Lighttpd No-CRS fixture boundary

The Lighttpd No-CRS fixture lifecycle is isolated by a trusted namespace
runner. Root-owned `/usr/bin/unshare`, fixed `/usr/bin/dash` and
`/usr/bin/mount`, and then `/usr/bin/bwrap` establish a private user, mount,
and PID boundary. The shell setup makes propagation private and mounts a
private `nosuid,nodev,noexec` tmpfs at `/tmp`. Bwrap exposes only minimal
read-only system and runtime binds plus the exact task-owned smoke root as the
sole writable bind; the fixture root is mode 0700.

Namespace setup is the narrowly scoped privileged component. It must attest
empty effective, permitted, inheritable, ambient, and bounding capability sets
and enabled `no_new_privs` before the harness proceeds. The harness retains no
setup capability. Missing capabilities, namespace support, or an execution
isolation prerequisite fails closed, with no path-check-then-`rmdir` fallback.

The normal and exceptional lifecycles—success, fixture/setup error, test
failure, timeout, signal, helper crash, and partial initialization—terminate
the child group and release the private namespace. The final namespace-state
verifier checks only capability sets, `no_new_privs`, mount state, and the fixed
fixture-root device/inode (`dev:ino`) identity. The descriptor-I/O cleanup
command separately verifies the allowlisted fixture-leaf inventory, retains
every leaf, and neither unlinks nor re-resolves the fixture path. All leaves
and the directory disappear when the private tmpfs namespace is torn down.

Threat model: a same-UID process can rename, replace, or recreate the legacy
fixture path between an inode check and pathname deletion. The private mount
namespace and controlled writable root make namespace release the cleanup
operation, so the host pathname race cannot select a foreign directory for
deletion.

The nested local validation container has only a one-entry UID/GID map and
cannot run the complete non-root production entry path. This remains a local
validation limitation and does not justify weakening the fail-closed gate.

## Hardening backlog and non-claims

Transport hardening, cancellation behavior, strict late intervention,
performance, protocol coverage, CRS comparison, restart behavior, and extended
catalog coverage remain separately evidence-gated. Keep them as scoped work
items in current reports or connector guides rather than retaining historical
status snapshots in this document.

## Related references

- [Architecture](architecture.md)
- [Configuration](configuration.md)
- [Testing and evidence](testing-and-evidence.md)
- [Build documentation](build/README.md)
- [CI security tooling](security/ci-security-tooling.md)
- Connector-local <code>ORIGIN.md</code> and source maps
