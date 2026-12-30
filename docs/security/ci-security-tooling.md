# CI security tooling

**Language:** English | [Deutsch](ci-security-tooling.de.md)

## Scope

This document describes repository CI controls. It does not establish runtime
security, connector correctness, or a production-security certification.

## Immutable action and tool provenance

Every remote action reference in `.github/workflows/` is pinned to an immutable
commit SHA with its stable release tag in a comment. The revalidation date,
official upstream, release version, immutable commit, binary release asset,
SHA-256 digest, license, purpose, and minimum permissions are recorded in
`ci/tooling/security-tools.lock.yml`.

`ci/tools/fetch_security_tool.py` accepts only the recorded official release
asset, verifies the SHA-256 digest before extraction, rejects absolute and
traversal archive paths, and extracts exactly one declared executable. It does
not install dependencies or modify repository files.

### Run-private local installation

For local runs, `ci/tools/ensure-security-tools.py` installs every locked
release tool at run time into `$RUNNER_TEMP/security-tools`
(directory mode `0700`), the location the checksum-verified scanner checks
read. Every Framework-delegated root Makefile target runs it first when
`SECURITY_TOOLS_AUTO=1` (default outside CI) and `RUNNER_TEMP` is set;
`make security-tools` runs it explicitly and fails on any missing tool. A stamp
next to each binary records the lock entry that produced it; a missing,
changed, symlinked or unstamped binary is replaced atomically through a staging
directory, and nothing is installed outside that directory. In the automatic
step a tool that cannot be installed is reported as a warning, and
the checks that need it fail with their own message. CI workflows keep fetching
their tools explicitly; the helper does not run there.

The root Makefile exports `RUNNER_TEMP` to the helper. Direct callers must
configure the same absolute run directory in the environment and pass its
`security-tools` child as `--destination`. The helper checks their canonical
equality and the checkout boundary before using the configured child for writes.

## Constrained workflow/tool updater

`.github/workflows/update-workflow-tools.yml` keeps `resolver`, `validator`,
`publisher`, and `outcome` as separate jobs. The first two jobs are read-only;
the publisher obtains a short-lived, repository-limited GitHub App token only
after candidate and proposed-tree validation. It creates Draft pull requests
only after explicit path, symlink, staged-scope, and candidate-SHA-256 checks.

Only the resolver step and the publisher's metadata re-resolution step receive
a job-scoped read-only `github.token` for repository metadata requests at
`https://api.github.com`. Git and PR publication retain their GitHub App token.
Redirects are rejected before
following them; binary asset downloads use a separate client without this
header. Local metadata resolution accepts an optional `GITHUB_TOKEN` and uses
anonymous requests when it is absent. Contract assertions bind workflow
references to the exact SHA and tag in the central lock, so an older hardcoded
release cannot reject a valid maintenance candidate.

Workflow maintenance has one owner: Dependabot does not manage
`github-actions` here. The updater resolves each automatically updatable lock record as a unit,
updates every matching Action suffix (including all `github/codeql-action`
components) and the central lock in one candidate, validates the complete
proposed tree, and creates at most one matching Parent Draft pull request. All
checkout steps use `submodules: false`; Framework/MRTS sources and gitlinks are
outside this workflow's scope.



The checked-in `ci/tooling/security-tools.lock.yml` remains the only lockfile
and source of truth. Its on-disk `pinned_actions` records use `commit_sha` and
`upstream`; tool records use `release_commit`, `url`, and `upstream`. The
updater adapts those fields only in memory, so existing Connector consumers do
not need a parallel lock schema.

