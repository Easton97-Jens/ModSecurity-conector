# HAProxy-HTX-Beispiele

**Sprache:** [English](README.md) | Deutsch

Diese Beispiele konfigurieren den nativen, in ein gepatchtes HAProxy-Binary
einkompilierten `haproxy-htx`-Filter. [off](off/haproxy-htx.cfg),
[safe](safe/haproxy-htx.cfg), [strict](strict/haproxy-htx.cfg) oder
[all](all/haproxy-htx.cfg) dienen als Ausgangspunkt. Der gewählte
Phase-4-Modus ersetzt weder libModSecurity-Regeln noch Engine-Body-Limits.

Vor dem Laden einer Konfiguration den Host mit
[`build-htx-overlay`](../../connectors/haproxy/README.de.md) bauen.
Hostpfade, Regeln, Listener und Artefaktpfade lokal anpassen. Erfolgreiches
Konfigurationsladen ist kein Traffic- oder Capability-Nachweis; siehe
[HAProxy-Guide](../../docs/connectors/haproxy.de.md).
