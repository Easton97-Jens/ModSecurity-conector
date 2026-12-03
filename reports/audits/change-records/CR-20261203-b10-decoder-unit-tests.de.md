# Change Record: CR-20261203-b10-decoder-unit-tests

**Sprache:** [English](CR-20261203-b10-decoder-unit-tests.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261203-b10-decoder-unit-tests |
| Datum (UTC) | 2026-12-03 |
| Basis-Revision | `bb79ec445c96c52a04a45551e39c15dd42347f24` |

## Motivation und Problemstellung

Review-Punkt B10 verlangte Unit-Tests der Request-Parser neben den Fuzzern.
Der Common-Autorisierungs-Request-Parser erhielt seinen Unit-Test in #492. Die
Decoder des nativen Traefik-Engine-Protokolls und die HAProxy-SPOP-Payload-
Decoder hatten weiterhin nur Fuzz-Abdeckung (Framework #218, Parent #484). Ein
Fuzzer findet Abstürze und Sanitizer-Meldungen. Er prüft nicht, ob ein Decoder
die richtige Eingabe annimmt, sie auf die richtigen Werte abbildet oder eine
fehlerhafte Form ablehnt.

## Akzeptanzkriterien

- `connectors/traefik/tests/traefik_engine_protocol_test.c` bindet
  `traefik_engine_service.c` ein und führt Tabellenfälle durch:
  - `traefik_engine_receive_frame` über ein Socket-Paar: gültige Frames,
    Magic, Version, reservierte Flags, Payload-Grenze, EOF und abgeschnittene
    Frames;
  - `traefik_engine_parse_begin`: Feldabbildung, Pflicht- und optionale
    Felder, jede Längengrenze genau an und über ihrem Wert, eingebettetes NUL,
    abweichende Header-Anzahl und Einträge, Syntax von Header-Name und -Wert,
    überzählige und fehlende Bytes;
  - `traefik_engine_parse_response_headers`: Statusbereich 100 bis 999,
    Version, Header, überzählige und fehlende Bytes;
  - `traefik_engine_parse_outcome`: Größe, Aktionsbereich und unbekannte
    Flags.
- `connectors/haproxy/tests/haproxy_spop_payload_test.c` bindet
  `haproxy_spop_diagnostic_runtime.c` ein und führt Tabellenfälle durch:
  - `read_varint`: von Hand berechnete SPOP-Bytefolgen, Abschneiden, ein
    elftes Byte, ein überlaufendes letztes Byte, das letzte Byte bei Shift 60
    (angenommen bei `0x00`, abgelehnt bei `0x10`, dessen Bits ohne
    Summenüberlauf herausgeschoben würden) und ein Rundlauf über Grenzwerte;
  - `parse_hello_payload`: Pflichtschlüssel, Begrenzung und Minimum der
    Frame-Größe, Versionen, Healthcheck, unbekannte Schlüssel und Typen,
    Abschneiden;
  - `parse_notify_payload`: Request-, Response- und Response-Body-Nachrichten,
    unbekannte Nachrichten, überzählige Bytes, fehlende und doppelte
    Argumente, Response-Argumente in einem Request, Ports, Adressen, Regeln
    für die Request-ID, Länge und NUL im Request-Target, HTTP-Version, binäre
    und textuelle Header-Sammlung und ihre Übereinstimmung, Typen und Grenzen
    der Body-Länge.
- Angenommene Fälle prüfen jeden dekodierten Wert; abgelehnte Fälle prüfen,
  dass kein dekodierter Zustand zurückbleibt. Jeder Payload wird als genau
  bemessene Heap-Kopie übergeben, sodass der Sanitizer-Build jedes Lesen über
  das Ende hinaus meldet.
- `make test-common-unit` baut und startet beide Tests zusammen mit den
  bestehenden Common-Tests als normalen und als ASan-/UBSan-Build. Der Workflow
  `common-runtime-concurrency.yml` läuft auch bei Änderungen an den geprüften
  Decodern und ihren Tests.
- Jeder Test schlägt fehl, wenn eine von ihm abgedeckte Schutzprüfung entfernt
  wird (Mutationsprüfung).

## Implementierungsentscheidung und Begründung

- Die Tests liegen bei ihren Connectoren. Die Common-Architekturprüfung lehnt
  jedes Einbinden von `connectors/` aus einer C-Datei unter `common/` ab,
  daher können sie nicht in `common/tests/` liegen. Der bestehende Runner
  bleibt der einzige Einstiegspunkt und nimmt jetzt Testpfade relativ zum
  Repository und Quellen je Test.
- Jeder Test bindet die Connector-Übersetzungseinheit mit einem literalen
  relativen `#include` ein und benennt ihr `main()` per Makro um, wie es die
  Framework-Fuzzer tun. Die statischen Decoder laufen unverändert.
- Der Runner baut jede gelinkte Quelle mit `-Wconversion`.
  `common/runtime/response_companion_transport.c` wurde bisher nicht damit
  gebaut und meldete eine verengende Zuweisung
  (`payload[1] = success ? 0U : 1U`). Ein expliziter `(unsigned char)`-Cast
  behebt sie; der gespeicherte Wert bleibt 0 oder 1. Das ist die einzige
  Änderung an Produktquellen.
- CI baut mit GCC. Clangs `-Wconversion` meldet zusätzlich Vorzeichenwechsel
  von Enum nach int, und bestehende HAProxy-Quellen enthalten zwei davon
  (`haproxy_modsecurity_binding.c`, `haproxy_spop_runtime_native_bridge.h`).
  Sie bleiben hier unverändert; Runner-Kopf und Common-README nennen, dass der
  SPOP-Test GCC braucht.
- Der SPOP-Test kodiert Payloads mit einem eigenen Varint-Encoder nach
  HAProxys `encode_varint`. Zwei von Hand berechnete Bytefolgen (`F0 00` =
  240, `FC F0 06` = 16380) verankern ihn. So prüft der Test den Decoder des
  Agenten nicht mit dessen eigenem Encoder.
- Ein abgeschnittener Traefik-Frame wird als EOF gemeldet, nicht als
  Protokollfehler; der Aufrufer bricht die Transaktion dann ab. Der Test
  prüft nur, dass weder ein Frame noch ein Payload zurückkommt, und lässt
  diese Einordnung unverändert.
- Beide Source-Maps führen die neuen Testdateien. Die Common-README nennt
  jetzt die 31 Fälle, die der Test des Autorisierungs-Request-Parsers
  ausführt (bisher stand dort 30).

## Geänderte Dateien

- `.github/workflows/common-runtime-concurrency.yml`
- `Makefile`
- `common/README.md`
- `common/README.de.md`
- `common/runtime/response_companion_transport.c`
- `common/tests/run-unit-tests.sh`
- `connectors/traefik/tests/traefik_engine_protocol_test.c`
- `connectors/traefik/SOURCE_MAP.json`
- `connectors/haproxy/tests/haproxy_spop_payload_test.c`
- `connectors/haproxy/SOURCE_MAP.json`
- `reports/audits/change-records/CR-20261203-b10-decoder-unit-tests.md`
- `reports/audits/change-records/CR-20261203-b10-decoder-unit-tests.de.md`

## Ausgeführte Befehle

Alle Läufe nutzten die gepinnte libModSecurity aus
`make prepare-runtime-components` (`RUNTIME_COMPONENT_TARGET=shared`); ihr
PCRE2 wird aus dem gepinnten Präfix aufgelöst, nicht aus der
Systembibliothek. Die Ausgaben lagen außerhalb des Checkouts.

- `OUTPUT_ROOT=<Run-Verzeichnis> make test-common-unit` (GCC): bestanden,
  normal und mit ASan/UBSan. Response-Companion-Kapazität PASS (pending 64,
  gesamt 128); Autorisierungs-Request-Parser 31 Fälle, 0 fehlgeschlagen;
  Traefik-Engine-Protokoll-Decoder 60 Fälle, 0 fehlgeschlagen;
  HAProxy-SPOP-Payload-Decoder 77 Fälle, 0 fehlgeschlagen. Der erste Lauf
  stoppte an `-Werror=conversion` in `response_companion_transport.c:545`;
  der oben beschriebene Cast behob das.
- `CC=clang sh common/tests/run-unit-tests.sh`: Die Common-Tests und der
  Traefik-Test bestehen; der SPOP-Test stoppt an den zwei oben genannten
  bestehenden Enum-Vorzeichenwechseln.
- Mutationsprüfung (lokales Skript; jeder Mutant entfernt eine Schutzprüfung
  aus einer Kopie der Connector-Quelle und baut den passenden Test neu): 12
  von 12 getötet. Traefik: Steuerzeichen in Header-Werten, überzählige
  BEGIN-Bytes, reservierte Frame-Flags, OUTCOME-Flags, obere Statusgrenze.
  SPOP: überzählige NOTIFY-Bytes, doppelte Argumente, Portbereich, Bytes nach
  dem `headers_bin`-Abschluss, Response-Argumente in einem Request,
  HELLO-Mindest-Frame-Größe, Varint-Shift-Bereich. Im ersten Lauf überlebte
  der Varint-Shift-Bereich-Mutant, weil die Summenüberlauf-Prüfung die
  Bytefolge `FF ... 7F` ebenfalls ablehnte; die zwei Shift-60-Bytefolgen
  kamen hinzu und töten ihn.
- `make check-repository-architecture check-common-security-contract
  check-ci-security-contract check-bilingual-docs check-doc-links
  check-haproxy-common-adoption check-traefik-common-adoption
  check-i10-common-callers check-i10-haproxy-callers check-i10-traefik-callers
  check-haproxy-spop-event-sink check-runtime-path-policy
  check-common-flow-integrity`: bestanden.
- `make check-common-memory-safety` und
  `make -C connectors/haproxy build-spoa-runtime` (`BUILD_ROOT` außerhalb
  des Checkouts): bestanden; der produktive SPOA-Agent baut ohne
  Warnungen.
- `ci/tools/spdx-headers.py --check`, `git diff --check`, `shellcheck` auf
  den Runner, `actionlint` auf den Workflow: bestanden.
- `gitleaks dir` auf jede neue oder geänderte Datei: keine Funde.

## Security-Auswirkung

Keine auf das Produktverhalten. Der Cast im Companion-Transport behält den
gespeicherten Bytewert bei. Die Tests legen fail-closed-Ablehnungen an den
beiden lokalen Protokollgrenzen fest: Frame- und Feldgrenzen, Header-Syntax,
die Header aufteilen oder einschleusen könnte, doppelte oder nicht zur
Nachricht passende Argumente, Request-ID-Regeln, die Korrelationsschlüssel
eindeutig halten, vollständige Request-Targets und Varint-Werte, die nicht in
64 Bit passen.

## Runtime-Evidence

Lokaler Decoder-Code mit der echten libModSecurity gelinkt; kein Host, kein
Connector-Prozess, kein CRS-Traffic.

## Bekannte Einschränkungen

- Die Tests decken die Payload-Decoder ab. Die Dispatch-Zustandsmaschine von
  Traefik und die SPOP-Frame-Schleife bleiben durch die bestehenden
  Vertragstests und die Fuzzer abgedeckt.
- Mit Clang baut der SPOP-Test erst, wenn die zwei Enum-Vorzeichenwechsel in
  den HAProxy-Quellen explizit gemacht sind.
- Weitere Unit-Tests von `msconnector_runtime.c` (ebenfalls in B10 genannt)
  sind nicht Teil dieser Änderung.

## Verbleibende Risiken

Eine Decoder-Änderung, bei der alle Tabellenfälle grün bleiben, kann das
Verhalten für Eingaben außerhalb der Tabellen trotzdem ändern; diesen Raum
decken die Fuzzer ab.

## Nicht ausgeführte Prüfungen mit Begründung

- Der Workflow-Schritt lief noch nicht auf GitHub; er läuft an diesem
  Pull-Request.
- `make check-generated-report-layout` schlägt an Registry-Ausgaben unter
  `reports/testing/generated/` fehl, die aus dem Baum entfernt sind; diese
  Änderung berührt sie nicht.
- Das Framework-Skript `check-change-records.py` wendet die
  Framework-Vorlage an; es meldet jeden Parent-Change-Record, auch diesen.
  Der Parent-Vertrag ist `check-bilingual-docs`, und der besteht.
- `make check-connector-parser-fuzz` führt randomisiertes Fuzzing nur als
  ausdrücklich freigegebene Kampagne aus (`ON_DEMAND_TESTS=1`); es wurde
  nicht gestartet.
- `make check-haproxy-c17` braucht Runtime-Downloads und -Builds
  (`ALLOW_RUNTIME_DOWNLOADS=1`, `ALLOW_RUNTIME_BUILDS=1`) und war
  blockiert. Der produktive SPOA-Build oben kompiliert die geänderte
  Transport-Datei.
- Lokales Sonar ist auf Anweisung des Betreibers ausgesetzt; es gilt
  SonarQube Cloud am Pull-Request.

## Finaler Diff- und Review-Status

Der eingegrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft.
Pull-Request-CI, Review und das SonarQube-Cloud-Quality-Gate werden am
Pull-Request abgelesen; dieser Record trifft dazu keine Aussage.