| Action | Version | Immutable commit |
| --- | --- | --- |
| `SonarSource/sonarqube-scan-action` | `v8.5.1` | `70bad232163b09d998ea0707ee80c0ec80798c16` |
| `actions/checkout` | `v7.0.1` | `3d3c42e5aac5ba805825da76410c181273ba90b1` |
| `actions/create-github-app-token` | `v3.4.0` | `f418cff399f7aef4c2f0ad47e25ca7a6abbdd6fc` |
| `actions/download-artifact` | `v8.0.2` | `9000827ccba6bdab643e8b6fd33ac0654aef8333` |
| `actions/github-script` | `v9.0.0` | `3a2844b7e9c422d3c10d287c895573f7108da1b3` |
| `actions/setup-go` | `v7.1.0` | `d8cbb8045d7f43706b9177cceb36c1f91a6644d5` |
| `actions/setup-python` | `v7.1.0` | `6d4fd22b20465ccc0f7354476588e8df7c9ca0e0` |
| `actions/upload-artifact` | `v7.0.2` | `cf430e030ddbb5b0abf93d22962f4752f3646cd9` |
| `github/codeql-action` | `v4.39.7` | `536ab0cf61cdc964bbc218ac93b5274e7c297b2c` |
| `google/osv-scanner-action` | `v2.7.1` | `32d3cd482bdadfb38b186c0ad1b031902d55d932` |
| `ossf/scorecard-action` | `v2.6.0` | `23f22cd43608bae7a1f1fa2603d7314dee9538a5` |

For hosted execution, configure the repository variable
`WORKFLOW_UPDATER_APP_CLIENT_ID` and the repository secret
`WORKFLOW_UPDATER_APP_PRIVATE_KEY`. Do not place either value in the
repository. The GitHub App must be limited to this repository and grant only
`Contents: write`, `Pull requests: write`, and `Workflows: write`.

The standard CI security contract checks that every checked-in workflow is
covered by the explicit publisher allowlist and staging list. Adding a workflow
requires updating both lists. Proposed-tree validation copies the complete
registered contract inputs, including their offline test fixtures; those
read-only inputs do not expand the publisher's permitted changes.

Before publication, the private proposed tree runs the inventoried updater controls via
`make check-ci-security-contract`, including release-selection and negative
provenance controls; CodeQL fixtures use versions independent of the live lock,
and the copied-tree integration test stays separate to prevent recursion.
The validator downloads SHA-256-verified `actionlint` and `zizmor` from the
proposed lock and checks the proposed workflows: safe fixtures must return `0`,
both high-severity insecure
fixtures `14`; checksum failures, tool errors, unexpected exits and timeouts
reject the candidate before push or PR creation.


## Derived maintenance metadata and remaining prerequisites

Maintenance may derive exactly two companion files: `config/testing/active-cases.json` (existing SHA fields only) and `reports/testing/test-selection-archive.generated.json` (`inventory_sha256` only). Selectors, cases, profiles, source paths and subtest metadata cannot change through this mechanism. Trusted-base reconstruction must reproduce exact bytes and regular stage-0 mode `100644` before staging, publication or reuse. The primary Actions publisher allowlist is unchanged. Three focused regressions now pass: a future Go minor 1.28 is eligible, rollback preserves a foreign companion change, and rollback restores its own companion larger than 4 KiB.

Four `go.mod` declarations and `requirements-ci.lock`, `requirements-ci-build.lock`, `requirements-dev.txt` are seven non-executable dependency declarations, not collector source bindings. Go module/sum files and the three requirements remain bound by actual build identity and pre/post source snapshots. This avoids dependency-metadata churn without removing controller or executable-code bindings.

## Rust analysis and recorded Framework compatibility

[The Rust Sonar workflow](../../.github/workflows/sonarqube.yml) analyzes the
exact event SHA on `master` and `rust` pushes and same-repository pull requests;
manual runs are restricted to those branches. Its only GitHub permission is
`contents: read`. Only the immutable official scan step receives `SONAR_TOKEN`.
The reviewed Action is `SonarSource/sonarqube-scan-action` `v8.5.1`, pinned to
`70bad232163b09d998ea0707ee80c0ec80798c16`, with scanner `8.5.0.16571` and signature
verification enabled. The fixed binding is project
`Easton97-Jens_ModSecurity-conector`, organization `easton97-jens`, and
`https://sonarcloud.io`. The job has a 20-minute bound and waits up to 600 seconds
for the terminal Quality Gate. Scanner and gate failures remain failures.

