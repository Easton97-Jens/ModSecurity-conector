# Die Common-Runtime als einzelne Module kompilieren

**Sprache** | [English](CR-20261212-b9-runtime-modules.md)

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261212-b9-runtime-modules |
| UTC-Datum | 2026-12-12 |
| Parent-Basisrevision | (bei PR-Erstellung gesetzt) |

## Motivation und Problemstellung

Review-Punkt B9, zweiter Teil: `common/runtime/msconnector_runtime.c` war auf 5.218 Zeilen gewachsen und wurde als eine Übersetzungseinheit kompiliert. Die Änderung teilt sie in eine Hauptdatei (die private Verzeichnisprüfung und die 21 Helfer, die die Module gemeinsam nutzen) und acht einzeln kompilierte Module — `msconnector_runtime_config.c`, `_engine`, `_events`, `_transaction`, `_response`, `_host_action`, `_companion`, `_completion` — mit gemeinsamem privatem Header `msconnector_runtime_internal.h`. Jeder Funktionsrumpf behält Text und Quellreihenfolge; der erweiterte Text der Aufteilung ist bis auf eine Ausnahme byteidentisch zur bisherigen Einzeldatei: 37 Funktionen verlieren `static` und erhalten Prototypen mit versteckter Sichtbarkeit (`MSCONNECTOR_RUNTIME_INTERNAL`), damit sie aus den dynamischen Symboltabellen der Connectoren herausbleiben.

Framework #279 lehrt das Layout zuerst; diese Änderung ist der Parent-Flip. Der Submodul-Pin wandert auf den Framework-Commit, der beide Layouts liest.

## Betroffene Komponenten und Sicherheitsgrenzen

Die Common-Runtime bedient alle Connectoren: native Entscheidungen, Ereignisintegrität, Capability-Lebensdauer der Response-Companions, Body-Limit-Zurückweisung, vertraute Provenienz und den Transaktionsvertrag. Die Aufteilung ändert kein Verhalten — dieselben Funktionen in derselben Reihenfolge —, macht aber eine Grenze explizit: Die gemeinsamen Funktionen bleiben intern zwischen den Runtime-Modulen, und die öffentliche Oberfläche (`msconnector_runtime.h`) bleibt unverändert. Ein defektes Splitting (Modul genannt, aber fehlend; vorhanden, aber ungenannt; privater Header fehlt; leere Datei) scheitert abweisend im Framework-Leser und in den Parent-Builds.

## Akzeptanzkriterien

- Alle 231 ehemaligen Funktionskörper sind byteidentisch zu `master` (normalisierter zeilenweiser Diff, 4.725 Zeilen; nur `static` bei gemeinsamen Definitionen entfernt).
- Die Kompilierung je Datei bleibt sauber unter gcc und clang mit `-Wall -Wextra -Werror -Wconversion -Wmissing-prototypes -Wshadow`.
- `readelf` über die kompilierten Objekte zeigt dieselbe Menge default-sichtbarer Symbole wie das Ein-Datei-Objekt; die 37 gemeinsamen Namen sind versteckt, und `nm -D` eines gebauten Connector-Moduls zeigt keinen davon.
- Jeder Consumer-Build kompiliert jede Einheit: Common-Unit-Tests (plain und ASan), Runtime-Concurrency und TSan, der HAProxy-SPOA-Agent, das gepatchte Lighttpd-Modul und der Stock-Sidecar, beide Envoy-Binaries und beide Traefik-Binaries.
- Framework #279 liefert gegen Parent-`master` und dieses Layout byteidentische Testergebnisse.

## Untersuchte Alternativen

- Die einzelne Übersetzungseinheit beibehalten: löst B9 nicht.
- Ein Unity-Build im Parent (eine Datei inkludiert die Module): würde die Modulschnittstelle vor Compiler und SonarQube Cloud verbergen und keine einzeln kompilierten Objekte erzeugen.
- Gemeinsame Helfer als `static inline` in den privaten Header: würde Code in jedem Modul duplizieren und den Header aufblähen.

## Implementierungsentscheidung

- `common/runtime/`: die schlanke Hauptdatei, acht Module und
  `msconnector_runtime_internal.h` (Feature-Makros, Includes,
  Größenmakros, interne Typen, das Sichtbarkeitsmakro und die 37
  gemeinsamen Prototypen, je definierendem Modul gruppiert).
- `common/tests/run-unit-tests.sh` und `run-runtime-concurrency.sh`:
  übersetzen die Runtime über den Glob `msconnector_runtime*.c`.
- `connectors/haproxy/Makefile`: `RESPONSE_COMPANION_SRCS` nennt die
  neun Übersetzungseinheiten.
