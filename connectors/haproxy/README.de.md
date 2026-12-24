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

## Phase-4-Ergebnis je Antworttyp

Eine Regel wie `phase:4,deny,status:403` kann den Status nur ändern, solange
noch kein Teil der Antwort weitergegeben wurde. Die Connectoren können
unterschiedlich lange warten. Dieselbe Regel kann deshalb je Host ein anderes
sichtbares Ergebnis haben. Vergleiche denselben Abschnitt in der README für
[Apache](../apache/README.de.md#phase-4-ergebnis-je-antworttyp),
[NGINX](../nginx/README.de.md#phase-4-ergebnis-je-antworttyp) und
[lighttpd](../lighttpd/README.de.md#phase-4-ergebnis-je-antworttyp).

Der HTX-Filter gibt Antwortdaten weiter, während er sie prüft. Ein
Phase-4-Treffer erzeugt hier deshalb nie ein `403`, auch nicht bei einer
kleinen Antwort.

| `phase4-mode` | Ergebnis eines Phase-4-Treffers |
| --- | --- |
| `off` und `safe` | Vollständige Antwort mit ursprünglichem Status; der Treffer wird protokolliert |
| `strict` | Die Verbindung wird geschlossen; der Client erhält keine oder eine unvollständige Antwort |

Verwende `strict`, wenn ein Treffer die Antwort stoppen muss. Verwende
Phase 3, wenn sich die Entscheidung aus den Response-Headern ableiten lässt;
Phase 3 kann noch mit `403` antworten.