[The properties file](../../sonar-project.properties) includes Rust sources in
`modsecurity-core`, `modsecurity-rs` and `modsecurity-connectors`, and tests in
`tests`. Inline validation rejects changed project bindings, duplicate or
ambiguous properties, and any tracked Rust file outside that scope. This
workflow runs no Cargo or native build and produces no Clippy or coverage
report. Strict Clippy remains part of `test-rust`; no report import or coverage
exclusion is invented. Framework and MRTS retain their independent ownership.
Sonar-specific execution stays in workflow YAML with this properties file;
a local Sonar scan is not a prerequisite for repository reads or development.
Ordinary credential handling and the server-side Quality Gate still apply.

[The recorded Framework contract](../../.github/workflows/test-rust-framework-contract.yml)
runs on `rust` pushes and pull requests with `contents: read` and a 15-minute
bound. It fetches only the full official Framework commit recorded in the
selected Parent gitlink, checks its Git objects, and requires standard
`rust-product-v1` admission with the recorded and selected revisions identical.
It checks the two original Common source IDs and rechecks source admission.
Its private receipt identifies `source-and-catalog` evidence and
`executed_case_count=0`: no Common case, Cargo, SDK or MRTS checkout is run.
There is no development override or revision-pin update. The inherited
`42f34b33aeec5751ebc6829edf23996f11f3d23f` pin lacks this Rust API and therefore
blocks this workflow until the dependency arrives through the separate
submodule-update process. A development-combination success cannot replace it.

The existing OSV comparison, Gitleaks range scan and Actions/Rust CodeQL jobs
also cover pull requests targeting `rust` as well as `master`; their scanner
behavior and redaction remain unchanged. Both new workflows are registered in
the workflow-tool publisher's exact path allowlist, and the Sonar Action is
bound by the central lock. This does not revalidate unrelated existing pins.
Cloud subscription, main-branch settings and actual PR analysis availability
have not been inspected. Source checks and lint do not establish a successful
hosted analysis or a current-head Quality Gate.

## Central ordinary revision and toolchain pins

`ci/tooling/project-versions.lock.json` is the single maintained Parent
configuration for ordinary Framework/MRTS revisions and Python/Go toolchains.
Its generated setup-action views remain `.python-version` and `.go-version`.
Ordinary revision consumers verify the exact Parent lock blob, independent
recorded gitlinks and materialized repository HEADs with Git replacements
disabled. Components remain defined by the selected Framework's `ci/lib/common.sh`;
action/security-tool pins keep their separate lock. Protected broker tuples
remain independently reviewed. See [project version pins](../reference/version-pins.md)
for ownership, synchronization and failure semantics.

An independently reviewed MRTS change requires an explicit nested-pin handoff.
The component synchronizer accepts `--mrts-sha` only together with
`--framework-sha`: the locked Framework object's MRTS Gitlink must match the
old lock, and the candidate object's Gitlink must match the separately approved
MRTS identity before the existing transaction updates both ordinary revision
fields. The candidate verifier's `--expected-candidate-mrts-sha` likewise requires
`--candidate-framework-root`. Without explicit approval the verifier continues
requiring the locked MRTS identity; no automatic nested-pin approval is inferred.
Malformed inputs, missing objects and mismatches fail before publication. These
options do not establish remote merge authorization or alter protected broker,
composite, component or toolchain identities.

## Framework submodule maintenance and artifact cleanup

`update-submodules.yml` distinguishes open maintenance branches from branches
left over after a reviewed merge. An open branch must still contain exactly
one conforming updater commit. A leftover merged branch may contain reviewed
human repair commits only when an exact-head, same-repository, App-authored PR
with the fixed title and marker was merged, and its merge commit is reachable
from current `origin/master`. Unmerged, foreign, ambiguous, or stale identities
remain errors. Publication still rebuilds from current `master`, validates the
candidate, checks branch races, and creates a Draft PR without automatic merge.

