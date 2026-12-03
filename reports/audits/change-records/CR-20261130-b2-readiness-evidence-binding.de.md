# Change Record: CR-20261130-b2-readiness-evidence-binding

**Sprache:** [English](CR-20261130-b2-readiness-evidence-binding.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261130-b2-readiness-evidence-binding |
| Datum (UTC) | 2026-11-30 |
| Basis-Revision | `48407429d730f151bf299dff368f668a658bd5f7` |

## Motivation und Problemstellung

Review-Punkt B2: `reports/current/readiness.md` und `core-completion.md` melden
PASS für alle sechs Hosts aus dem Lauf
`six-connectors-core-final-20260712T164725Z-e16e7f1`. Seit dieser
Evidenz-Revision haben 100 Commits `common/` oder `connectors/` geändert, ohne
dass die Berichte das sagten. Nichts hinderte Leser daran, die PASS-Zeilen als
Evidence für den aktuellen `master` zu lesen.

## Akzeptanzkriterien

- Die vier aktuellen Berichte (`readiness` und `core-completion`, EN/DE) tragen
  denselben maschinenlesbaren Stempel mit Evidenz-Revision, den Tree-IDs von
  `common/` und `connectors/` zu dieser Revision und `status=stale`.
- Jeder Bericht zeigt den Lauf, die vollständige Evidenz-Revision mit Datum und
  einen sichtbaren Veraltet-Status; die Kernspalte im Readiness-Bericht nennt
  `e16e7f1`.
- `ci/tools/check-readiness-evidence.py` schlägt fehl, wenn ein Stempel fehlt,
  doppelt vorkommt oder sich zwischen den Berichten unterscheidet, wenn
  `status=stale` ohne sichtbaren Status steht und wenn `status=current` nicht
  mehr zum ausgecheckten Tree von `common/` oder `connectors/` passt.
- `lint.yml` führt die Prüfung bei jedem Pull Request und Push aus.

## Implementierungsentscheidung und Begründung

- Die Prüfung vergleicht die Git-Tree-IDs von `HEAD:common` und
  `HEAD:connectors` mit den festgehaltenen IDs. Diese IDs sind im flachen
  `actions/checkout`-Klon von `lint.yml` vorhanden; Historie wird nicht
  benötigt.
- Landet eine Produktänderung bei `status=current`, muss der nächste Pull
  Request einen neuen Evidenzlauf festhalten oder auf `status=stale` wechseln.
  Das ist die Regel „ersetzen oder als veraltet markieren“ aus B2, ohne
  generierten Bericht.
- Die festgehaltenen Tree-IDs sind `56db71e31774a0d90ecdebb6bbe6e4ab928d8637`
  (`common/`) und `a502e5560254a552d02540ab82c591f02a8a9954` (`connectors/`) bei
  `e16e7f1ac5bb43e087f5edde88ce4f4f9ffd3edf`.
- Ein geplanter Kernlauf über sechs Hosts kommt hier nicht hinzu: Der
  ausgewählte Kern braucht gepatchte Hosts und die geschützten NGINX-Runner.
  Der wöchentliche No-CRS-Workflow `all-connectors-no-crs.yml` über fünf Hosts
  bleibt das regelmäßige Laufzeitsignal für `master`; sein lighttpd-Fehler wird
  in einer eigenen Framework-Änderung behoben.

## Geänderte Dateien

- `ci/tools/check-readiness-evidence.py` (neu)
- `.github/workflows/lint.yml`
- `reports/current/readiness.md`
- `reports/current/readiness.de.md`
- `reports/current/core-completion.md`
- `reports/current/core-completion.de.md`
- `reports/audits/change-records/CR-20261130-b2-readiness-evidence-binding.md`
- `reports/audits/change-records/CR-20261130-b2-readiness-evidence-binding.de.md`

## Ausgeführte Befehle

Run-ID `b2-readiness-20261130`, Framework `b8c1f7d68818d6ec539de239950f332688deb9ca`.

| Befehl | Ergebnis |
| --- | --- |
| `python3 -I ci/tools/check-readiness-evidence.py` auf dem Worktree | Exit 0 (`status=stale`) |
| Szenario-Repository: ausgelieferter Veraltet-Stempel / aktuell mit passenden Trees / aktuell nach Änderung an `common/` / veraltet ohne sichtbaren Status / abweichende Stempel / fehlender Stempel | Exit 0 / 0 / 1 / 2 / 1 / 2 wie vorgesehen |
| `git rev-list --count e16e7f1..48407429 -- common connectors` | 100 |
| `rtk make check-ci-security-contract` | bestanden |
| `lint_workflows.py` (actionlint + ShellCheck), `zizmor --offline .github/workflows/lint.yml` | bestanden, keine Befunde |
| `run-active-tests.py --group supply-chain` | bestanden |
| `rtk make check-bilingual-docs`, `rtk make check-doc-links` | bestanden |
| `rtk make check-remaining-connectors-claim-policy` | bestanden |
| `rtk make check-six-connector-core-completion` | nicht ausführbar: braucht `NO_CRS_RUN_ID` und die Rohartefakte des Laufs |
| `ci/tools/new-change-record.py check`, `git diff --check` | bestanden |

## Security-Auswirkung

Keine auf das Produktverhalten. Die Änderung verhindert, dass veraltete
Runtime-Evidence als aktuell dargestellt wird.

## Runtime-Evidence

Keine erhoben. Die Änderung markiert vorhandene Evidence als veraltet; sie fügt
keine Runtime-Evidence hinzu und ersetzt keine.

## Bekannte Einschränkungen

- Die Prüfung bindet Evidence an die ganzen Trees `common/` und `connectors/`;
  auch eine reine Dokumentationsänderung in diesen Verzeichnissen macht
  `status=current` ungültig.
- Einen neuen Lauf festzuhalten, erfordert weiterhin eine Person oder einen
  Agenten, der den Stempel aktualisiert.

## Verbleibende Risiken

Die PASS-Zeilen bleiben für die veraltete Revision sichtbar. Wer die
Statustabelle überspringt, kann sie weiterhin falsch lesen.

## Nicht ausgeführte Prüfungen mit Begründung

- `check-six-connector-core-completion`: braucht die Rohartefakte eines
  Evidenzlaufs, die es für die aktuelle Revision nicht gibt.
- Kein neuer Kernlauf: außerhalb dieser Änderung.

## Finaler Diff- und Review-Status

Der begrenzte Parent-Diff wurde vor dem Commit Datei für Datei geprüft. CI,
Review und das Quality Gate von SonarQube Cloud werden am Pull Request
ausgelesen; dieser Record trifft dazu keine Aussage.
