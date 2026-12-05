# Change Record: CR-20261204-b7-lighttpd-chunked

**Sprache:** [English](CR-20261204-b7-lighttpd-chunked.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261204-b7-lighttpd-chunked |
| Datum (UTC) | 2026-12-04 |
| Basis-Revision | `5433964cb13f3f7c0f637c6f8e283902050e9216` |

## Motivation und Problemstellung

Review-Punkt B7: Der Stock-lighttpd-Sidecar lehnte `Transfer-Encoding:
chunked` in beide Richtungen ab. Clients, die einen Request-Body streamen,
erhielten `400`, und ein Backend, das seine Response streamt, führte zu `502`.
Bereitstellungen mussten auf beiden Seiten Identity-Bodies erzwingen. Der
Betreiber hat entschieden, Chunked Transfer Coding mit Größenlimits
umzusetzen.

## Akzeptanzkriterien

- Pro Richtung wird genau ein `Transfer-Encoding`-Feld mit der einzigen
  Codierung `chunked` akzeptiert. Ein `Content-Length` daneben, andere oder
  zusätzliche Codierungen, ein zweites Feld und die Codierung an einer `1xx`-
  oder `204`-Response scheitern fail-closed: Requests mit `400` vor dem
  Upstream, Responses mit `502` vor dem Commit.
- Der Decoder begrenzt jede Chunk-Size-Zeile auf 1024 Bytes einschließlich CR,
  lehnt Größen ab, die nicht in `size_t` passen, verlangt CRLF ohne
  Whitespace, nacktes LF, Steuer- oder Nicht-ASCII-Bytes, verwirft Extensions
  und lehnt jedes Trailer-Feld ab.
- Ein Chunked-Request-Body wird in die private Dateipufferung dekodiert. Jeder
  Block durchläuft die Disk-Admission, bevor die Engine ihn sieht; das
  gemeinsame Spool-Budget begrenzt ihn (`503`), und der Upstream erhält den
  dekodierten Body mit `Content-Length` erst, nachdem native P2 ihn erlaubt.
- Eine Chunked-Upstream-Response wird blockweise für P4 dekodiert und für den
  Client erneut als Chunks gerahmt. Der letzte Chunk wird erst geschrieben,
  wenn P4 ohne Strict-Abbruch abgeschlossen ist; ein Strict-Abbruch, ein
  Framing-Fehler oder ein Upstream-EOF vor dem letzten Chunk lässt die
  Client-Nachricht unvollständig.
- Austausche ohne die Codierung verhalten sich wie bisher.

## Implementierungsentscheidung und Begründung

- Der Decoder (`sidecar_chunked_decode` und seine Byte-Helfer) arbeitet direkt
  auf dem bestehenden 2-KiB-I/O-Puffer. Er braucht keinen zusätzlichen
  Speicher pro Austausch, und die Datenbytes behalten ihre Ankunftsreihenfolge.
- `sidecar_reserve_request_spool` ersetzt die einmalige Vorabbelegung. Der
  `Content-Length`-Pfad ruft sie wie bisher einmal auf; der Chunked-Pfad
  vergrößert dieselbe Reservierung blockweise, sodass beide ein Budget und
  einen Fehlerstatus teilen.
- Das erneute Chunken zum Client statt eines Close-delimited-Bodys hält einen
  Strict-P4-Abbruch und einen Upstream-Fehler für den Client sichtbar: Eine
  Nachricht ohne letzten Chunk ist per Definition unvollständig.
- Trailer-Felder werden abgelehnt statt verworfen: Sie könnten Felder tragen,
  die weder P1 noch P3 inspiziert haben.
- Das Feld `Transfer-Encoding` bleibt wie bei nativen Hosts in der
  Header-Liste, die Common an libModSecurity übergibt. Der Sidecar entfernt es
  nur auf den weitergeleiteten Nachrichten.
- Die neuen Helfer tragen das Präfix `sidecar_chunked_`. Das Framework-Rezept
  für die extrahierten Sidecar-Aufrufer (i10-Fixture, native Erfassung für
  SonarQube Cloud) extrahiert sie über dieses Präfix. Diese
  Framework-Änderung wurde zuerst gemergt und kam über das eigene
  Submodul-Update in dieses Repository. Dieser Pull-Request ändert keinen
  Gitlink.

## Geänderte Dateien

- `connectors/lighttpd/stock_sidecar/stock_sidecar.c`
- `connectors/lighttpd/stock_sidecar/README.md`, `README.de.md`
- `examples/lighttpd/README.md`, `README.de.md`
- `reports/audits/change-records/CR-20261204-b7-lighttpd-chunked.md` (EN/DE)

## Ausgeführte Befehle

- `make -C connectors/lighttpd build-lighttpd-stock-sidecar` mit der
  gepinnten libModSecurity (`-Wall -Wextra -Werror`): PASS.
- `make -C connectors/lighttpd self-test-lighttpd-stock-sidecar` (aktives
  Inventar): 1 Test OK.
- Mit der Framework-Änderung und `ON_DEMAND_TESTS=1`:
  - `test_stock_sidecar_contract.py`: 75 Tests. Nur
    `test_supplied_argv_profiles_start_as_unprivileged_service_uid` scheitert
    (4 Subtests, `unsafe sticky directory child` durch den lokalen temporären
    Pfad). Er scheitert auf `master` genauso.
  - Alle zehn Tests für Chunked- und unsicheres Framing bestehen,
    einschließlich der Whitebox-Tests für Decoder und Spool-Wachstum.
  - `test_lighttpd_i10_adapter_errors`: 14 Tests OK.
- Mit dem bisherigen Framework-Rezept scheitert der i10-Fixture-Build an den
  neuen Helfern. Das zeigt, warum die Framework-Änderung zuerst kommen
  musste.

## Security-Auswirkung

Die Änderung erweitert das akzeptierte HTTP/1.1-Framing eines Traffic Owners.
Der Decoder scheitert daher bei jedem erkennbaren Request-Smuggling-Signal
geschlossen: Codierung neben einer Länge, doppelte oder unbekannte
Codierungen, Whitespace oder nacktes LF im Framing, zu lange Größenzeilen,
Größenüberlauf und Trailer. Request-Bodies erreichen den Upstream weiterhin
erst nach nativer P2. Der Upstream sieht die Codierung nie. Response-Bytes
durchlaufen P4, bevor der Client sie erhält, und die Client-Nachricht wird
erst nach P4 vollständig. Spool-Admission, das gemeinsame Disk-Budget und die
absolute Austausch-Deadline begrenzen auch Chunked-Bodies.

## Runtime-Evidence

Loopback-Komponenten-Evidence des echten C-Sidecars gegen einen falschen
privaten Upstream (siehe Ausgeführte Befehle). Kein Lauf mit einem
Stock-lighttpd-Backend.

## Bekannte Einschränkungen

- Chunk-Extensions werden verworfen und Trailer-Felder abgelehnt, nicht
  weitergeleitet.
- Nur die einzelne Codierung `chunked` wird unterstützt; komprimierende
  Transfer-Codierungen scheitern fail-closed.

## Verbleibende Risiken

Der Real-Backend-Lauf mit einem unveränderten Stock-lighttpd-Host hat
Chunked-Framing noch nicht abgedeckt; die Komponententests decken nur den
Sidecar ab.

## Nicht ausgeführte Prüfungen mit Begründung

- Real-Backend-Lauf mit einem Stock-lighttpd-Host: braucht den vom Betreiber
  attestierten Artefaktpfad; nicht Teil dieser Änderung.
- Keine weiteren. Die lokalen Sonar-Hooks für Commit und Push laufen beim
  Commit; am Pull-Request gilt SonarQube Cloud.

## Finaler Diff- und Review-Status

Der eingegrenzte Diff wurde vor dem Commit Datei für Datei geprüft. CI, Review
und das Quality Gate von SonarQube Cloud werden am Pull-Request abgelesen;
dieser Record trifft darüber keine Aussage.
