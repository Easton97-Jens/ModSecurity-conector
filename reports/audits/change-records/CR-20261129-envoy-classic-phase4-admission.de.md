# Change Record: CR-20261129-envoy-classic-phase4-admission

**Sprache:** [English](CR-20261129-envoy-classic-phase4-admission.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-envoy-classic-phase4-admission |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `252991a5aeb045683d0b0bc14ce44894658a9005` |

## Motivation und Problemstellung

Der klassische Envoy-C-Autorisierungsdienst übergibt Antworten an den privaten MRC1-Observer. Dieser protokolliert späte Interventionen. Die frühere Konfigurationsprüfung akzeptierte `phase4_mode=strict`, bevor das Adapterprofil angewendet wurde.

## Akzeptanzkriterien

Konfigurationsprüfung und Start wenden dieselbe Profilzulassung an. Klassisches MRC1 akzeptiert `off` und `safe` und lehnt `strict` vor der Listener-Erstellung ab. Ein Safe-Hostlauf muss weiterhin Requestkontrolle, P3-Block, P4-Log-only und Cleanup zeigen.

## Implementierungsentscheidung und Begründung

Der gemeinsame Autorisierungseinstieg erzeugt die Runtime und bindet für beide Operationen das Adapterprofil. Der klassische Envoy-Adapter nutzt eine für die Prozesslaufzeit gültige Kopie des Registry-Eintrags mit effektiver Strict-Fähigkeit null. Direktes ext_proc und MSC2 verwenden eigene Konfigurationen.

Für B4 verwendet das klassische Envoy-Profil das HTTP-Request-Target zur URI-Prüfung. Die HTTP-Autorisierungsvorlage des Frameworks erhält Envoys Pfad und Query. Für die Sichtbarkeit von Headern gilt die Weiterleitungskonfiguration.

## Geänderte Dateien

- `common/runtime/http_authorization_service.c`
- `connectors/envoy/src/envoy_ext_authz_service_main.c`
- `docs/connectors/envoy.md` und `docs/connectors/envoy.de.md`
- Dieser Change Record und sein englisches Gegenstück

## Ausgeführte Befehle

- `rtk make build-envoy` mit privatem Buildroot und gepinntem ModSecurity-3.0.17-SDK endete erfolgreich.
- Das gebaute Binary lieferte bei `--check-config` für `off` und `safe` Exit 0, für `strict` Exit 1. Der Strict-`--serve`-Aufruf meldete die Profilablehnung mit Exit 1, während der Test den angeforderten Port hielt.
- Der native Framework-Runner `run_envoy_connector_runtime.sh` lief mit explizitem Framework-Root, privatem Socketverzeichnis, Safe-Response-Fixture und neu gebautem Dienst. Exit 0.

Der Folgepatch verwendet die bestehende Diagnose der Profilzulassung ohne zusätzlichen Runtime-Aufruf. Beide separaten Autorisierungs-Timeout-Tests des gepinnten Frameworks für unvollständige Header und Body wurden erfolgreich gelinkt und bestanden.

## Security-Auswirkung

Ein nicht unterstützter Strict-Wert scheitert vor Verkehr mit geschlossener Fehlerbehandlung. Die unabhängige Zulassungsprüfung bindet den Fehler an die Profilfähigkeit vor der Listener-Erstellung. Der Safe-Smoke prüfte die vorhandenen privaten UDS- und Fail-closed-Hostkontrollen.

Der HTTP-Autorisierungseinstieg meldet Fehler beim Erzeugen der Runtime mit festen Diagnosen. Die Meldung nennt den Adapter und die Fehlerphase.

## Runtime-Evidence

Der Safe-Host lieferte 200 für Allow, 403 für P1 und P3 sowie 200 für P4 mit korrelierten Response-Phasenereignissen. Der UDS-Preflight bestand und der Harness beendete seine Prozesse. Der Smoke führt `response_body_verified=false` und `production_ready=false`. Die genaue lokale Lauf-ID lautet `e06-final.uMbjXZjm`.

Nach B4 bestanden der Build und der reguläre native Safe-Smoke erneut. Ein separater Loopback-Kontrolllauf mit exakter Pfad-und-Query-Regel ergab HTTP 403 für das passende Request-Target und HTTP 200 für den erlaubten Request. Beide Läufe räumten Prozesse und private Sockets auf. Die Belege liegen unter `e06-final.uMbjXZjm/b4`.

## Bekannte Einschränkungen

Die Änderung qualifiziert die klassische MRC1-Zulassung und deren Safe-Smoke. HTTP/1.1-Strict-Clientwirkungen und P4-Precommit für leere Antworten bei direktem ext_proc und MSC2 besitzen eigene Hostresultate.

Bei klassischer HTTP-Autorisierung müssen `http_service.path_prefix` und `http_service.path_override` ungesetzt sein, damit der Downstream-Pfad samt Query ankommt.

## Verbleibende Risiken

Andere HTTP-Autorisierungsaufrufer verwenden den gemeinsamen Einstieg ebenfalls. Ihre jeweiligen Adapter bestimmen weiterhin die Profilfähigkeiten.

## Nicht ausgeführte Prüfungen mit Begründung

Repository-weite CI und lokaler Sonar lagen außerhalb dieser Validierung. Der Betreiber hat lokalen Sonar ausgesetzt.

## Finaler Diff- und Review-Status

Lokal im isolierten Parent-Checkout gegen `0c2698a2f75993510be85403827524f3d1958b77` geprüft. Veröffentlichung steht aus.
