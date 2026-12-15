# Change Record: CR-20261212-b9-runtime-modules

**Sprache:** [English](CR-20261212-b9-runtime-modules.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261212-b9-runtime-modules |
| Datum (UTC) | 2026-12-12 |
| Basis-Revision | `5de01ac998aed9419a5693b574d1495b8d518723` |

## Motivation und Problemstellung

Review-Punkt B9, zweiter Teil: `common/runtime/msconnector_runtime.c` war auf 5.218 Zeilen gewachsen und wurde als eine Übersetzungseinheit kompiliert. Die Änderung teilt sie in eine Hauptdatei (die private Verzeichnisprüfung und die 21 Helfer, die die Module gemeinsam nutzen) und acht einzeln kompilierte Module — `msconnector_runtime_config.c`, `_engine`, `_events`, `_transaction`, `_response`, `_host_action`, `_companion`, `_completion` — mit gemeinsamem privatem Header `msconnector_runtime_internal.h`. Jeder Funktionskörper behält Text und Quellreihenfolge; der erweiterte Text der Aufteilung ist bis auf eine Ausnahme byteidentisch zur bisherigen Einzeldatei: 37 Funktionen verlieren `static` und erhalten Prototypen mit versteckter Sichtbarkeit (`MSCONNECTOR_RUNTIME_INTERNAL`), damit sie aus den dynamischen Symboltabellen der Connectoren herausbleiben. Framework #279/#291/#296 lehrt beide Layouts zuerst; der Submodul-Pin dieses Zweigs ist aktuell auf master.

Die Änderung betrifft die gemeinsame Runtime aller Connectoren: native Entscheidungen, Ereignisintegrität, Capability-Lebensdauer der Response-Companions, Body-Limit-Zurückweisung, vertraute Provenienz und den Transaktionsvertrag. Die öffentliche Oberfläche (`msconnector_runtime.h`) bleibt unverändert; die gemeinsamen Funktionen bleiben zwischen den Runtime-Modulen intern, und ein defektes Splitting (Modul genannt, aber fehlend; vorhanden, aber ungenannt; privater Header fehlt; leere Datei) scheitert abweisend im Framework-Leser und in den Parent-Builds.

## Akzeptanzkriterien

Alle 231 ehemaligen Funktionskörper sind byteidentisch zur Datei vor der Aufteilung (normalisierter zeilenweiser Diff, 4.725 Zeilen; nur `static` bei gemeinsamen Definitionen entfernt). Die Kompilierung je Datei bleibt sauber unter gcc und clang mit `-Wall -Wextra -Werror -Wconversion -Wmissing-prototypes -Wshadow`. Die Menge default-sichtbarer Symbole der kompilierten Objekte ist identisch zum Ein-Datei-Objekt; `nm -D` eines gebauten Connector-Moduls exportiert keinen der 37 gemeinsamen Namen. Jeder Consumer-Build kompiliert jede Einheit, und die Framework-Tests liefern gegen den Ein-Datei-Parent und dieses Layout byteidentische Ergebnisse.

## Implementierungsentscheidung und Begründung

Die Hauptdatei behält die private Verzeichnisprüfung und die 21 gemeinsamen Helfer; die Module tragen den Konfigurationsparser, Engine-Callbacks und Lebenszyklus, Ereignis-Ausgabe, Transaktionsbeginn/Vertrag/Request-Body, Response-Beobachtung, Host-Aktionen, die Response-Companion-Registry und die Fertigstellung. `msconnector_runtime_internal.h` hält Feature-Makros, Includes, Größenmakros, interne Typen, das Sichtbarkeitsmakro und die 37 gemeinsamen Prototypen je definierendem Modul gruppiert. Consumer-Builds kompilieren jede Einheit: die Common-Unit-Test- und Concurrency-Skripte nutzen den Glob `msconnector_runtime*.c`, das HAProxy-Makefile nennt die neun Einheiten in `RESPONSE_COMPANION_SRCS`, und der Lighttpd-Modul-Build erzeugt ein Objekt je Einheit, während der Stock-Sidecar den privaten Header in seinen Quellnachweis aufnimmt. Quellkarten und Repository-Konzept nennen die Runtime-Einheiten; die Beispiele der Konfigurationsreferenz behalten ihre Runtime-Quellmarken. Versteckte Sichtbarkeit hält die gemeinsamen Funktionen aus den dynamischen Symboltabellen der Connectoren und verengt damit die aufrufbare Oberfläche ausgelieferter Artefakte; die Alternativen (eine Einheit, Unity-Build, `static inline` im Header) lösten B9 nicht oder würden Code duplizieren.

## Geänderte Dateien

- `common/runtime/msconnector_runtime.c` (verschlankt) und die acht neuen Module sowie `msconnector_runtime_internal.h`.
- `common/tests/run-unit-tests.sh` und `common/tests/run-runtime-concurrency.sh`.
- `connectors/haproxy/Makefile`, `connectors/lighttpd/build/build_module.sh`, `connectors/lighttpd/build/build_stock_sidecar.sh`.
- `connectors/envoy/SOURCE_MAP.json`, `connectors/lighttpd/SOURCE_MAP.json`, `connectors/traefik/SOURCE_MAP.json`, `docs/repository-concept.md`, `docs/repository-concept.de.md`.
- `reports/audits/change-records/CR-20261212-b9-runtime-modules.md` und `.de.md`.

## Ausgeführte Befehle

Die gcc/clang-Kompilierung je Datei über alle neun Einheiten mit `-Wmissing-prototypes -Wshadow` erzeugte 18 warnfreie Objekte. `readelf` über das Original und die Modulobjekte zeigt identische default-sichtbare Symbole mit 37 versteckten gemeinsamen Namen. `MODE=all common/tests/run-unit-tests.sh` besteht plain und ASan (SPOP 77 Fälle, Traefik 60 Fälle); `run-runtime-concurrency.sh` besteht inkl. TSan ohne Data Race. HAProxy-SPOA, das Lighttpd-Modul und der Stock-Sidecar, beide Envoy-Binaries und beide Traefik-Binaries bauen ohne Warnungen, und `nm -D` des gebauten Lighttpd-Moduls zeigt keinen gemeinsamen Namensexport. Die Framework-Suite liefert gegen beide Parent-Layouts byteidentische Ergebnisse (44/87 Dateien mit denselben Umgebungsfehlern). Nachweise unter `/var/tmp/codex/ModSecurity-conector/runs/b9rt` (Run-ID `b9rt`).

## Security-Auswirkung

Keine zur Laufzeit: dieselben Funktionen in derselben Reihenfolge. Versteckte Sichtbarkeit entfernt die gemeinsamen Funktionen aus den dynamischen Symboltabellen der Connectoren und verengt damit die aufrufbare Oberfläche ausgelieferter Artefakte. Ein defektes Splitting scheitert abweisend im Framework-Leser und in den Parent-Builds.

## Runtime-Evidence

Die Common-Unit-, Concurrency- und TSan-Läufe und die sechs oben genannten Connector-Builds sind die Runtime-Evidenz dieser Änderung. Ein Host-Laufzeitlauf fand nicht statt; Builds und Suiten decken das kompilierte Verhalten ab. Rohprotokolle unter `/var/tmp/codex/ModSecurity-conector/runs/b9rt` (unit, conc, build-*, sym-*, obj/).

## Bekannte Einschränkungen

Der versiegelte Traefik-i12-Capture-Vertrag und der Envoy-i12-Inventar-Pin pinnen Inhalts-Digests der aktuellen Runtime-Datei; beide brauchen nach dieser Änderung einen Regenerierungslauf über ihre Capture-Pipelines. clang mit `-std=c2y` lehnt das glibc-Makro `O_WRONLY` bei der Kompilierung je Datei weiter ab, wie auf `master` (bereits bestehend, niedrig).

## Verbleibende Risiken

Die Modulliste in der Hauptdatei ist die einzige Quelle der Build-Reihenfolge; der Framework-Leser scheitert bei jeder Abweichung, sodass ein künftiges Modul, das die Liste überspringt, in der CI auffällt. Die oben genannten Capture- und Inventar-Pins bleiben bis zu ihrem Regenerierungslauf driftend.

## Nicht ausgeführte Prüfungen mit Begründung

Die SonarQube-Cloud-Native-Erfassung läuft in der CI dieses PRs mit dem Modul-Layout und wird lokal nicht doppelt ausgeführt. Host-Laufzeitläufe mit lighttpd oder HAProxy wurden nicht ausgeführt; die Builds und die Common-Suiten decken das kompilierte Verhalten ab.

## Finaler Diff- und Review-Status

Der Diff ist die mechanische Aufteilung plus die Aktualisierung der Consumer-Builds; der Submodul-Pin dieses Zweigs ist aktuell auf master (#561/#562). Framework #279/#291/#296 verifiziert beide Layouts byteidentisch.
