# Nativer HAProxy-Connector

**Sprache:** [English](README.md) | Deutsch

Der verbleibende HAProxy-Connector ist der C-HTX-Filter unter
[`htx-overlay/`](htx-overlay/). Das Overlay kopiert Filter,
[`src/`](src/)-Binding und Mapper, Common-Quellen und den Makefile-Patch in
einen versionsgeprüften HAProxy-Quellbaum. Es erzeugt ein HAProxy-Binary
mit einkompiliertem Filter und keinen eigenständigen Dienst.

Hostquelle sowie libModSecurity-Header und -Bibliothek müssen über die
dokumentierten Build-Eingaben gewählt werden. Der Einstieg ist
`make -C connectors/haproxy build-htx-overlay`, mit `BUILD_ROOT`
außerhalb des Checkouts und `HAPROXY_HTX_SOURCE_DIR` auf der geprüften
Hostquelle. `build-modsecurity-binding` baut zuvor das C-Binding.
`check-htx-overlay` prüft den Overlay-Vertrag, aber kein Traffic-Verhalten.
Für Laufzeit- und Capability-Aussagen sind aktuelle Artefakte nötig; siehe
[HAProxy-Guide](../../docs/connectors/haproxy.de.md) und
[Capability-Deklaration](capabilities.json).

Upstream-HAProxy-Quellen werden hier nicht vendort. Herkunft und Version
stehen in [ORIGIN](ORIGIN.de.md) und
[`htx-overlay/version-contract.json`](htx-overlay/version-contract.json).
