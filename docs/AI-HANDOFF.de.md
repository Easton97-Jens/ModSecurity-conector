# KI-Übergabe

**Sprache:** [English](AI-HANDOFF.md) | Deutsch

## Stand und Ziel

Stand **2026-12-24 UTC** (Claude Code). Ziel: `master` behält nur die vier
nativen C/C++-Connectoren Apache, NGINX, HAProxy (HTX) und lighttpd mit
`common/`, und die Befunde der C-Prüfung sind korrigiert. Die Korrekturen sind
gemergt. Die Löschungen folgen in eigenen Pull Requests. Danach erhalten alle
vier Connectoren dasselbe sichtbare Verhalten, soweit die Hosts es erlauben.

- Gemergt am 24.12.2026: Parent #595 (`d702b3fc`), Framework #314
  (`90556406`), Framework #316 (`03227e48`) und die Pin-Aktualisierung,
  Parent #604 (`7423095b`).
- Offen: Parent #602 auf dem Branch `claude/remove-retired-paths-20261224`.
- Archiv: Der Branch `master_archiv_20261224` enthält in beiden Repositorys
  jede entfernte Datei.

Vor dem Weiterarbeiten aktuellen Head sowie CI- und Sonar-Status zurücklesen.
Der Eigentümer hat am 24.12.2026 erlaubt, die Pull Requests dieser Aufgabe in
beiden Repositorys zu mergen, sobald CI und Sonar grün sind.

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
[CR-20261222-common-c-findings](../reports/audits/change-records/CR-20261222-common-c-findings.de.md)
und für die Löschungen in
[CR-20261224-remove-retired-paths](../reports/audits/change-records/CR-20261224-remove-retired-paths.de.md).

## Für den PR ausgewählte Änderungen

Parent #602 entfernt eingestellte Dateien zu Envoy, Traefik und SPOE, 15
ungenutzte Common-Module, den Job `connector-parser-fuzz` und alte Change
Records. Framework #316 hat die Tests und Werkzeuge für diese Produkte entfernt.
Keine Änderung an Gitlink oder MRTS.

## Entscheidungen, verworfene Ansätze und offene Arbeit

- Der Apache-Ausgabefilter bleibt vor `mod_headers`. Hinter `mod_deflate`
  würde Phase 4 komprimierte Bodys prüfen.
- Entscheidung des Eigentümers vom 24.12.2026: Jeder Connector soll eine
  Response bis 64 KiB zurückhalten, bis Phase 4 entschieden ist, damit alle mit
  403 antworten. Die README-Dateien beschreiben den heutigen Stand, der sich je
  Host noch unterscheidet.
- Die Branches `ModSecurity-conectoren`, `master2`, `rust` und
  `codex/rust-migration-20261222` nicht ändern.
- `response_companion_transport.c` bleibt in #602, weil der HAProxy-Filter
  `response-companion-socket` weiterhin anbietet. Der Eigentümer hat
  freigegeben, den Companion-Weg in einem späteren Pull Request ganz zu
  entfernen.
- Ebenfalls für spätere Pull Requests freigegeben, jeweils mit Nachweis, dass
  nichts die Dateien braucht: `connectors/_template`, die Go-Werkzeugdateien,
  ungenutzte Common-Quellen und eine kürzere `.gitleaksignore`.
- HTTP/2 und HTTP/3 sind gewünscht, wo der Host sie anbietet.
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

1. CI und Sonar von Parent #602 prüfen und den Pull Request mergen.
2. Das gemeinsame Verhalten in Phase 4 ausliefern, Framework-Änderungen zuerst.
3. Die freigegebenen Löschungen und die Statustabelle in `README.de.md`
   ausliefern.
