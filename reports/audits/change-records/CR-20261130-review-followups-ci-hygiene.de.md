# Change Record: CR-20261130-review-followups-ci-hygiene

**Sprache:** [English](CR-20261130-review-followups-ci-hygiene.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261130-review-followups-ci-hygiene |
| Datum (UTC) | 2026-11-30 |
| Basis-Revision | `0c8252d118b40afe680eab7f5cc88913568b8ba7` |

## Motivation und Problemstellung

Ein Repository-Review nannte die Folgepunkte B1 bis B11. B1 (parallele
Common-Transaktionen, #471), die Apache-2.0-`LICENSE` im Stammverzeichnis
(#467) und die getrennten Budgets für offene und aktive Companions (#469) sind
bereits auf `master`. Diese Änderung übernimmt die begrenzten, rein
Parent-seitigen Teile der übrigen Punkte:

- `msconnector_runtime_destroy()` verwarf das Ergebnis beim Schließen des
  Event-Logs, sodass ein fehlgeschlagenes abschließendes Schließen unbemerkt
  blieb.
- 26 Workflow-Jobs, die auf einem Runner laufen, hatten kein
  `timeout-minutes` (B11).
- Der Dependabot-Eintrag `pip` zeigte auf `/`, wo kein pip-Manifest liegt; das
  einzige ist `ci/requirements/sonar-coverage.txt` (B11).
- Der Workflow für das Fuzzing der Common-HTTP-Header lief nur manuell (B10).
- Zwei interne Netzwerkadressen standen versioniert in `AGENTS.md`, der
  Sonar-Policy und dem EN/DE-Sonar-Analyseleitfaden (B8).
- Der Traefik-Leitfaden sagte nicht, dass eine als vertrauenswürdig behandelte
  Client-Kopie von `X-Forwarded-Uri` die von ModSecurity geprüfte URI bestimmt
  (B4, Dokumentationsteil).

## Akzeptanzkriterien

- Ein von null verschiedenes Ergebnis von `fclose()` in
  `msconnector_runtime_destroy()` schreibt genau eine Zeile
  `msconnector warning:` mit `strerror(errno)` nach `stderr`; das Aufräumen
  läuft ansonsten unverändert weiter.
- Jeder Runner-Job unter `.github/workflows/` hat `timeout-minutes`. Aufrufe
  wiederverwendbarer Workflows behalten ihre Timeouts im aufgerufenen Workflow.
- Der Dependabot-Eintrag `pip` durchsucht `/ci`, dessen Unterverzeichnis
  `requirements/` das pip-Manifest enthält.
- `fuzz-common.yml` läuft zusätzlich täglich auf dem Standard-Branch; der
  manuelle Start und das bestehende Job-Timeout von 5 Minuten bleiben.
- Keine versionierte Datei außerhalb von `modules/` enthält eine Adresse
  `192.168.x.y`.
- Der Traefik-Leitfaden (EN/DE) nennt die Reihenfolge der URI-Auswahl, die
  Antwort `400` bei einem vorhandenen, ungültigen Feld und das Risiko von
  `trustForwardHeader: true`.

## Implementierungsentscheidung und Begründung

- Das Aufräumen hat keinen Fehlerkanal, daher meldet es das fehlgeschlagene
  Schließen des Event-Logs auf `stderr` in derselben Form `msconnector warning:`
  wie die bestehende Warnung zum optionalen späten Safe-Event-Log. Jeder
  Event-Schreibvorgang wird bereits geleert; die neue Zeile betrifft nur ein
  fehlschlagendes abschließendes Schließen.
- Die Timeouts betragen das Drei- bis Fünffache der längsten der letzten drei
  erfolgreichen Laufzeiten je Job (Structure-Jobs: 30 oder 45 Minuten;
  Security-Scans: 10 bis 45 Minuten; Submodul-Validierung: 45 Minuten). Jobs,
  die einen wiederverwendbaren Workflow aufrufen, können kein
  `timeout-minutes` tragen und bleiben unverändert.
- Dependabot verwendet `/ci` statt `/ci/requirements`: Im Unterverzeichnis
  enthält der Dateipfad `requirements` und wird am Namen, nicht nur am Inhalt,
  als pip-Manifest erkannt.
- Der Fuzz-Zeitplan (`23 4 * * *`) verwendet den bestehenden Job unverändert.
- Die internen Adressen sind durch eine neutrale Beschreibung ersetzt; der
  Starter `/usr/local/bin/sonar-with-env` hält die Host-Adresse lokal.
  Pfadliterale wie `/var/tmp/codex/ModSecurity-conector` bleiben, weil der
  Vertrag des Configtest-Treibers und `sonar-native-security.yml` sie
  funktional verwenden.
- Die B4-Codeänderung ist zurückgestellt: Traefik-forwardAuth sendet in der
  Request-Zeile nur seinen Endpunkt, ein Rückfall auf die Request-Zeile würde
  also die falsche URI prüfen. Das Entfernen des Fallbacks `X-Original-Uri`
  würde Framework-Tests ändern, die dieses Feld senden, und braucht eine
  eigene Framework-Änderung.

## Geänderte Dateien

- `common/runtime/msconnector_runtime.c`
- `.github/dependabot.yml`
- `.github/workflows/ci-security-codeql.yml`
- `.github/workflows/ci-security-osv.yml`
- `.github/workflows/ci-security-scorecard.yml`
- `.github/workflows/ci-security-secrets.yml`
- `.github/workflows/ci-security-workflow-lint.yml`
- `.github/workflows/fuzz-common.yml`
- `.github/workflows/protocol-contract.yml`
- `.github/workflows/test-apache.yml`
- `.github/workflows/test-common.yml`
- `.github/workflows/test-full-smoke-sequential.yml`
- `.github/workflows/test-haproxy.yml`
- `.github/workflows/test-lighttpd.yml`
- `.github/workflows/test-nginx.yml`
- `.github/workflows/test-traefik.yml`
- `.github/workflows/update-submodules.yml`
- `AGENTS.md`
- `.codex/context/sonarqube-policy.md`
- `docs/sonarqube-analysis.md`
- `docs/sonarqube-analysis.de.md`
- `connectors/traefik/README.md`
- `connectors/traefik/README.de.md`
- `reports/audits/change-records/CR-20261130-review-followups-ci-hygiene.md`
- `reports/audits/change-records/CR-20261130-review-followups-ci-hygiene.de.md`

## Ausgeführte Befehle

Alle Befehle liefen in einem Task-Worktree mit run-privatem `TMPDIR` und
`RUNNER_TEMP` unter `/var/tmp/codex/ModSecurity-conector/runs/followups-b1-b11-20261130`
und Framework `b8c1f7d68818d6ec539de239950f332688deb9ca`.

| Befehl | Ergebnis |
| --- | --- |
| `gcc` und `clang`, `-std=c17` und `-std=c23`, `-Wall -Wextra -Werror -c common/runtime/msconnector_runtime.c` mit Headern von libModSecurity `v3.0.17` | bestanden, keine Diagnosen |
| `rtk make check-ci-security-contract` (vor und nach den Workflow-Änderungen) | bestanden |
| `lint_workflows.py` (gepinntes actionlint `1.7.12` mit ShellCheck, alle Workflows) | bestanden |
| `zizmor --offline .github/workflows/` (gepinntes run-privates Werkzeug) | bestanden, keine Befunde |
| `run-active-tests.py --group supply-chain` | bestanden |
| `rtk make check-bilingual-docs`, `rtk make check-doc-links` | bestanden |
| `ci/tools/new-change-record.py check` | bestanden (nur Struktur) |
| `git diff --check` | bestanden |

## Security-Auswirkung

- Die Event-Log-Änderung ergänzt eine für Betreiber sichtbare Warnung;
  Request-Entscheidungen, Event-Inhalte und Dateirechte ändern sich nicht.
- Job-Timeouts begrenzen die Runner-Zeit hängender Jobs; Rechte, Trigger,
  Action-Pins und Check-Auswahl ändern sich nicht, außer dem zusätzlichen
  täglichen Fuzz-Trigger, der auf Workflow-Ebene `permissions: {}` und für den
  Job `contents: read` behält.
- Das Entfernen der Adressen verringert interne Netzwerkinformationen im
  öffentlichen Repository. Das Sonar-Verfahren selbst bleibt unverändert.
- Der Traefik-Text dokumentiert eine bestehende Vertrauensgrenze; das
  Dienstverhalten ändert sich nicht.

## Runtime-Evidence

Keine. Der geänderte Runtime-Pfad läuft nur, wenn das Schließen des Event-Logs
beim Aufräumen fehlschlägt; das wurde nicht provoziert. Für diese Änderung lief
kein Host-, Connector- oder Workflow-Lauf.

## Bekannte Einschränkungen

- Der Warnpfad für `fclose()` ist kompiliert, aber nicht ausgeführt.
- Die Timeout-Werte leiten sich aus aktuellen erfolgreichen Laufzeiten ab; ein
  langsamerer Runner kann höhere Werte brauchen.
- Der tägliche Fuzz-Lauf meldet Fehler nur über den GitHub-Workflow-Status.
- Offene Review-Punkte, die diese Änderung nicht abdeckt: B1-Benchmark mit 1
  bis N Threads und ein ThreadSanitizer-Lauf in der CI; B2 an HEAD gebundene
  Readiness-Evidence und die fehlschlagende wöchentliche No-CRS-Baseline der
  fünf Connectoren (Jobs lighttpd und HAProxy); B3 SPDX-Köpfe und
  Änderungsvermerke; B4 konfigurierbare vertrauenswürdige URI-Header (Parent
  und Framework); B5 konfigurierbare Companion-Kapazität, Metrik und
  ratenbegrenzte Log-Zeile; B7 Hinweis im lighttpd-Beispielleitfaden; B9
  erzeugte Berichte als Release-Artefakte und Entfernen der PR-Checklisten
  (offene #462 und #463); B10 Unit-Tests für Common-Runtime und Parser sowie
  Fuzzer für SPOP, das Traefik-Protokoll und den HTTP-Parser der
  Autorisierung; B11 Aufteilen der SPOP-Runtime.

## Verbleibende Risiken

Ein zu knappes Timeout kann einen langsamen, aber gesunden Lauf abbrechen; die
gewählten Reserven machen das unwahrscheinlich. Ob Dependabot das
pip-Manifest erkennt, lässt sich erst nach dem Merge auf dem Standard-Branch
prüfen.

## Nicht ausgeführte Prüfungen mit Begründung

- Lokales Sonar bleibt auf Anweisung des Betreibers ausgesetzt.
- Kein libModSecurity-Linktest, kein Host-Test und keine Connector-Matrix: die
  einzige Produktcode-Änderung ist eine Diagnose beim Aufräumen.
- Der neue Zeitplan und der Dependabot-Pfad laufen auf GitHub erst nach dem
  Merge.

## Finaler Diff- und Review-Status

Der begrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft. Alle
oben genannten lokalen Prüfungen waren erfolgreich. CI, Review und das
Quality Gate von SonarQube Cloud werden am Pull Request ausgelesen; dieser
Record trifft dazu keine Aussage.
