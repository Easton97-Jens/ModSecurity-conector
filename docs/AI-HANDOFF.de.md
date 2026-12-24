# KI-Übergabe

**Sprache:** [English](AI-HANDOFF.md) | Deutsch

## Stand und Ziel

Stand **2026-12-23 UTC** (Claude Code). Ziel: `master` behält nur die vier
nativen C/C++-Connectoren Apache, NGINX, HAProxy (HTX) und lighttpd mit
`common/`, und die Befunde der C-Prüfung sind korrigiert. Der erste Schritt
enthält nur Korrekturen. Löschungen folgen in eigenen Pull Requests.

- Parent-Branch: `claude/master-c-findings-20261223`, Basis
  `87d2ba3212f7c21bb7d7ab8c0c213da9d33dc2ef`.
- Framework-Branch: `claude/connector-c-findings-20261223`, Basis
  `c8a56db5ead33bf7e00fdef61e46c768286ab8b9`.

Beide werden als Draft-PR geliefert. Vor dem Weiterarbeiten deren aktuellen
Head sowie CI- und Sonar-Status zurücklesen. Ein Merge ist nicht freigegeben.

## Relevante Komponenten und umgesetzte Arbeit

- Common-Verträge: Der geprüfte Branch `claude/c-findings-20261222` ist
  gemergt.
- Apache: `connectors/apache/src/msc_filters.c` liest einen ungelesenen
  Request-Body vor der Response; `build/apxs-wrapper.in` übersetzt mit `-O2`.
- NGINX: `ngx_http_modsecurity_module.c` bildet Ersatz-Transaktions-IDs, die
  auch nach einem Neustart eindeutig bleiben.
- lighttpd: Der Mapper öffnet Body-Dateien mit `O_CLOEXEC`.
- HAProxy: keine Build-Warnungen, direkte Overlay-Builds funktionieren, und
  drei Beispielkonfigurationen laden wieder.
- Jede Connector-README beschreibt das sichtbare Ergebnis eines Treffers in
  Phase 4.

Fakten, Befehle und Laufzeitergebnisse stehen in
[CR-20261222-common-c-findings](../reports/audits/change-records/CR-20261222-common-c-findings.de.md).

## Für den PR ausgewählte Änderungen

Common, die vier Connectoren, `examples/haproxy/`, die
Apache-Compiler-Anleitung, das Change-Record-Paar und dieses Handoff-Paar.
Keine Änderung an Gitlink, Workflows oder MRTS. Der Framework-PR enthält nur
Testreparaturen.

## Entscheidungen, verworfene Ansätze und offene Arbeit

- Der Apache-Ausgabefilter bleibt vor `mod_headers`. Hinter `mod_deflate`
  würde Phase 4 komprimierte Bodys prüfen.
- Die Ergebnisse von Phase 4 sind je Host dokumentiert und nicht
  vereinheitlicht, weil die Hosts eine Response unterschiedlich lange
  zurückhalten können.
- Die Branches `ModSecurity-conectoren`, `master2`, `rust` und
  `codex/rust-migration-20261222` nicht ändern.
- Offen: Die Liste „behalten / entfernen / unklar“ braucht vor jeder Löschung
  eine Freigabe. Vor der ersten Löschung in beiden Repositorys einen neuen
  Archiv-Branch aus `master` anlegen; `master_archiv` ist veraltet.
- Offen: Die bekannten Einschränkungen der Hosts stehen im Change Record.

## Ausgeführte Prüfungen und Grenzen

| Umfang | Ergebnis und Grenze |
| --- | --- |
| `make -k quick-check` | bestanden; optionaler C17-Lint für NGINX ohne NGINX-Quellen blockiert |
| `common/tests/run-unit-tests.sh`, normal und mit ASan/UBSan | bestanden |
| Builds aller vier Connectoren gegen libModSecurity 3.0.18 | bestanden ohne Projektwarnungen |
| Echte Requests an allen vier Hosts | Apache, NGINX und HAProxy bestanden; lighttpd hat eine bekannte Abweichung bei fehlerhaften Chunks |

HTTP/3, Lasttests und Valgrind liefen nicht. Die Rohdaten liegen im externen
Run-Root `master-c-findings-20261223` und sind nicht committet.

## Aus dem Repository ermittelte Start-, Build- und Testbefehle

Aktuelle `AGENTS.md`, die gerouteten Richtlinien, das Root-`Makefile` und das
gepinnte Framework verwenden. Relevante Prüfungen: `rtk make quick-check`,
`common/tests/run-unit-tests.sh`, `rtk make check-bilingual-docs`,
`rtk make check-doc-links`, `ci/tools/new-change-record.py check` mit dem
Framework im `PYTHONPATH` und `rtk bypass git diff --check`.

## Nächste Schritte

1. Beide Draft-PRs zurücklesen: Head, CI, Reviews und Sonar Quality Gate. Nur
   aufgabeneigene Befunde mit Folge-Commits beheben.
2. Nach Freigabe den Framework-PR mergen und den Pin über den Workflow
   `Update submodules` aktualisieren.
3. Nach Freigabe der Liste die Archiv-Branches anlegen und die Löschungen als
   eigene Draft-PRs vorbereiten.