The scheduled `cleanup-artifacts.yml` action retries transient GitHub API
failures up to three times using the pinned action's bounded backoff. Permanent
authorization errors and deletion failures after retries still fail the job;
artifact retention rules and job permissions remain the same.

## Runtime path admission

Envoy and Traefik compatibility stages allocate invocation-owned Unix sockets
in a short private directory through
`ci/runtime/lifecycle/with-private-sockets.py`. Evidence and build artifacts
retain their revision-bound paths. The CLI selects only fixed Envoy/Traefik
lifecycle entry points and their reviewed stage arguments. The shell caller
passes its selected `RUNNER_TEMP`/`TMPDIR` socket parent explicitly; the wrapper
validates ownership, safe ancestors, the private directory's mode `0700`, and
the Unix socket path limit of 108 bytes before starting the selected stage. It does not expose arbitrary
command execution. The wrapper validates the temporary parent,
forwards termination signals, rejects leftover live processes, and verifies
termination before deleting socket files. It retains the directory when safe
termination or cleanup cannot be established. Direct short-path harness calls keep
their private fallback directory. The Traefik runner admits the exact prepared
`BUILD_ROOT/traefik-connector/bin/traefik` path with the same ownership, mode,
ancestor, and symlink checks as cached binaries; other build-tree executables
remain inadmissible.

## Traefik response observer loader admission

The fixed checked-in `modsecurityResponseObserver` uses Linux `SO_PEERCRED`
to authenticate the response-companion peer. Yaegi must expose the restricted
`syscall` import for that check. The observer's `.traefik.yml` declares
`useUnsafe: true`, and the operator configuration opts in only for this local
plugin through `experimental.localPlugins.modsecurityResponseObserver.settings.useUnsafe`.
Both declarations are required. The static example and both smoke entry points
also enable `experimental.abortOnPluginFailure` so an observer loader failure
aborts startup instead of leaving its route unavailable. Matching legacy
`// +build linux` / `// +build !linux` constraints accompany the modern
`//go:build` constraints so Yaegi selects the Linux credential implementation
on Linux and retains the fail-closed stub elsewhere.

This opt-in applies only to the fixed repository-owned observer source, staged
without symlinks in the private smoke workspace. It is not a global opt-in or
permission to load another plugin. Existing peer UID/GID authentication and
private socket admission remain required; disabling `SO_PEERCRED` to avoid an
interpreter import failure would remove that authentication boundary.

## Pinned Apache HTTPD source recovery

Parent runtime provisioning opts in to a narrow recovery for pinned HTTPD source
archives: only a direct `404` from the exact canonical
`https://downloads.apache.org/httpd/httpd-<version>.tar.bz2` URL permits one
request to `https://archive.apache.org/dist/httpd/` with the same basename.
The version and configured literal SHA-256 remain unchanged. Redirects,
authorization failures, timeouts, foreign hosts, and other components do not
trigger this recovery. The digest is verified before archive listing or
extraction. Cache identity remains bound to the canonical source tuple; metadata
records the actual download URL and explicit recovery reason.

## Reviewed Python 3.15 CI dependency build

The Python `3.15.2` lane uses the reviewed PyYAML `6.0.3` source-build contract.
The explicitly reviewed exception in `ci/tools/install-ci-dependencies.py`
uses only that release's official SHA-256-pinned source distribution and the
exact official universal build-tool wheels in `requirements-ci-build.lock`.
It creates a separate external builder, disables LibYAML, rejects native
extensions and unexpected wheel metadata/dependencies, and installs the
resulting pure-Python wheel through its computed hash. Other source builds,
open-ended dependency resolution and build isolation downloads are not allowed.
The backend receives a credential-stripped environment and offline dependency
resolution; this does not establish operating-system network isolation.

