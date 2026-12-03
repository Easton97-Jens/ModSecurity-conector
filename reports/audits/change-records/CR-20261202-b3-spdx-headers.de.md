# Change Record: CR-20261202-b3-spdx-headers

**Sprache:** [English](CR-20261202-b3-spdx-headers.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261202-b3-spdx-headers |
| Datum (UTC) | 2026-12-02 |
| Basis-Revision | `d056959c8c6ee7ff79d816ed6932481c0b58b963` |

## Motivation und Problemstellung

Review-Punkt B3: #467 hat die Apache-2.0-`LICENSE` im Stammverzeichnis
ergänzt, aber keine Quelldatei nannte ihre Lizenz, und von Upstream
abgeleitete Connector-Dateien trugen keinen Hinweis auf ihre Änderung.
Apache-2.0 Abschnitt 4(b) verlangt deutliche Hinweise in geänderten Dateien.
Nach Entscheidung des Nutzers umfasst der Umfang SPDX-Bezeichner plus einen
Upstream-Hinweis, ohne Zeile für einen Rechteinhaber.

## Akzeptanzkriterien

- Alle 313 versionierten C-, C++-, Go-, Python- und Shell-Quellen außerhalb von
  `.codex/`, `modules/`, `reports/`, `examples/`, `docs/` und `licenses/` beginnen mit
  `SPDX-License-Identifier: Apache-2.0`, bei einer Shebang-Zeile direkt danach.
  Go-Dateien erhalten eine Leerzeile, damit der Kopf vor einer
  `//go:build`-Zeile steht und kein Paketkommentar wird.
- Die 15 Quellen, die die Apache- und NGINX-Source-Maps als von Upstream
  abgeleitet führen, sagen zusätzlich „Derived from … and modified for
  ModSecurity-conector“ und verweisen auf `licenses/<connector>/ORIGIN.md` und
  die Source-Map. Abgeleitet heißt: ein `base_path` außerhalb von
  `connectors/` und eine Begründung, die nicht mit „Repo-owned“ oder
  „Parent-owned“ beginnt. Vorhandene Upstream-Copyright-Hinweise bleiben
  unverändert unter dem Kopf.
- `ci/tools/spdx-headers.py --check` läuft in `lint.yml` und schlägt fehl,
  wenn einer Quelle der Kopf fehlt. `--apply` fügt Köpfe ein, ohne eine andere
  Zeile zu berühren.

## Implementierungsentscheidung und Begründung

- Es wird kein Rechteinhaber genannt; maßgeblich bleiben die `LICENSE` im
  Stammverzeichnis und die Upstream-Hinweise.
- Die Prüfung nutzt nur `git ls-files`, sodass nicht versionierte
  Build-Ausgaben nie geprüft werden.
- Framework #219 lässt `check-common-sdk-contract.py` vollständige SPDX-Zeilen
  ignorieren. Ohne diese Änderung wird „Apache-2.0“ in Common-Dateien als
  Apache-Integrationsbezug gelesen. Diese Änderung braucht diese
  Framework-Revision im Pin.
- `ci/run-trusted-framework.py` bekommt keinen Kopf (`DIGEST_PINNED`). Die
  With-CRS-Runtime-Action des Frameworks prüft vor dem Start die exakten Bytes
  per SHA-256 (`1ef4d6fb…`); mit Kopf scheiterte der HAProxy-With-CRS-Job mit
  „projector bootstrap bridge does not match its immutable source digest“.
- Auch `connectors/lighttpd/build/build_stock_sidecar.sh` bekommt keinen Kopf.
  Der Sonar-Native-Build des Frameworks (`build-target.py`) bindet diesen
  Producer per SHA-256 (`66a4df03…`); mit Kopf scheiterte `Native security
  (lighttpd-stock-sidecar)` mit „split adapter canonical producer changed;
  explicit parity review required“.
- Eine Prüfung aller 313 geänderten Dateien fand keine weitere aktive Bindung:
  kein weiterer master-SHA-256 außerhalb der I12-Fixtures und Change Records,
  keine Git-Blob-ID im Framework.
- Auch die historischen I12-Fixtures vom 2026-10-15 halten Quell-Digests fest.
  Sie sind kein Produktvertrag: master weicht bereits davon ab (zum Beispiel
  `connectors/lighttpd/stock_sidecar/stock_sidecar.c` seit #472), daher
  behalten diese Dateien ihren Kopf.

## Geänderte Dateien

- `ci/tools/spdx-headers.py` (neu)
- `.github/workflows/lint.yml`
- 313 Quelldateien unter `ci/`, `common/`, `connectors/` und `scripts/`
  (nur Kopfzeilen: 444 Einfügungen, 0 Löschungen)
- `reports/audits/change-records/CR-20261202-b3-spdx-headers.md`
- `reports/audits/change-records/CR-20261202-b3-spdx-headers.de.md`

## Ausgeführte Befehle

Run-ID `b3-spdx-20261202`; Framework-Kandidat #219 (`b2d5e54a`).

| Befehl | Ergebnis |
| --- | --- |
| `python3 -I ci/tools/spdx-headers.py --check` vor und nach `--apply` | 317 fehlende Köpfe (313 nach Ausschluss der `.codex/`-Steuerebene), danach `ok` |
| `git diff --numstat` | nur hinzugefügte Zeilen |
| Python-AST-Parse aller `.py`; `sh -n` bzw. `bash -n` aller `.sh` | 0 Fehler |
| `go vet ./...` und `gofmt -l` in den vier Go-Modulen | Exit 0, keine Formatänderungen |
| gcc `-std=c17 -Wall -Wextra -Werror -fsyntax-only` für `common/runtime/*.c` und `common/src/*.c` | bestanden |
| `rtk make check-remaining-connectors-c-standards`, `check-common-security-contract`, `check-repository-architecture`, `check-ci-security-contract`, `check-bilingual-docs`, `check-doc-links` | bestanden |
| `rtk make check-common-sdk-contract` mit dem gepinnten Framework | fehlgeschlagen: `'apache' lacks non-integration context` (behoben durch Framework #219) |
| Dieselbe Prüfung mit Framework #219 | bestanden; zwei Mutationen mit echten Serverbezügen scheitern weiterhin |
| `make quick-check` mit Framework #219 (`TEST_ROOT`/`FRAMEWORK_ROOT` darauf gesetzt) | bestanden (Exit 0); ein erster Lauf scheiterte nur, weil sich `lint.yml` während des Laufs änderte (Digest-Neuprüfung des Inventars) |
| CI `Runtime with CRS / no MRTS / haproxy` auf `a68912c9` | fehlgeschlagen: Bridge-Digest weicht ab; behoben durch `DIGEST_PINNED` |
| `sha256sum ci/run-trusted-framework.py` nach der Korrektur | `1ef4d6fb…`, gleich dem Pin der Framework-Action |
| CI `Native security (lighttpd-stock-sidecar)` auf `5dc01cdf` | fehlgeschlagen: Producer-Digest weicht ab; behoben durch `DIGEST_PINNED` |
| `sha256sum connectors/lighttpd/build/build_stock_sidecar.sh` nach der Korrektur | `66a4df03…`, gleich dem Pin in `build-target.py` |
| Framework-Suche nach master-SHA-256 und Git-Blob-ID jeder geänderten Datei | nur die zwei ausgenommenen Dateien sind aktiv gebunden |
| Framework `test_haproxy_evidence_workflow_contract`, `test_haproxy_i12_oracle_fixture` gegen diesen Branch (Framework `865c3bee`) | bestanden |
| archivierter Framework-Test `test_traefik_i12_current_capture` (on demand) | scheitert auch auf master (5 Failures, 4 Errors, alle am veralteten `stock_sidecar.c`-Digest); vorbestehend, nicht Teil der Standard-CI |

## Security-Auswirkung

Keine auf das Produktverhalten. Nur Kopfkommentare.

## Runtime-Evidence

Nicht nötig; keine ausführbare Zeile hat sich geändert.

## Bekannte Einschränkungen

- Build-Dateien ohne Code-Endung (`Makefile*`, `configure.ac`, `*.m4`,
  `config`) tragen keine SPDX-Zeile.
- Offene Pull Requests, die neue Quellen ergänzen, brauchen den Kopf, um den
  neuen Lint-Schritt zu bestehen. Die eigenen PRs #478 und #482 ergänzen ihn
  bereits.

## Verbleibende Risiken

Merge-Konflikte mit anderen offenen Branches, die die ersten Zeilen derselben
Dateien ändern.

## Nicht ausgeführte Prüfungen mit Begründung

- Host-Builds von Apache, NGINX und HAProxy: Ihre C-Prüfungen sind lokal ohne
  Host-Quellen blockiert. Die CI führt sie aus.

## Finaler Diff- und Review-Status

Der begrenzte Parent-Diff wurde vor dem Commit geprüft (nur hinzugefügte Köpfe
plus Werkzeug, Lint-Schritt und dieser Record). CI, Review und das Quality Gate
von SonarQube Cloud werden am Pull Request ausgelesen.
