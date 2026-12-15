# Change Record: CR-20261215-reviewed-nginx-1-31-11-handoff

**Sprache:** [English](CR-20261215-reviewed-nginx-1-31-11-handoff.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261215-reviewed-nginx-1-31-11-handoff |
| Datum (UTC) | 2026-12-15 |
| Basis-Revision | `5b792d519b28019addab7f87929c31aea5142e20` |

## Motivation und Problemstellung

[Update-submodules-Lauf 49427043548](https://github.com/Easton97-Jens/ModSecurity-conector/actions/runs/49427043548) lehnte den Framework-Candidate `f6db24d6ff9a0dfcc0206f6f6682a733b0fb48d6` beim Abgleich von `NGINX_RELEASE_TAG` mit dem bisher gepinnten Framework `747f3856a10047e7c4e3997fbc2997ab93940b07` ab. Der Candidate definiert konsistent NGINX 1.31.11; der bisherige Full-Smoke-Caller des Parents und das alte Framework definieren noch 1.31.8.

## Akzeptanzkriterien

- Beim exakten Wechsel sowohl die alte Lock-Projektion als auch die vorgeschlagene neue Projektion prüfen; die bestehende Parent-Policy, der Parser für unveränderliche Git-Blobs und die MRTS-Prüfung bleiben erhalten.
- Das ungeschützte manuelle Full-Smoke-Tupel ändert sich nur beim exakten Framework-Revisionspaar; der bestehende Updater synchronisiert weiterhin den Framework-Lock und die übrigen Projektionen.
- Unbekannte Releases, falsche Prüfsummen, fehlende Freigaben, mehrdeutige Zuweisungen und geänderte Provenienz-Policy bleiben verboten. Kein direkter Gitlink-Wechsel und keine Änderung am geschützten Broker im Reparatur-PR.

## Implementierungsentscheidung und Begründung

Ein einmaliges literales Tupel im Parent ist an die exakte alte und neue Framework-Revision gebunden. Der Verifier nutzt weiterhin den Parser des eingecheckten alten Frameworks für die Prüfung der vorgesehenen unveränderlichen Daten. Der Publisher rekonstruiert dieselben Caller-Bytes aus der vertrauenswürdigen Basis. Weder Candidate-Code noch ein generisches NGINX-Quellfeld kommen hinzu. Sollte sich Framework-master vor dem Updater-Lauf ändern, erfordert das neue Commit-Paar eine separate Prüfung.

## Geänderte Dateien

- `ci/lib/reviewed_nginx_transition.py`
- `ci/tools/verify-framework-candidate-contract.py`
- `ci/tools/sync-framework-component-versions.py`
- `ci/tools/test-reviewed-nginx-transition.py`
- `docs/reviewed-version-upgrades.md`, `docs/reviewed-version-upgrades.de.md` und dieser EN/DE-Change-Record.

## Ausgeführte Befehle

In einer isolierten Scratch-Kopie der aus GitHub gelesenen Parent-Quellen (nicht im RTK-Checkout des Operators) war die Python-Syntaxprüfung aller fünf kopierten Module erfolgreich. Die fokussierte Regression `python3 probe/ci/tools/test-reviewed-nginx-transition.py -v` bestand 3/3 Tests. Ein separater Daten-Probe-Lauf (`python3 probe/probe.py`) reproduzierte den ursprünglichen Release-Tag-Konflikt, prüfte die alte und vorgesehene neue Projektion mit den exakten aus GitHub gelesenen Quelldaten und dem alten Parser und lehnte falsche Prüfsumme, falsches Release und fehlende explizite Git-/MRTS-Nachweise ab. Ein weiterer isolierter Probe-Lauf prüfte das Tupel nach der Synchronisierung. Git-Objekt- und MRTS-Lookups wurden durch gespeicherte Blob-Daten bzw. Stubs ersetzt; das ist kein vollständiger Git-Provenienz- oder Actions-Nachweis. Beim ersten Probe-Lauf fehlte eine verschachtelte Action-Fixture, die vor dem Wiederholungslauf gelesen wurde. Das offizielle Upstream-Release-Tag verweist auf `e9b917e3736f8088f5e950cd118a9767760cb3b4`; die Archivprüfsumme stammt aus den konsistenten Framework-Projektionen, nicht aus einem hier unabhängig geladenen und gehashten Archiv.

## Security-Auswirkung

Das generische veränderliche Quellregister bleibt unverändert, der geschützte Broker wird nicht verändert und beliebige Candidate-NGINX-Werte können den freigegebenen Wechsel nicht beeinflussen. Die vollständigen alten und neuen kanonischen Tupel, Provenienz-Flag, Anzahl der Wrapper-Pins, exakte Framework-/MRTS-Prüfungen, Read-only-Validator, Primärbyte-Rekonstruktion und regulären Publisher-Gates bleiben erforderlich.

## Runtime-Evidence

Kein NGINX-Build, nativer WAF-Test, echter Git-/MRTS-Provenienz-Nachweis und kein gehosteter Candidate-Namespace in der Scratch-Umgebung ausgeführt.

## Bekannte Einschränkungen

Operator-RTK und globaler Goal-driven-Skill fehlen in dieser Chat-Umgebung; freigegeben ist ein Draft-PR zur Prüfung. Vollständige Repository-/Sonar-Prüfungen, Prüfung des Upstream-Archivs und der offizielle Updater auf master stehen aus.

## Verbleibende Risiken

Den vollständigen exakten Framework-Diff und das offizielle Upstream-Archiv prüfen, CI und Sonar abschließen und die Integration separat autorisieren. Danach den offiziellen Updater starten und den resultierenden Pin-PR prüfen. Ein späterer, anderer Candidate ist bewusst nicht durch diese Reparatur freigegeben.

## Nicht ausgeführte Prüfungen mit Begründung

Keine lokalen RTK-/Secrets-/vollständigen Repository-Prüfungen des Operators; kein vollständiger gehosteter Updater oder Runtime-Test. Dafür sind die normale Repository-Umgebung und die geprüfte Reparatur auf Parent-master erforderlich.

## Finaler Diff- und Review-Status

Fokussierte Änderungen und Negativkontrollen geprüft; nur Draft. Weder master noch die Framework-/MRTS-Gitlinks werden durch diesen PR geändert.
