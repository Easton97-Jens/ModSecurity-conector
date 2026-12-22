# Nativen Framework-Versionsabgleich ermöglichen

**Sprache:** [English](CR-20261222-native-pin-sync.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261222-native-pin-sync |
| Datum (UTC) | 2026-12-22 |
| Basis-Revision | 8a42a3b54c38c73fb5b95d16039f5d1cb74de020 |

## Motivation und Problemstellung

Der Synchronisierer verlangte weiterhin entfernte Envoy-Produktdateien und nicht vorhandene Workflow-Projektionen. Dadurch konnten native Framework-Quelldaten nicht übernommen werden.

## Akzeptanzkriterien

Common-Daten des Frameworks 412e200b und den nativen Bereinigungskandidaten akzeptieren; atomare Änderungen, Rollback, Pfad-Ownership und Kandidatenvalidierung erhalten; Framework-Gitlink und Versionspins unverändert lassen.

## Implementierungsentscheidung und Begründung

Nur entfernte Envoy-Quell- und Projektionsfelder sowie nicht vorhandene Envoy-, Traefik- und Open-Connector-Workflow-Projektionen aus den festen Registern entfernen. Allowlisten für Kandidatenprüfung und Reviewed-Handoff bleiben synchron. Dies ist die unabhängige Voraussetzung für die separate Framework-Bereinigung und die abhängige Parent-Bereinigung.

## Geänderte Dateien

`ci/tools/sync-framework-component-versions.py`, `ci/tools/verify-framework-candidate-contract.py`, `ci/tools/prepare-reviewed-framework-handoff.py` und dieser gepaarte Nachweis.

## Ausgeführte Befehle

`rtk bypass "$FRAMEWORK_PYTHON" -P -m unittest -v modsecurity_connector_tests.test_update_framework_versions modsecurity_connector_tests.test_verify_framework_candidate_contract modsecurity_connector_tests.test_prepare_reviewed_framework_handoff`: 102 Tests bestanden mit den geprüften nativen Framework-Fixtures. Beide Aufrufe von `sync-framework-component-versions.py --validate --framework-common <run-owned-common-copy>` bestanden mit `changed=[]`, einmal für aktuelle und einmal für künftige Daten. Ruff F821/F822/F823 und `git diff --check` bestanden.

## Security-Auswirkung

Native Eingaben unterliegen weiterhin dem abgeschlossenen Parser, offizieller Provenienz, Quell-Ownership, atomarem Austausch, Erkennung gleichzeitiger Änderungen und Rollback. Das Entfernen eines ungenutzten Feldes führt keinen unregistrierten Quelltext aus.

## Runtime-Evidence

Diese Voraussetzung ändert keinen Host-Laufzeitcode. Die lokalen Tests belegen das Verhalten des Synchronisierers; sie belegen weder Connector-Laufzeit noch gehostete Abnahme des aktuellen Heads.

## Bekannte Einschränkungen

Die 102 Tests nutzten die separaten nativen Framework-Bereinigungsfixtures. Daraus folgt nicht, dass der Bereinigungscommit bereits der ausgewählte Parent-Gitlink ist.

## Verbleibende Risiken

Framework-Bereinigung und dedizierter Submodule-Update-Workflow bleiben separate Auslieferungsschritte. CI und Quality Gate des aktuellen Heads müssen vor der Integration bestehen.

## Nicht ausgeführte Prüfungen mit Begründung

Für diese reine Updater-Voraussetzung wurde keine neue Hostmatrix ausgeführt. Die Live-Kompatibilität mit der aktuellen Bibliothek wird bei der abhängigen Bereinigung mit den tatsächlich geprüften nativen Quellen dokumentiert.

## Finaler Diff- und Review-Status

Die drei Quelldiffs und die ausdrücklich erfassten fünf Dateien wurden geprüft. Als PR #582 hochgeladen. Der erste CI-Lauf meldete das Recordformat; diese Revision ergänzt die geforderten zweisprachigen Abschnitte und die Identitätstabelle. Erneute Prüfungen des aktuellen Heads stehen aus.

