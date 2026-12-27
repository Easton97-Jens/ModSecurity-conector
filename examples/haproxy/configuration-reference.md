# HAProxy configuration reference

**Language:** English | [Deutsch](configuration-reference.de.md)

## Scope and source of truth

Selected integration mode: `native-htx-filter`. This file is generated from registered parsers, configuration structures, checked service contracts, and active examples.
Compatibility entries are explicitly labelled and are not part of the selected core path.

## Configuration inventory

| Option | Layer | Type | Required | Default | Context | Short description |
| --- | --- | --- | --- | --- | --- | --- |
| [`bind`](#bind) | Host | host-owned configuration field | no | No connector default; this host field is explicit in the example. | The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts. | Host-owned setting appearing in the checked-in example; it is not a connector directive. |
| [`default_backend`](#default-backend) | Host | host-owned configuration field | no | No connector default; this host field is explicit in the example. | The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts. | Host-owned setting appearing in the checked-in example; it is not a connector directive. |
| [`filter modsecurity-htx`](#filter-modsecurity-htx) | Host / Connector | HAProxy filter declaration | yes | not applicable; a filter is active only when declared | The selected and checked-in native use is a HAProxy frontend. The local parser does not assert additional host scopes. | Native HTX full-lifecycle filter declaration. |
| [`log`](#log) | Host | host-owned configuration field | no | No connector default; this host field is explicit in the example. | The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts. | Host-owned setting appearing in the checked-in example; it is not a connector directive. |
| [`mode`](#mode) | Host | host-owned configuration field | no | No connector default; this host field is explicit in the example. | The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts. | Host-owned setting appearing in the checked-in example; it is not a connector directive. |
| [`option`](#option) | Host | host-owned configuration field | no | No connector default; this host field is explicit in the example. | The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts. | Host-owned setting appearing in the checked-in example; it is not a connector directive. |
| [`phase4-mode`](#phase4-mode) | Host / Connector | enum | no | off | The selected and checked-in native use is a HAProxy frontend. The local parser does not assert additional host scopes. | The HTX filter holds a response of up to 64 KiB until P4 has decided, so a denial or a redirect replaces it completely in every mode. The mode applies to a larger response, whose first bytes have already left: safe delivers it and records log_only; strict and off end it with a closed HTTP/1 connection or an HTTP/2 or HTTP/3 stream reset. |
| [`rules-file`](#rules-file) | Host / Connector | path | yes | none; required | The selected and checked-in native use is a HAProxy frontend. The local parser does not assert additional host scopes. | Required native HTX rule-file argument. |
| [`server`](#server) | Host | host-owned configuration field | no | No connector default; this host field is explicit in the example. | The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts. | Host-owned setting appearing in the checked-in example; it is not a connector directive. |
| [`timeout client`](#timeout-client) | Host | host-owned configuration field | no | No connector default; this host field is explicit in the example. | The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts. | Host-owned setting appearing in the checked-in example; it is not a connector directive. |
| [`timeout connect`](#timeout-connect) | Host | host-owned configuration field | no | No connector default; this host field is explicit in the example. | The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts. | Host-owned setting appearing in the checked-in example; it is not a connector directive. |
| [`timeout server`](#timeout-server) | Host | host-owned configuration field | no | No connector default; this host field is explicit in the example. | The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts. | Host-owned setting appearing in the checked-in example; it is not a connector directive. |
| [`tune.bufsize`](#tune-bufsize) | Host | host-owned configuration field | no | No connector default; this host field is explicit in the example. | The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts. | Host-owned setting appearing in the checked-in example; it is not a connector directive. |

## Layer separation

Host/connector switches bind or configure host integration. They are not the same setting as `SecRuleEngine`.

- [Common Runtime configuration](../common/common-connector-configuration.md) covers only the `key=value` runtime file and is not presented as an unregistered host directive.
- [ModSecurity Engine directives](../common/modsecurity-directives.md) covers `Sec*` directives in the loaded rule file.
- [Rule examples](../common/rule-examples.md) explains DetectionOnly and engine Off.

## Common Runtime relevance

The selected native path does not parse a Common Runtime `key=value` file; shared model fields are exposed only through registered host directives.

## Engine directives used by profiles

The local rule profiles use `SecRuleEngine` for On, DetectionOnly, and Off. Where body inspection is selected, `SecRequestBodyAccess`, `SecResponseBodyAccess`, MIME scope, limits, and `SecRule` remain ModSecurity Engine directives.

See [Engine reference](../common/modsecurity-directives.md).

## Profiles

| Profile | File | Status |
| --- | --- | --- |
| Off / compatibility | [off/haproxy-htx.cfg](off/haproxy-htx.cfg) | Active starter configuration |
| Safe full lifecycle | [safe/haproxy-htx.cfg](safe/haproxy-htx.cfg) | Selected bounded reference |
| Strict | [strict/haproxy-htx.cfg](strict/haproxy-htx.cfg) | Parser-supported or explicitly optional boundary |
| DetectionOnly | [detection-only/haproxy-htx.cfg](detection-only/haproxy-htx.cfg) | Engine evaluates/logs without disruptive action |
| Disabled | [disabled/haproxy-htx.cfg](disabled/haproxy-htx.cfg) | Connector or engine path disabled |

## Configuration combinations

| Connector | Engine | Request body | Response body | Result |
| --- | --- | --- | --- | --- |
| off | On | any | any | No connector transaction; engine setting is not reached. |
| on | Off | any | any | Connector reaches the engine, but engine rule processing is disabled. |
| on | DetectionOnly | enabled | enabled | Rules can match/log without disruptive enforcement. |
| on | On | Off | On | P2 body is unavailable to the engine; P4 remains host/capability dependent. |
| on | On | On | Off | P4 body is unavailable to the engine. |
| on | On | On | On + safe | Late post-commit P4 results are recorded without a promised later status change. |
| on | On | On | On + strict | Only use a host-specific strict outcome where source/evidence supports it; no synthetic late 403. |
| on | On | over limit + process_partial | over limit + reject | The body policy determines bounded engine input; exact host response handling remains connector-specific. |

## Validation

```sh
haproxy -c -f <config>
```

Repository targets: `make check-config-haproxy` and `make check-config-all-connectors`.

## Option details

<a id="bind"></a>
## `bind`

### Short description

Host-owned setting appearing in the checked-in example; it is not a connector directive.

### Syntax

```text
bind <host-specific-value>
```

### Valid contexts

- The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| host-owned configuration field | the explicit value in the selected checked-in example | no |

### Default

No connector default; this host field is explicit in the example.

Source: `active example configuration`.

### Inheritance and merge

Host-defined; not implemented by this connector.

Merge: Host-defined; not implemented by this connector.

### Phases and runtime effect

Host setup/routing/logging; it does not itself configure ModSecurity rule-engine phases.

Provides surrounding host setup used by the selected connector example.

### Validation and errors

haproxy -c -f <config>

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Network addresses, paths, and logging destinations must be selected and access-controlled by the operator.

<a id="default-backend"></a>
## `default_backend`

### Short description

Host-owned setting appearing in the checked-in example; it is not a connector directive.

### Syntax

```text
default_backend <host-specific-value>
```

### Valid contexts

- The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| host-owned configuration field | the explicit value in the selected checked-in example | no |

### Default

No connector default; this host field is explicit in the example.

Source: `active example configuration`.

### Inheritance and merge

Host-defined; not implemented by this connector.

Merge: Host-defined; not implemented by this connector.

### Phases and runtime effect

Host setup/routing/logging; it does not itself configure ModSecurity rule-engine phases.

Provides surrounding host setup used by the selected connector example.

### Validation and errors

haproxy -c -f <config>

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Network addresses, paths, and logging destinations must be selected and access-controlled by the operator.

<a id="filter-modsecurity-htx"></a>
## `filter modsecurity-htx`

### Short description

Native HTX full-lifecycle filter declaration.

### Syntax

```text
filter modsecurity-htx rules-file <path> [phase4-mode off|safe|strict]
```

### Valid contexts

- The selected and checked-in native use is a HAProxy frontend. The local parser does not assert additional host scopes.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| HAProxy filter declaration | one required rules-file argument; optional phase4-mode | yes |

### Default

not applicable; a filter is active only when declared

Source: `native HTX keyword parser`.

### Inheritance and merge

No connector-local inheritance callback is registered; each filter declaration owns one filter configuration.

Merge: No connector-local merge; filter arguments initialise a per-filter common configuration.

### Phases and runtime effect

P1–P4 native HTX callbacks are attached only when this filter is declared.

Registers the repository's native HTX filter and creates the config passed to the lifecycle callbacks.

### Validation and errors

The patched HAProxy parser rejects missing/unknown arguments; validate with haproxy -c -f <config>.

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

A stock HAProxy binary does not provide this keyword; do not silently substitute SPOE.

<a id="log"></a>
## `log`

### Short description

Host-owned setting appearing in the checked-in example; it is not a connector directive.

### Syntax

```text
log <host-specific-value>
```

### Valid contexts

- The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| host-owned configuration field | the explicit value in the selected checked-in example | no |

### Default

No connector default; this host field is explicit in the example.

Source: `active example configuration`.

### Inheritance and merge

Host-defined; not implemented by this connector.

Merge: Host-defined; not implemented by this connector.

### Phases and runtime effect

Host setup/routing/logging; it does not itself configure ModSecurity rule-engine phases.

Provides surrounding host setup used by the selected connector example.

### Validation and errors

haproxy -c -f <config>

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Network addresses, paths, and logging destinations must be selected and access-controlled by the operator.

<a id="mode"></a>
## `mode`

### Short description

Host-owned setting appearing in the checked-in example; it is not a connector directive.

### Syntax

```text
mode <host-specific-value>
```

### Valid contexts

- The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| host-owned configuration field | the explicit value in the selected checked-in example | no |

### Default

No connector default; this host field is explicit in the example.

Source: `active example configuration`.

### Inheritance and merge

Host-defined; not implemented by this connector.

Merge: Host-defined; not implemented by this connector.

### Phases and runtime effect

Host setup/routing/logging; it does not itself configure ModSecurity rule-engine phases.

Provides surrounding host setup used by the selected connector example.

### Validation and errors

haproxy -c -f <config>

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Network addresses, paths, and logging destinations must be selected and access-controlled by the operator.

<a id="option"></a>
## `option`

### Short description

Host-owned setting appearing in the checked-in example; it is not a connector directive.

### Syntax

```text
option <host-specific-value>
```

### Valid contexts

- The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| host-owned configuration field | the explicit value in the selected checked-in example | no |

### Default

No connector default; this host field is explicit in the example.

Source: `active example configuration`.

### Inheritance and merge

Host-defined; not implemented by this connector.

Merge: Host-defined; not implemented by this connector.

### Phases and runtime effect

Host setup/routing/logging; it does not itself configure ModSecurity rule-engine phases.

Provides surrounding host setup used by the selected connector example.

### Validation and errors

haproxy -c -f <config>

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Network addresses, paths, and logging destinations must be selected and access-controlled by the operator.

<a id="phase4-mode"></a>
## `phase4-mode`

### Short description

The HTX filter holds a response of up to 64 KiB until P4 has decided, so a denial or a redirect replaces it completely in every mode. The mode applies to a larger response, whose first bytes have already left: safe delivers it and records log_only; strict and off end it with a closed HTTP/1 connection or an HTTP/2 or HTTP/3 stream reset.

### Syntax

```text
phase4-mode off | safe | strict
```

### Valid contexts

- The selected and checked-in native use is a HAProxy frontend. The local parser does not assert additional host scopes.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| enum | off \| safe \| strict | no |

### Default

off

Source: `common/include/msconnector/options.h:MSCONNECTOR_DEFAULT_PHASE4_MODE`.

### Inheritance and merge

No connector-local inheritance callback is registered; each filter declaration owns one filter configuration.

Merge: No connector-local merge; filter arguments initialise a per-filter common configuration.

### Phases and runtime effect

P4 only. The mode neither turns response inspection off nor changes the result of a held response. SecResponseBodyMimeType selects the inspected media types.

The HTX filter holds a response of up to 64 KiB until P4 has decided, so a denial or a redirect replaces it completely in every mode. The mode applies to a larger response, whose first bytes have already left: safe delivers it and records log_only; strict and off end it with a closed HTTP/1 connection or an HTTP/2 or HTTP/3 stream reset.

### Validation and errors

Unknown mode fails parsing. The selected host uses haproxy -c -f <config>.

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

A larger response can already have sent matching data, and its status can no longer change. Event streams, gRPC, multipart/x-mixed-replace and upgraded connections are never held. Set tune.bufsize to at least 81920; a smaller buffer releases a response before 64 KiB, and HAProxy warns about it at startup.

<a id="rules-file"></a>
## `rules-file`

### Short description

Required native HTX rule-file argument.

### Syntax

```text
rules-file <path>
```

### Valid contexts

- The selected and checked-in native use is a HAProxy frontend. The local parser does not assert additional host scopes.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| path | one readable rules/configuration path | yes |

### Default

none; required

Source: `native HTX parser requires rules-file`.

### Inheritance and merge

No connector-local inheritance callback is registered; each filter declaration owns one filter configuration.

Merge: No connector-local merge; filter arguments initialise a per-filter common configuration.

### Phases and runtime effect

Rules can evaluate P1–P4 through the declared HTX filter.

Loads rules with msc_rules_add_file during filter initialisation.

### Validation and errors

Missing argument or rule-load failure fails native filter initialisation.

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Protect policy-file ownership and permissions.

<a id="server"></a>
## `server`

### Short description

Host-owned setting appearing in the checked-in example; it is not a connector directive.

### Syntax

```text
server <host-specific-value>
```

### Valid contexts

- The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| host-owned configuration field | the explicit value in the selected checked-in example | no |

### Default

No connector default; this host field is explicit in the example.

Source: `active example configuration`.

### Inheritance and merge

Host-defined; not implemented by this connector.

Merge: Host-defined; not implemented by this connector.

### Phases and runtime effect

Host setup/routing/logging; it does not itself configure ModSecurity rule-engine phases.

Provides surrounding host setup used by the selected connector example.

### Validation and errors

haproxy -c -f <config>

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Network addresses, paths, and logging destinations must be selected and access-controlled by the operator.

<a id="timeout-client"></a>
## `timeout client`

### Short description

Host-owned setting appearing in the checked-in example; it is not a connector directive.

### Syntax

```text
timeout client <host-specific-value>
```

### Valid contexts

- The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| host-owned configuration field | the explicit value in the selected checked-in example | no |

### Default

No connector default; this host field is explicit in the example.

Source: `active example configuration`.

### Inheritance and merge

Host-defined; not implemented by this connector.

Merge: Host-defined; not implemented by this connector.

### Phases and runtime effect

Host setup/routing/logging; it does not itself configure ModSecurity rule-engine phases.

Provides surrounding host setup used by the selected connector example.

### Validation and errors

haproxy -c -f <config>

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Network addresses, paths, and logging destinations must be selected and access-controlled by the operator.

<a id="timeout-connect"></a>
## `timeout connect`

### Short description

Host-owned setting appearing in the checked-in example; it is not a connector directive.

### Syntax

```text
timeout connect <host-specific-value>
```

### Valid contexts

- The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| host-owned configuration field | the explicit value in the selected checked-in example | no |

### Default

No connector default; this host field is explicit in the example.

Source: `active example configuration`.

### Inheritance and merge

Host-defined; not implemented by this connector.

Merge: Host-defined; not implemented by this connector.

### Phases and runtime effect

Host setup/routing/logging; it does not itself configure ModSecurity rule-engine phases.

Provides surrounding host setup used by the selected connector example.

### Validation and errors

haproxy -c -f <config>

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Network addresses, paths, and logging destinations must be selected and access-controlled by the operator.

<a id="timeout-server"></a>
## `timeout server`

### Short description

Host-owned setting appearing in the checked-in example; it is not a connector directive.

### Syntax

```text
timeout server <host-specific-value>
```

### Valid contexts

- The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| host-owned configuration field | the explicit value in the selected checked-in example | no |

### Default

No connector default; this host field is explicit in the example.

Source: `active example configuration`.

### Inheritance and merge

Host-defined; not implemented by this connector.

Merge: Host-defined; not implemented by this connector.

### Phases and runtime effect

Host setup/routing/logging; it does not itself configure ModSecurity rule-engine phases.

Provides surrounding host setup used by the selected connector example.

### Validation and errors

haproxy -c -f <config>

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Network addresses, paths, and logging destinations must be selected and access-controlled by the operator.

<a id="tune-bufsize"></a>
## `tune.bufsize`

### Short description

Host-owned setting appearing in the checked-in example; it is not a connector directive.

### Syntax

```text
tune.bufsize <host-specific-value>
```

### Valid contexts

- The context shown in the checked-in example; consult the pinned host documentation for all host-specific contexts.

### Values

| Type | Allowed values | Required |
| --- | --- | --- |
| host-owned configuration field | the explicit value in the selected checked-in example | no |

### Default

No connector default; this host field is explicit in the example.

Source: `active example configuration`.

### Inheritance and merge

Host-defined; not implemented by this connector.

Merge: Host-defined; not implemented by this connector.

### Phases and runtime effect

Host setup/routing/logging; it does not itself configure ModSecurity rule-engine phases.

Provides surrounding host setup used by the selected connector example.

### Validation and errors

haproxy -c -f <config>

### Example

Selected value: use the syntax above and the source-backed file below.

Source-backed example: [examples/haproxy/safe/haproxy-htx.cfg](../../examples/haproxy/safe/haproxy-htx.cfg).

### Safety and operations

Network addresses, paths, and logging destinations must be selected and access-controlled by the operator.