Workspace admission happens before downloads. Use `RUNNER_TEMP` or an explicit
`--build-root`; `TMPDIR` is not an implicit fallback. The selected root must
belong to the caller and exclude group/other writes. Its complete ancestry must
contain real directories owned by root or the caller; only root-owned sticky
ancestors may be publicly writable. Symlinks and parent traversal are rejected.
The installer uses the admitted canonical path and creates a private work leaf.
This prevents a different user from replacing paths between hash verification
and backend execution; ordinary private allocation under a protected sticky
directory was not itself evidence of exploitation.

Local use requires a task-owned virtual environment. Hosted workflows pass
`--ci-toolcache` only for the selected `actions/setup-python` interpreter;
the Python candidate validator additionally passes its independently checked
`--expected-version`. The default remains the canonical `.python-version`.
Parent jobs consuming Framework's existing lock pass
`--framework-lock modules/ModSecurity-test-Framework/requirements-ci.lock`;
this rejects dependency/version drift and preserves PyYAML `6.0.3` while the
Parent owns the reviewed Python-3.15 artifact. Dependency preparation itself
does not change repositories or gitlinks; this is not Framework runtime
qualification.

For read-only submodule validation, the ordinary runner invokes the reviewed
installer in guarded `--ci-toolcache` mode while the Framework checkout still
matches the pinned Parent gitlink, before candidate checkout and the first
YAML-dependent candidate contract check. Both installer code and the Framework
lock come from that pinned checkout; no candidate code runs during preparation.
The runtime containing the verified pure-Python dependency is then bound read-only. After dropping privileges, the
candidate verifies the dependency with an isolated `-I` import before running
`quick-check` using the original selected interpreter. No dependency install or
builder output is added inside `/external`, whose permission and symlink guards
remain unchanged.

The Python, Go, workflow-tool and submodule updaters invoke the interpreter verifier with
`python3 -P` and the exact selected interpreter path. This matches the pinned
Framework verifier-command contract and excludes the script directory from
Python's implicit import path. Native jobs authenticate the Framework gitlink and initialized checkout with
a shell-only gate before setup and the stdlib interpreter verifier; context
binding then runs before other Python consumers. For jobs using the immutable context action, the early gate requires both
the committed gitlink and initialized checkout to match that action's selected
SHA before running checked-out Python. The component synchronizer projects
these six gate pins through a closed file/count registry together with the
existing action/input pins, rejecting stale, missing or extra gate pins. The submodule resolver now
sets up and verifies Python too. The trusted-base Go resolver retains its
separately checked compatibility bootstrap.

The jointly authorized integration pins Framework to
`a26b028104b28ddd980290b5af7b3fb195c43f9a`, including the Python 3.15 updater
and matching Framework inventories/composite ordering. The native component
synchronizer updates the project lock and 22 registered workflow projections,
including the six early gate pins, together with the Parent Framework gitlink.
The native Python contract now accepts 53 jobs, and the exact Framework
candidate contract passes with NGINX `release-1.31.6`. The Framework child
`tools/MRTS` gitlink and Parent MRTS lock remain
`8a6bb546c4c81d8ffc7be801dceac60c6925685f`; no MRTS source changes are included.
These are local joint-checkout and contract results; hosted execution and
Parent PR success have not yet been established.

The joint revision also consumes Framework's reviewed Ruff `0.17.3` lock
and the upstream maintenance import/diagnostic and tooling fixes. The
canonical-maintenance transaction admits the one registered
`.github/workflows/ci-findings-regressions.yml` output; replay of the archived
43-update plan verifies that path repair without publishing those component
updates. That maintenance proof used Python `3.15.1` and NGINX
`release-1.31.6`; it does not establish current component versions. This
readiness change selects Python `3.15.2`. Current runtime component tuples
remain owned by the exact selected Framework, and MRTS selection is separate.

## Constrained Python 3.15 patch updater

