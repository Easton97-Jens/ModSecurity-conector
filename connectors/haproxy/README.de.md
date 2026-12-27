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

Eine Antwort bis 64 KiB wartet, bis Phase 4 entschieden ist. Der Client erhält
dann in jedem Modus den Status oder die Weiterleitung der Regel. Eine größere
Antwort wird weitergeleitet, während sie geprüft wird; für einen späten Treffer
gilt der gewählte Modus. Alle vier Connectoren folgen dieser Regel. Tabelle,
Ausnahmen und Fehlerstatus stehen in
[Was der Client sieht, wenn eine Phase-4-Regel anschlägt](../../docs/phase4-response-result.de.md).

Bei HAProxy gilt:

- `tune.bufsize` auf mindestens `81920` setzen. Die zurückgehaltene Antwort
  wartet samt ihren Headern in diesem Puffer. Bei einem kleineren Wert warnt
  HAProxy beim Start und gibt jede Antwort frei, die nicht hineinpasst.
- Damit das Backend eine Anfrage erst nach der Entscheidung von Phase 2
  erhält, `option http-buffer-request` im Proxy und `request-body-mode
  buffered` am Filter setzen. Die Beispielkonfigurationen tun das. Ein Body,
  der nicht in den Puffer passt, erhält dann `413`. Ohne diese Einstellungen
  wird der Body weitergeleitet, während er geprüft wird. Ein P2-Treffer kann
  dann kommen, nachdem das Backend die Anfrage erhalten hat.
- `filter modsecurity-htx` im Frontend und vor `filter compression`
  deklarieren. Die Filter laufen in dieser Reihenfolge, und hinter dem
  Kompressionsfilter sähen die Regeln nur komprimierte Bytes. HAProxy startet
  nicht, wenn die Reihenfolge innerhalb eines Proxys falsch ist.
- `haproxy -c` lädt auch die Regeldatei und nennt Datei und Zeile eines
  Fehlers.
- HTTP/2 braucht keine weitere Build-Option. Für HTTP/3 das Overlay mit
  `HAPROXY_HTX_QUIC=1` bauen; das braucht die QUIC-API von OpenSSL 3.5 oder
  neuer.
