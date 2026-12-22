# Nativen Framework-Versionsabgleich ermöglichen

**Sprache:** Deutsch | [English](CR-20261222-native-pin-sync.md)

Wenn die Framework-Quelldaten Envoy nicht mehr deklarieren, muss der Parent-Synchronisierer die Eingaben der vier nativen Connectoren weiterhin akzeptieren. Das feste Quellregister und die Allowlisten für Kandidatenprüfung und Handoff enthalten den entfernten Envoy-Eintrag samt Projektion nicht mehr. Nicht vorhandene Envoy-, Traefik- und alte Open-Connector-Workflow-Projektionen entfallen. Atomarer Austausch, Rollback, Pfad-Ownership, Kandidatenparser und Prüfungen des unveränderlichen Callers bleiben wirksam.

Diese unabhängige Voraussetzung akzeptiert sowohl die aktuellen Framework-Common-Daten aus 412e200b6950bdaa5b79e75a641415056f138f17 als auch den nativen Bereinigungskandidaten. Framework-Gitlink und Versionspins werden nicht verändert. Framework-Bereinigung und abhängige Parent-Bereinigung werden separat geliefert.

Validierung: 102 gezielte Tests für Synchronisierer, Kandidatenprüfung und Reviewed-Handoff bestanden mit den geprüften nativen Framework-Testfixtures. Die CLI-Validierung unveränderlich eingelesener Kopien der aktuellen und künftigen Common-Daten bestand ohne Änderungen. Daraus folgt nicht, dass der Bereinigungskandidat bereits die ausgewählte Framework-Revision des Parent ist. CI und Quality Gate des aktuellen PR-Heads bleiben vor der Integration erforderlich.