`.github/workflows/update-python-version.yml` has exactly four jobs:
`resolve-python-patch`, `validate-python-patch`, `publish-python-update`, and
`report-python-update-outcome`. It is triggered only by Monday's `17 6 * * 1`
schedule or `workflow_dispatch`, serializes per repository through
`modsecurity-conector-python-version-maintenance-${{ github.repository }}`
without cancelling a running maintenance attempt, and admits work only for the
canonical non-fork `Easton97-Jens/ModSecurity-conector` `master` ref.

The resolver uses the exact trusted event SHA, the canonical project lock and
its checked `.python-version` view, and `scripts/update-python-version.py --check --json` to emit the typed
`status`, `current_version`, `latest_version`, and `update_available` outputs.
Before emitting those outputs, it loads only the fixed
`ci/tools/python_runner_builds.py` helper from that pinned trusted Framework
checkout. The helper fetches the bounded official `actions/python-versions`
manifest without credentials or redirects and requires the same stable
CPython version and exact `ubuntu-26.04`/`x64` archive. Missing or invalid
manifest/build metadata fails before candidate setup or publication; release
publication alone does not prove runner availability. No candidate code is
loaded by this guard, and the updater CLI/JSON contract remains unchanged.
The validator independently installs and verifies the candidate patch,
re-resolves it with `--expected-version`, uses hash-locked CI dependencies,
and runs the Python/version and CI-security contracts before publication.
Both jobs have only `contents: read`.

The normal `GITHUB_TOKEN` remains `contents: read` in the publisher. Only that
job reads the App configuration, mints the existing SHA-pinned GitHub App
token, and limits that token to `Contents: write` and `Pull requests: write`.
It never requests `Workflows`, `Actions`, or `Issues` write permission; the
broader `Workflows: write` grant above belongs only to the separate
workflow/tool updater. The publisher has no `github.token` write path.

The publisher bridges the `changed` step output into a named environment
variable before shell execution and accepts only the literal `true` value. It
does not interpolate GitHub Actions expressions directly into a shell command;
that keeps the output guard fail-closed and avoids workflow-template injection.

Before it writes, the publisher requires either no maintenance branch and no
matching PR, or exactly one same-repository Draft PR with the fixed title and
marker `<!-- modsecurity-conector-python-315-updater -->`, `master` base, and
automatic merge disabled. It verifies an existing branch's historical scope,
then rebuilds from current trusted `origin/master`, applies only the
`python_version` lock field and its `.python-version` view, stages only those
two files, and uses the exact
`--force-with-lease=refs/heads/$UPDATE_BRANCH:$EXPECTED_REMOTE_TIP` form only
when safely replacing the verified maintenance branch. An unconditional force
push, a default-branch update, merge, or auto-merge is not permitted.

The resulting same-repository Draft PR records the prior/proposed version,
Python.org metadata URL, validation-run URL, Framework reference SHA, and the
manual-review/manual-merge requirement in English and German. The zero-
permission `report-python-update-outcome` job always runs and rejects
inconsistent resolver, validator, or publisher states; for a current result it
reports that no branch, commit, or PR changed.

## Workflow linting

The reusable five-connector profile runs its No-CRS workflow contract before
matrix resolution, requiring workflow-level `permissions: {}` and only the
fixed job-level read grants. This catches permission/wiring drift early.

`ci-security-workflow-lint.yml` runs checksum-verified `actionlint` and passes
the runner's `ShellCheck` path when available. It also runs checksum-verified
`zizmor` offline against all workflow files. A deliberately insecure fixture
must fail and a safe fixture must pass; neither fixture is executable product
configuration.

