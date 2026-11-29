# Change Record: CR-20261129-haproxy-framework-pin

**Sprache:** [English](CR-20261129-haproxy-framework-pin.md) | Deutsch


## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-haproxy-framework-pin |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `9166e4efc8b4c08dd1f06a621164df91f9f3505d` |

## Motivation und Problemstellung

Die zusammengeführten Framework-Korrekturen aus PR #208 müssen für die Parent-HAProxy-Prüfungen verfügbar sein. Bisher ausgewählt war `0c065dc6ae6a5bb3f0584e15695eb70305d2b6df`; neu ausgewählt ist der zusammengeführte Framework-master `b8c1f7d68818d6ec539de239950f332688deb9ca` mit PR #208 und PR #211.

## Akzeptanzkriterien

Framework-Gitlink, Revisions-Lock und registrierte Workflow-Referenzen müssen denselben unveränderlichen Kandidaten auswählen; native Synchronisierung und Kandidatenvertragsprüfungen müssen bestehen. MRTS `488e75388d917615feecab91650c3278b9c78b1e` bleibt erhalten. Fokussierte Pin-Verträge und Parent-Kompatibilität vor Auslieferung prüfen.

## Implementierungsentscheidung und Begründung

Der Parent-native Synchronisierer verwendet die eingecheckte Kandidatendatei `ci/lib/common.sh` ausschließlich als Daten. Sein festes Register aktualisiert Lock und 22 Workflows. Komponentenversionen bleiben gleich. Framework-, MRTS-, Connector- und Common-Quellcode werden nicht geändert.

## Geänderte Dateien

`modules/ModSecurity-test-Framework`, `ci/tooling/project-versions.lock.json`, 22 registrierte `.github/workflows/*.yml`-Projektionen und dieses englisch/deutsche Change-Record-Paar. Die erzeugten Workflow-Referenzen ändern ausschließlich den Framework-SHA.

## Ausgeführte Befehle

Alle Befehle laufen über `rtk bypass` im isolierten Parent-Arbeitsbaum. Der Framework-Interpreter ist `/var/tmp/codex/ModSecurity-conector/venvs/framework/bin/python`. Nativ bestanden `sync-framework-component-versions.py --validate`, `--sync`, `--check` und `--verify-primary --base 924f4ebe42e8eddf8a09b93a89d63f31e8e5e22b` mit explizitem Kandidaten-SHA, Objekt-Root und extrahierter Common-Datei. `verify-framework-candidate-contract.py` bestand vor und nach der Synchronisierung. Detaillierte Abschlusslogs liegen unter `/var/tmp/codex/ModSecurity-conector/runs/chat05-parent-pin-20261129`.


Parent-nativ bestand `make check-project-versions check-active-inventory check-haproxy-common-adoption check-haproxy-c-standard-wiring`. `make check-bilingual-docs check-doc-links`, `ci/tools/new-change-record.py check` und `git diff --check` bestanden. In den ersten Setup-Versuchen fehlten PyYAML im System-Python, das Framework-Objektrepository am festen Pfad, ein explizites Testprofil oder ein vorhandenes Testausgabeverzeichnis; die korrigierten Aufrufe verwenden den bestehenden Framework-Interpreter, den abgelösten Kandidatenarbeitsbaum, Profil `h1` und ein externes Ausgabeverzeichnis.


Die fokussierte Framework-Pin-Validierung bestand: `test_framework_revision_pins`, `test_update_framework_versions`, `test_verify_framework_candidate_contract`, `test_validate_submodule_candidate_state` und `test_update_submodules_local_git`: 130 Tests, 212.463 Sekunden, OK. Die Tests liefen mit explizitem `CONNECTOR_TEST_PROFILE=h1`, `ON_DEMAND_TESTS=1`, externem Ausgabe-Root und dem bestehenden Framework-Interpreter.

## Security-Auswirkung

Dies aktualisiert eine unveränderliche Test-/Tooling-Abhängigkeit ohne Änderung der Laufzeitkontrollen. MRTS bleibt gepinnt. Der Benutzer hat lokale Sonar-Ausführung ausgenommen; bestehende CI-Sicherheitsprüfungen und die Forderung nach null offenen neuen SonarQubeCloud-Issues am aktuellen Head bleiben vor dem Merge verbindlich.

## Runtime-Evidence

Für diesen Pin wurde kein neuer Host-Lauf ausgeführt. Statische Prüfungen und Unit-Tests belegen ausschließlich ihre geprüften Verträge; die vollständige HTX-/SPOP-Profilabnahme bleibt separat.

## Bekannte Einschränkungen

Dieser Bericht behandelt nur die Parent-Pin-Integration. Separate Host-Laufzeitkorrelation, vollständiges `test-active`, CRS-Ausführung und verbleibende HAProxy-Profilabnahme werden hier nicht bestätigt.

## Verbleibende Risiken

CI und SonarQubeCloud haben diesen Parent-Branch noch nicht bewertet. Auslieferung und Merge hängen weiterhin von Prüfungen am aktuellen Head ab. Die unabhängigen Traefik-Änderungen aus Framework-PR #211 sind enthalten, weil der ausgewählte SHA der tatsächlich zusammengeführte Framework-master ist.

## Nicht ausgeführte Prüfungen mit Begründung

Host-Builds, Host-Lifecycle-Läufe, vollständiges `test-active`, CRS und lokales Sonar wurden nicht ausgeführt: Dies ist eine Tooling-Pin-Aktualisierung; lokales Sonar wurde vom Benutzer ausgenommen. Daraus folgt keine Laufzeitabnahme.

## Finaler Diff- und Review-Status

Die nativ erzeugten Projektionen wurden gegen die vertrauenswürdige Parent-Basis geprüft. Die lokale Änderung bleibt während der Vorbereitung unveröffentlicht; Parent-PR, CI-Ergebnis und Merge werden nicht behauptet.


Abgleich der Auslieferungsbasis: Parent-master wechselte vor dem Upload durch PR #470 auf `9166e4efc8b4c08dd1f06a621164df91f9f3505d`. Ein regulärer Merge integrierte ihn und erhielt den ursprünglichen Pin-Commit sowie die vorgelagerten Traefik-Änderungen. Die Identitätstabelle nennt diese finale Auslieferungsbasis; die ursprüngliche Validierungsbasis war `924f4ebe42e8eddf8a09b93a89d63f31e8e5e22b`. Der finale PR-Diff gegen `9166e4efc8b4c08dd1f06a621164df91f9f3505d` enthält weiterhin ausschließlich die 26 Pin-/Berichtspfade.


Nach dem regulären Merge bestanden native Primärverifikation gegen Auslieferungsbasis `9166e4efc8b4c08dd1f06a621164df91f9f3505d` und Kandidatenvertrag. Parent-Projektversionen, aktives Inventar, HAProxy-Common-Adoption/C-Standard-Verdrahtung, Traefik- und lighttpd-Common-Adoption, zweisprachige Dokumentation, Pfadreferenzen, Dokumentlinks und Change-Record-Prüfungen bestanden erneut. Der Capability-Collector bestand für 6 Connectoren und 60 Fähigkeiten; seine 19 Unit-Tests bestanden in 4.405 Sekunden. Der erste Aufruf wies eine unpassende Revision zurück; der korrigierte Aufruf verwendete den tatsächlichen Merge-HEAD. Die finale Umfangsprüfung bestätigte exakt 26 Pfade gegen die neue Basis mit ausschließlich SHA-Ersetzungen in erzeugten Dateien und unverändertem MRTS.