- `connectors/lighttpd/build/build_module.sh`: ein Objekt je
  Runtime-Einheit; `build_stock_sidecar.sh`: der Glob plus der private
  Header im Quellnachweis.
- `connectors/{envoy,traefik}/SOURCE_MAP.json` und
  `docs/repository-concept.*.md`: nennen die Runtime-Einheiten.
- Die Konfigurationsreferenz-Beispiele behalten ihre
  Quellmarken `common/runtime/msconnector_runtime.c`: Die Marke benennt
  die Parseroberfläche der Runtime, die der Framework-Leser in beiden
  Layouts aus demselben Präfix erweitert.

## Geänderte Dateien und Tests

- `common/runtime/msconnector_runtime.c` (verschlankt) und acht neue
  Module sowie `msconnector_runtime_internal.h`
- `common/tests/run-unit-tests.sh`, `common/tests/run-runtime-concurrency.sh`
- `connectors/haproxy/Makefile`, `connectors/lighttpd/build/build_module.sh`,
  `connectors/lighttpd/build/build_stock_sidecar.sh`
- `connectors/{envoy,lighttpd,traefik}/SOURCE_MAP.json`,
  `docs/repository-concept.md`, `docs/repository-concept.de.md`
- `reports/audits/change-records/CR-20261212-b9-runtime-modules(.de).md`
- Regenerierte generierte Dateien (Inventar-Bindings, Testarchiv,
  Testauswahl) nach dem Submodul-Pin-Wechsel.

## Befehle und Ergebnisse

| Befehl | Exit-Code | Kompaktes Ergebnis | Run-ID |
| --- | --- | --- | --- |
| gcc/clang je Datei über alle neun Einheiten mit `-Wmissing-prototypes -Wshadow` | 0 | 18 Objekte, keine Warnungen | `b9rt` (`obj/`) |
| `readelf -sW` Originalobjekt gegen Modulobjekte | 0 | default-sichtbare Symbole identisch; 37 versteckt | `b9rt` (`sym-*.txt`) |
| `MODE=all common/tests/run-unit-tests.sh` | 0 | plain und ASan bestanden; SPOP 77 Fälle, Traefik 60 Fälle | `b9rt` (`unit.log`) |
| `common/tests/run-runtime-concurrency.sh` | 0 | PASS inkl. TSan, keine Data Race | `b9rt` (`conc.log`) |
| Builds HAProxy-SPOA, Lighttpd-Modul/Sidecar, Envoy ext_proc + ext_authz, Traefik Connector + Engine-Service | 0 | alle ohne Warnungen gebaut | `b9rt` (`build-*.log`) |
| `nm -D` des gebauten Lighttpd-Moduls | 0 | keiner der 37 gemeinsamen Namen exportiert | `b9rt` |
| Framework: 87 Testdateien gegen dieses Layout | 1 | identisch zu Parent-`master` (44 OK / dieselben 43 Umgebungsfehler) | `b9rt` (`fwtest/verify-new`) |

## Sicherheitsauswirkung

Keine zur Laufzeit: dieselben Funktionen in derselben Reihenfolge. Versteckte
Sichtbarkeit entfernt die gemeinsamen Funktionen aus den dynamischen
Symboltabellen der Connectoren und verengt damit die aufrufbare Oberfläche
ausgelieferter Artefakte. Ein defektes Splitting scheitert abweisend im
Framework-Leser und in den Parent-Builds.

## Dokumentation und Runtime-Evidenz

`docs/repository-concept.*.md` und die Connector-Quellkarten nennen die
Runtime-Einheiten. Ein Host-Laufzeitlauf fand nicht statt; die Builds und
die Common-Unit-/Concurrency-Suiten decken das kompilierte Verhalten ab.

## Nicht ausgeführte Prüfungen

- Die SonarQube-Cloud-Native-Erfassung läuft in der CI dieses PRs mit dem
  Modul-Layout.
- Host-Laufzeitläufe mit lighttpd oder HAProxy.

## Einschränkungen und Restrisiko

- Der versiegelte Traefik-i12-Capture-Vertrag und der Envoy-i12-Inventar-Pin
  pinnen Inhalts-Digests der aktuellen Runtime-Datei; beide werden in einem
  Folgeauftrag über ihre Capture-Pipelines neu generiert (dokumentiert im
  Framework-Change-Record).
- clang mit `-std=c2y` lehnt das glibc-Makro `O_WRONLY` bei der
  Kompilierung je Datei weiter ab, wie auf `master` (bereits bestehend, niedrig).

## Finaler Diff- und Review-Status

Der Diff ist die mechanische Aufteilung plus die Aktualisierung der
Consumer-Builds. Framework #279 verifiziert beide Layouts byteidentisch;
der Submodul-Pin dieses PRs zeigt auf den Framework-Commit, der beide
akzeptiert.