GitHub's same-repository `$/` references select the running revision. Because
pinned `actionlint` `v1.7.12` lacks support, `ci/tools/lint_workflows.py`
translates only safe literal `uses` paths
at YAML token positions to same-width `./` text in memory for actionlint stdin.
Sources, scripts, comments and runtime references stay intact; `zizmor` audits
the originals. See the
[GitHub syntax announcement](https://github.blog/changelog/2026-07-30-reference-same-repository-actions-with-self-repository-syntax/)
and [actionlint compatibility issue](https://github.com/rhysd/actionlint/issues/711).

Both adapters accept no tool or workflow-path CLI arguments and discover only
repository YAML workflows and two fixed permission fixtures. Security CI uses
`RUNNER_TEMP/security-tools/actionlint`; boolean `--candidate-tree` uses the
private proposed tree's fixed downloaded tool. It rejects traversal, symlink
ancestors, foreign/writable tool staging and nonregular files, uses
`/usr/bin/shellcheck` when available, and retains checksum-fetcher integrity.
Local `make lint` instead uses optional installed `actionlint` from `PATH` via
`ci.tools.lint_installed_workflows`, with the same in-memory normalization,
unchanged sources, ShellCheck's default lookup, no downloads, and preserved
nonzero/timeout outcomes.

Hosted NGINX reserves an invocation-local runtime snapshot before provisioning,
passes its exact path through `env -i` with `SKIP_RUNTIME_COMPONENT_PREPARE=1`,
and verifies its target and cache before the harness. CI handoff regressions
cover rejected metadata and failed provisioning to prevent silent re-preparation.

## Secret and dependency scanning

For a pull request, Gitleaks computes `git merge-base` from the exact base and
head SHAs, scans only that commit range, and enables redaction. Scheduled and
manually dispatched full-history Gitleaks scanning is advisory until historic
findings have been triaged; it must not silently block unrelated work.

OSV scans the exact pull-request base SHA and exact pull-request head SHA,
compares their results, and reports newly introduced findings. It performs no
automatic dependency update or dependency remediation. The scheduled scan is
also advisory so that a repository-wide historical dependency finding can be
triaged before it becomes a blocking policy.

## CodeQL and Scorecard boundaries

The current `ci-security-codeql.yml` has separate Actions and Rust analysis
jobs using `build-mode: none`. Pull requests targeting `master` or `rust` are
included; pushes, schedules and manual runs retain their existing selection.
Each job grants only `contents: read` and the Code Scanning
`security-events: write` permission. This workflow does not build the native
SDK, run the former Go/C jobs, or establish connector/runtime qualification.

Scorecard uses read-only permissions for same-repository pull requests and
checks out the exact pull-request head. Fork pull requests are intentionally
not analyzed by that job because their head is not a trusted same-repository
ref. Default-branch Scorecard uploads SARIF with the separate
`security-events: write` permission only.

## Sequential smoke report scope

`test-full-smoke-sequential.yml` uses the dedicated
`test-smoke-sequential-no-crs` / `test-smoke-sequential-with-crs` targets.
Its native producer supplies Apache/NGINX smoke results, not the full-matrix,
MRTS and other runtime inputs required by the general report refresh. The
`bounded-smoke` profile matches that actual producer scope; general
`test-no-crs`, `test-with-crs` and `refresh-all-reports` (`--strict-inputs`) behavior
remain unchanged.

The bounded profile requires fresh coverage and runtime-cache reports from the
same run. A private receipt binds the exact Parent commit, verified Framework/
MRTS gitlinks and checkouts, fixed Framework path, variant, build root and native
case selection. Every selected Apache/NGINX row must identify its correct
variant/connector, be live-executed and pass; no missing or extra case is allowed.
The production CLI admits only its fixed Parent/Framework roots; native case
discovery is time-bounded and clears inherited scope controls. Failed/blocked
producer status, stale or symlinked inputs, identity drift and retained outputs
fail validation. The snapshot generator must write fresh
Parent-owned output matching this run before either mandatory report succeeds.
Generated output is runtime evidence, not a staged source change. This smoke
profile does not promote full-matrix, MRTS or response-body coverage claims.

## Ordinary NGINX functional catalog and host inventory

The sequential Apache/NGINX producer uses
`ci/runtime/lifecycle/run-bounded-nginx-cases.py` for the ordinary NGINX catalog.
It reuses the existing typed per-case Functional-A runtime, with a fixed
`sudo`/`env -i` entry point, exact committed revision/catalog/artifact checks,
a distinct non-root NGINX worker, and a root-owned traversal namespace.
Builds, downloads, CRS preparation and native normalization remain unprivileged.
The prepared CRS source/preamble is checked against the exact Framework
release identity before the privileged case runtime. Each case receives fresh
runtime paths; bounded normalized result records are projected to a private
runner-owned receipt. The complete native case set must match, execute live
and pass before a successful summary is written. The harness binds native
`case-info --output-root` explicitly to its validated private work root.

This candidate-owned Functional-A route proves ordinary functional outcomes.
It does not activate the immutable protected broker or provide adversarial
broker attestation. `make check-bounded-smoke-runtime-contract` runs the
owning runtime test modules in this initialized Framework context. The updater's
copied-tree CI-security baseline remains separate and does not materialize
Framework sources or Git metadata.

If a native NGINX case exits before producing a valid result, the coordinator
preserves its actual exit code and projects diagnostic JSON into the existing
private runner receipt. It reads only the fixed case's root-owned, mode `0600`,
singly linked regular harness log through a no-follow descriptor, with a
131072-byte bound and stable file identity. The bounded excerpt is JSON-escaped
and includes the full log digest and current revision/case/variant identity.
This diagnostic is not a normalized result and cannot establish a case pass.

The Apache process guard traverses execute-only ancestors with
`O_PATH|O_DIRECTORY|O_NOFOLLOW` while retaining `O_RDONLY` for the private leaf.
Descriptor-relative owner, mode, identity and symlink checks remain mandatory;
the shared root namespace stays `0711` and the runner workspace stays `0700`.

Generic Traefik No-CRS host inventory resolves only the exact staged binary
under the current connector build root through
`ci/runtime/lifecycle/resolve-traefik-host-binary.py`. Ownership, file type,
link, write-mode, executable and confinement checks reject an unsafe stage.
Inherited `TRAEFIK_BIN` and shared-cache paths cannot substitute for that host;
a missing/unsafe stage leaves inventory `not_provisioned` and does not bypass
the concrete-version evidence gate. The native full-lifecycle profile retains
its distinct binary selection contract.

Apache host inventory requires a successful native version-command exit and
exactly one valid `Server version: Apache/` line from stdout, with ASCII version
digits. Stderr warnings remain visible on stderr and cannot become the host
version. Empty, warning-only, duplicate and mixed-family output is rejected;
neither warnings nor failed commands establish concrete-version evidence.

Legacy open-connector targets use a fixed Parent launcher to export the exact
centrally prepared Envoy, Traefik and Lighttpd binaries to the existing Framework
entrypoints. It rejects inherited binary overrides and unsafe staged files.
Envoy's service and response observer are bound to the current shared build
root; missing binaries cannot fall back to an older service. The native start
wiring check exercises the Legacy handoff and actual-result adapter through
executed process fixtures in the ordinary connector CI.

The Envoy compatibility bridge retains the built native `ext_authz` path. It
requires fresh private payload-free client observations for HTTP 200/403, a
matching rule `1000001`/transaction `envoy-block-1`/request-header deny event,
and confirmed process stop before writing the existing Legacy result format.
The runtime and targeted filenames identify the same bounded two-request
record with the actual Libmodsecurity backend. Failed native exits are retained
and previous PASS outputs invalidated. Body, CRS and catalog selections cannot
be represented by this pair; canonical catalog IDs and coverage are not claimed.

## Validation and limitations

Run `make check-ci-security-contract` for focused static contracts and lock
record validation. GitHub Actions, CodeQL, OSV, Gitleaks, and Scorecard results
are evidence only for their workflow, event, exact SHA, and permissions. They
do not create automatic fixes, alter branch protection, bypass reviews, or
replace connector/runtime testing.
