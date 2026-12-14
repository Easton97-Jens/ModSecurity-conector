# Change Record: CR-20261214-blocking-hold-defaults

**Sprache:** [English](CR-20261214-blocking-hold-defaults.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-blocking-hold-defaults |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `d02bc178` (master nach #557/#558) |

## Motivation und Problemstellung

Die Request-Body-Hold-Policy (#558) verlangt, dass blocking-fähige ausgewählte Profile den Request-Body bis zum Common-Phase-2-Urteil halten; inkrementelles Senden ist nur bei P4 erlaubt. Bis jetzt hielten HAProxy HTX, Envoy ext_proc und Traefik nativ nur über Opt-in-Modi. Diese Änderung macht den Hold zum Default jedes Blocking-Beispielbündels und seiner Konfigurationsmaschinerie; NGINX und lighttpd halten bereits und brauchen keine Änderung; das Apache-Pre-Forward-Gate bleibt reines Design und bleibt die dokumentierte Lücke.

## Akzeptanzkriterien

- Die Bündel `safe`, `strict` und `all` von Envoy ext_proc rendern den gepufferten Request-Body-Modus von Envoy und teilen der Common-Runtime `request_body_mode=buffered` mit; das `off`-Bündel und der eingebaute Streaming-Ausstieg bleiben `STREAMED`/`streaming`.
- Die eingebaute Envoy-Vorlage defaultet auf `EXT_PROC_REQUEST_BODY_MODE=BUFFERED`; `STREAMED` bleibt für nicht-blockierende Betriebsformen verfügbar.
- Das Envoy-Common-Runtime-Config-Skript honoriert `ENVOY_EXT_PROC_REQUEST_BODY_MODE=streaming|buffered` (Default streaming, bestehende Läufe unverändert).
- Die HAProxy-HTX-Bündel `safe`/`strict`/`all` koppeln `option http-buffer-request` an `request-body-mode buffered`.
- Die Traefik-native-UDS-Bündel `safe`/`strict`/`all` wählen den Pre-Upstream-Hold über ein absolutes privates `requestHoldDirectory`; `off` bleibt ohne Hold.
- Leitfäden, READMEs und die Policy-Tabelle nennen die neuen Defaults und die verbleibende Apache-Lücke.

## Implementierungsentscheidung und Begründung

Bündel-Defaults plus Skript-Moduswahl statt Codeänderung: Die Hold-Modi existieren und sind hostgetestet; die Default-Umstellung der Blocking-Profile übt sie gemäß der Policy aus. Die Framework-Seite (gepufferte Runtime-Harness-Variante mit Receipt-Probe und Übergangs-Konsistenzvertrag) ist in Framework-PR #289 vorbereitet; Parent-CI-Prüfungen, die die Bündel-Body-Modi prüfen, werden grün, sobald dieser PR gemergt ist und der Pin vorrückt.

## Geänderte Dateien und Tests

- `examples/envoy/ext-proc/{safe,strict,all}/envoy.yaml.in` samt `msconnector-runtime.conf`
- `examples/haproxy/{safe,strict,all}/haproxy-htx.cfg`
- `examples/traefik/native-uds/{safe,strict,all}/traefik-dynamic.yaml`
- `connectors/envoy/config/prepare_envoy_ext_proc_config.sh` und `prepare_envoy_ext_proc_runtime_config.sh`
- `connectors/envoy/README.md`/`.de.md`, `connectors/traefik/native_middleware/README.md`/`.de.md`
- `docs/connectors/{envoy,haproxy,traefik}.md`/`.de.md`, `docs/connectors/request-body-hold-policy.md`/`.de.md`
- dieses EN/DE-Change-Record-Paar

Ausgeführte Checks: `bash -n` auf beiden Skripten; `check-bilingual-docs` (Parent-CI-Kopie), `check-repository-path-references`, `check-doc-links`: bestanden; generierte Konfigurationsreferenzen via `generate-connector-config-reference.py --check` als aktuell verifiziert; Framework-`test_logical_connector_all_examples` Materialisierungs- und Request-Body-Hold-Konsistenztests: bestanden gegen diesen Baum.

## Ausgeführte Befehle

Siehe Abschnitt „Geänderte Dateien und Tests“; alle genannten Checks wurden lokal im Task-Worktree ausgeführt und bestanden.

## Security-Auswirkung

Blocking-Profile halten jetzt den vollständigen Request-Body bis zum P2-Urteil; ein P2-Deny lässt das Backend auf den ausgewählten Routen mit null Body-Bytes zurück. Nicht-blockierende Betriebsformen bleiben streambar. Kein Check wird deaktiviert; das Fail-closed-Verhalten der Hold-Modi bleibt unverändert.

## Runtime-Evidence

Die Dokumentationsaktualisierungen sind Quellzustandsaussagen, kein Runtime-Nachweis. Zu dieser Änderung gehört kein neuer Host-Lauf; der gepufferte Envoy-Host-Lauf mit Receipt-Probe braucht die Framework-Harness-Variante (PR #289) und die gepinnte Envoy-Binärdatei und wird nach der Pin-Kette von der CI ausgeführt.

## Bekannte Einschränkungen

Apache erfüllt die Hold-Policy erst mit Implementierung und Host-Verifikation seines Pre-Forward-Gates (Design: `docs/connectors/apache-phase-gate-plan.md`). Der Traefik-Hold bleibt experimentell und verlangt die Bereitstellung des privaten 0700-Spool-Verzeichnisses. Envoy-Puffergröße gegenüber Engine-Limits muss je Einsatz validiert werden. Die Receipt-Probe im Framework-Harness sendet einen Fixed-Length-Body; der Chunked-Body-Fall ist Folgearbeit.

## Verbleibende Risiken

Der Rollout je Connector muss DetectionOnly- und off-Profile streambar halten und darf Hold-Kapazität nicht zu einem stillen Forwarding-Fallback machen. Die generierten Konfigurationsreferenzen und die Capability-Manifeste beschreiben weiterhin die bisherigen Streaming-Defaults, bis ihre Folgende-Updates kommen.

## Nicht ausgeführte Prüfungen mit Begründung

Kein Live-Host-Lauf, keine Framework-Matrix und kein lokaler Sonar-Lauf gehört zu dieser Änderung; SonarCloud läuft im Pull Request. Die Parent-CI-Prüfungen, die die geflippten Bündel lesen, bleiben rot, bis Framework-PR #289 gemergt ist und der Submodule-Pin vorrückt; das ist eine dokumentierte Abhängigkeit, kein unterdrückter Check.

## Finaler Diff- und Review-Status

Entwurf zur Review. Kombinierte Connector-Anpassung; keine Framework-Quellcode-Änderung in diesem Pull Request, keine Workflow-Änderung, keine Evidence-Datei-Änderung.
