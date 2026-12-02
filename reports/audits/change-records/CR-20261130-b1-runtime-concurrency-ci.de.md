# Change Record: CR-20261130-b1-runtime-concurrency-ci

**Sprache:** [English](CR-20261130-b1-runtime-concurrency-ci.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261130-b1-runtime-concurrency-ci |
| Datum (UTC) | 2026-11-30 |
| Basis-Revision | `763757393d7ad60d4fc048bf5552a0821222d773` |

## Motivation und Problemstellung

Review-Punkt B1: #471 hat die prozessweite Engine-Sperre entfernt. Die Review
verlangte einen Benchmark mit 1 bis N Threads und einen ThreadSanitizer-Lauf in
der CI, damit eine zurückkehrende globale Sperre oder ein Data Race auf der
gemeinsamen Runtime und der Event-Kette sichtbar wird. Bisher gab es nur die
deterministische Überlappungsprobe im Framework. Nach Entscheidung des Nutzers
liegen Tests für Common-Code im Parent neben dem Code.

## Akzeptanzkriterien

- `common/tests/runtime_concurrency_bench.c` führt vollständige Transaktionen
  auf einer gemeinsamen Runtime mit echter libModSecurity aus. Der Mix besteht
  aus erlaubter Anfrage mit Response-Body, P1-URI-Block und P2-Body-Block. Er
  läuft mit 1 bis N Threads nach einer ungemessenen Aufwärmrunde. Jede
  Thread-Zahl gibt eine JSON-Zeile mit Fehlern, Durchsatz und Speedup aus. Jede
  unerwartete Entscheidung lässt den Lauf scheitern.
- `common/tests/run-runtime-concurrency.sh` tut Folgendes:
  - baut ein optimiertes und ein `-fsanitize=thread`-Binary;
  - schreibt das JSONL-Event-Log;
  - prüft dessen Hash-Kette und Event-Anzahl;
  - scheitert bei jedem ThreadSanitizer-Bericht.
- `make test-common-runtime-concurrency` führt beide Builds aus.
- `.github/workflows/common-runtime-concurrency.yml` stellt die gepinnte
  libModSecurity bereit und führt das Target mit vier Threads aus. Er läuft
  wöchentlich, manuell und bei Pull Requests, die `common/` ändern.

## Implementierungsentscheidung und Begründung

- Der Harness nutzt nur die öffentliche Common-Runtime-API und ein
  testlokales Transaktionsprofil, in dem jede Phase direkt läuft. Er bindet
  keinen Connector-Code ein, sodass `check-repository-architecture` `common/`
  host-neutral hält.
- Der Durchsatz wird in der Schrittzusammenfassung gemeldet, nicht geprüft:
  geteilte CI-Runner schwanken zu stark für eine stabile Schwelle.
- ThreadSanitizer führt denselben Harness mit bis zu vier Threads und aktivem
  Event-Log aus. Der libModSecurity-Build ist nicht instrumentiert; Races in
  libModSecurity liegen außerhalb des Umfangs.
- Der Workflow folgt dem Muster der Framework-Action:
  1. `setup-python` aus `.python-version` mit `check-latest: false`;
  2. der Interpreter-Vertrag;
  3. `make setup-dev`;
  4. `make prepare-runtime-components` mit `RUNTIME_COMPONENT_TARGET=shared`
     und Snapshot, sodass der Build nie eine System-libModSecurity nutzt.
- Der Runner-Schritt `sysctl vm.mmap_rnd_bits=28` ist die Upstream-Abhilfe für
  ThreadSanitizer-Mapping-Fehler auf Runnern mit hoher ASLR-Entropie.
- Der Job muss im Python-Versionsvertrag des Frameworks gelistet sein
  (Framework-PR #215). Die Gruppen der Parent-`lint.yml` bestehen bereits mit
  dem aktuellen Pin.

## Geänderte Dateien

- `common/tests/runtime_concurrency_bench.c` (neu)
- `common/tests/run-runtime-concurrency.sh` (neu)
- `Makefile`
- `.github/workflows/common-runtime-concurrency.yml` (neu)
- `common/README.md`
- `common/README.de.md`
- `reports/audits/change-records/CR-20261130-b1-runtime-concurrency-ci.md`
- `reports/audits/change-records/CR-20261130-b1-runtime-concurrency-ci.de.md`

## Ausgeführte Befehle

Run-ID `b1-concurrency-20261130`, libModSecurity `v3.0.17` mit gebündeltem PCRE2
aus dem Codex-Cache, gcc und clang auf einem Host mit 16 CPUs.

| Befehl | Ergebnis |
| --- | --- |
| `MODE=bench THREADS=8 TRANSACTIONS=600 sh common/tests/run-runtime-concurrency.sh` (vor dem Aufwärmen) | Exit 0; Speedup 1,82 (2 Threads), 3,74 (4), Plateau bei etwa 12k–14k Transaktionen/s; 14400 verkettete Events |
| `MODE=tsan THREADS=4 TSAN_TRANSACTIONS=60` | Exit 0, kein ThreadSanitizer-Bericht, 400 verkettete Events |
| Mutation: Event-Sperre in einer run-privaten Kopie entfernt, derselbe TSan-Lauf | Exit 66, `ThreadSanitizer: data race … in emit_integrity_chained_event_locked` |
| `THREADS=4 rtk make test-common-runtime-concurrency` (final, mit Aufwärmen) | Exit 0; Benchmark-Speedup 1,95 (2), 2,81 (3), 2,61 (4); TSan ohne Race; Ketten mit 2200 und 440 Events; Schrittzusammenfassung geschrieben |
| `shellcheck common/tests/run-runtime-concurrency.sh` | bestanden |
| `rtk make check-repository-architecture` (nach Entfernen des Connector-Includes) | bestanden |
| SonarQube-Cloud-Befunde `shell:S131`, `shell:S7679` (2) und `c:S1764` aus dem ersten Pull-Request-Lauf | in einem Folge-Commit behoben |
| `rtk make check-ci-security-contract` | bestanden |
| `lint_workflows.py`, `zizmor --offline` auf dem neuen Workflow | bestanden, keine Befunde |
| `run-active-tests.py --check` und die `lint.yml`-Gruppen (inventory, supply-chain, common, protocol) | bestanden (23 Ausführungen) |
| `rtk make check-python-version-contract` | der neue Job wird als nicht gelistet gemeldet, bis Framework #215 gepinnt ist. Eine zweite Meldung zu `reusable-five-connectors-profile.yml` Zeile 254 erscheint auch auf unverändertem `master` |
| `rtk make check-bilingual-docs check-doc-links`, `ci/tools/new-change-record.py check`, `git diff --check` | siehe letzter Abschnitt |

## Security-Auswirkung

Keine auf das Produktverhalten. Der ThreadSanitizer-Lauf erkennt die Klasse
von Regression, die B1 beseitigt hat (gemeinsamer Runtime-Zustand ohne
Synchronisation), wie die Mutationsprobe zeigt.

## Runtime-Evidence

Lokale Common-Runtime mit echter libModSecurity, nebenläufigen Transaktionen
und Event-Log, wie oben aufgeführt. Kein Host-, Connector- oder CRS-Verkehr.
Der Benchmark ist keine Host- oder CRS-Performance-Evidence.

## Bekannte Einschränkungen

- libModSecurity selbst ist nicht mit ThreadSanitizer instrumentiert.
- Der CI-Durchsatz dient nur der Information; keine Speedup-Schwelle lässt den
  Job scheitern.
- Der Workflow baut libModSecurity bei jedem Lauf neu (ohne Cache), was einige
  Minuten dauert.

## Verbleibende Risiken

Races, die mehr als vier Threads oder längere Läufe brauchen, können
unentdeckt bleiben.

## Nicht ausgeführte Prüfungen mit Begründung

- Der Workflow lief noch nicht auf GitHub; er läuft auf diesem Pull Request.
- Der vollständige Python-Versionsvertrag braucht den Pin von Framework #215.
- Lokales Sonar ist auf Anweisung des Betreibers ausgesetzt; SonarQube Cloud am
  Pull Request gilt.

## Finaler Diff- und Review-Status

Der begrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft. CI,
Review und das Quality Gate von SonarQube Cloud werden am Pull Request
ausgelesen; dieser Record trifft dazu keine Aussage.
