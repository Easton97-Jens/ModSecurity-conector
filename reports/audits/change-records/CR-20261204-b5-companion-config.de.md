# Change Record: CR-20261204-b5-companion-config

**Sprache:** [English](CR-20261204-b5-companion-config.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261204-b5-companion-config |
| Datum (UTC) | 2026-12-04 |
| Basis-Revision | `483e0813e8d288c899dda3144bb4f335941061bb` |

## Motivation und Problemstellung

Review-Punkt B5: Die Response-Companion-Registry der Dienste Envoy ext_authz
und Traefik ForwardAuth hatte Limits zur Übersetzungszeit (64 ausstehende
Übergaben, 128 Einträge) und in jedem Dienst ein TTL-Makro von 30 Sekunden.
Ohne Neubau konnte ein Betreiber die Registry weder an die Last eines Hosts
anpassen noch die Lebensdauer nicht abgeholter Übergaben verkürzen.

## Akzeptanzkriterien

- Drei Common-Runtime-Schlüssel wählen die Limits und die TTL:
  `response_companion_pending_limit` und `response_companion_total_limit`
  (je 1 bis 1024, Pending nicht über dem Gesamtlimit) sowie
  `response_companion_ttl` (1000 bis 600000 ms). Ohne sie gelten die bisherigen
  Werte: 64, 128 und 30000 ms.
- Ungültige Werte und ein Pending-Limit über dem Gesamtlimit, in beliebiger
  Schlüsselreihenfolge, lassen die Runtime-Konfigurationsprüfung scheitern.
- Die Registry setzt die konfigurierten Limits durch, meldet sie in ihrer
  Statistik und in der begrenzten Warnzeile und greift nie über das
  übersetzte Maximum hinaus auf Speicher zu.
- Beide Dienste wenden die Schlüssel an; ihre eigenen TTL-Makros entfallen.
- Die Konfigurationsreferenz dokumentiert die Schlüssel auf Englisch und
  Deutsch.

## Implementierungsentscheidung und Begründung

- Der Registry-Speicher ist für das übersetzte Maximum von 1024 Einträgen
  ausgelegt. `pending_limit` und `total_limit` liegen in der Registry; jede
  Schleife ist durch `min(total_limit, maximum)` begrenzt. Beide Dienste halten
  die Registry im statischen Speicher, das größere Array (etwa 188 KB) landet
  also nicht auf einem Stack.
- `msconnector_runtime_response_companion_registry_configure()` ändert die
  Limits nur bei einer leeren, laufenden Registry. Limits außerhalb des
  Bereichs oder widersprüchliche Limits weist sie mit `INVALID_CONFIG` ab, eine
  belegte Registry mit `PHASE_SEQUENCE` und eine Registry im Shutdown mit
  `RUNTIME_UNAVAILABLE`; die Limits bleiben in jedem Fall unverändert.
- Die Dienste lesen TTL und Limits beim Initialisieren des Companion über neue
  Runtime-Accessoren. Sie konfigurieren die Registry vor der ersten Übergabe.
  Das MRC1-Worker-Limit folgt dem Gesamtlimit plus 16 (144 mit den
  Standardwerten).
- Die Runtime-Schlüssel folgen dem bestehenden Parser-Muster (`assign_*`-Kette,
  schlüsselübergreifende Prüfung in `validate_runtime_limits`).
- Die Konfigurationsreferenz stammt aus dem Framework-Renderer. Dieser kennt die
  Schlüssel durch eine separate Framework-Änderung
  (`CR-20261204-b5-response-companion-keys` im Framework, gemergt als
  `4d49db8178d8707d44a2ece8c5e9388cdc51bd2b`). Dieser Pull-Request übernimmt
  diese Framework-Revision über das eigene Submodul-Update (#509) aus `master`,
  wie es für Framework-Abhängigkeiten vorgeschrieben ist; er ändert keinen
  Gitlink.

## Geänderte Dateien

- `common/runtime/msconnector_runtime.c`, `common/runtime/msconnector_runtime.h`
- `common/runtime/response_companion_transport.c`
- `connectors/envoy/src/envoy_ext_authz_service_main.c`,
  `connectors/envoy/src/envoy_ext_authz_response_companion.h`
- `connectors/traefik/src/traefik_forwardauth_service_main.c`,
  `connectors/traefik/src/traefik_forwardauth_response_companion.h`
- `common/tests/runtime_companion_capacity_test.c`,
  `common/tests/run-unit-tests.sh`
- `examples/common/common-connector-configuration.md` (EN/DE) und
  `reports/connector-configuration-inventory.json` (erzeugt)
- `common/docs/transaction-phase-contract.md` (EN/DE), `common/README.md`
  (EN/DE), `docs/connectors/envoy.md` (EN/DE), `docs/connectors/traefik.md`
  (EN/DE)
- `reports/audits/change-records/CR-20261204-b5-companion-config.md` (EN/DE)

## Ausgeführte Befehle

- `make test-common-unit` mit der gepinnten libModSecurity, GCC: normaler und
  ASan-/UBSan-Build bestehen. Der Kapazitätstest deckt die Standardlimits, die
  konfigurierten Limits 3/5 und 512/1024 (der gesamte Speicher), die Regeln von
  `configure()` und die Runtime-Schlüssel mit ihren Grenzen ab.
- Die Dienste Envoy ext_authz und Traefik ForwardAuth sowie alle Common-Quellen
  mit GCC und Clang übersetzt (`-std=c17 -Wall -Wextra -Werror -Wconversion`)
  und gegen die gepinnte libModSecurity gelinkt.
- Beide Dienst-Binaries mit `--check-config`: Standardwerte, 8/16/5000 und
  1024/1024/600000 sind gültig; Pending über dem Gesamtlimit, eine TTL von 999
  und ein Gesamtlimit von 1025 sind ungültig.
- `ci/tools/generate-connector-config-reference.py`, danach
  `make check-connector-config-reference`: bestanden (`common=24`) mit der
  Framework-Änderung.
- Vertragsprüfungen mit der Framework-Änderung:
  `check-common-security-contract`, `check-common-sdk-contract`,
  `check-repository-architecture`, `check-bilingual-docs`, `check-doc-links`,
  `check-traefik-common-adoption`, `check-envoy-common-adoption`,
  `check-i10-{common,traefik,envoy}-callers`, `check-common-flow-integrity`,
  `check-runtime-path-policy`, `check-active-inventory`: bestanden. Der erste
  Lauf von `check-i10-traefik-callers` stoppte mit `FRAMEWORK_REVISION does not
  match the explicit checkout`, weil der Framework-Commit während des Laufs
  entstand; der zweite Lauf bestand.
- SonarQube Cloud meldete in Runde 1 c:S107 (acht Parameter) für den
  Warnzeilen-Helfer des Kapazitätstests. Der Helfer erhält die erwarteten Werte
  jetzt als eine `msconnector_runtime_response_companion_stats`; die
  Unit-Tests bestehen in beiden Builds erneut.

## Security-Auswirkung

Die Registry bleibt begrenzt: Die harte Obergrenze von 1024 begrenzt Speicher
und Worker-Anzahl, und die Konfiguration weist alles außerhalb der
dokumentierten Grenzen ab. Ein höheres Limit oder eine längere TTL hält mehr
nicht abgeholte Transaktionen im Speicher; das wählt der Betreiber jetzt
ausdrücklich. Ablehnungszähler und Warnzeile enthalten weiterhin nur
Zählwerte, niemals Request-Daten oder Handles.

## Runtime-Evidence

Der Unit-Test treibt echte Transaktionen über die öffentliche Runtime-API mit
der gepinnten libModSecurity, im normalen und im Sanitizer-Build. Die
Dienst-Binaries prüfen die neuen Schlüssel beim Start. Kein bedienter Request
lief über Envoy oder Traefik; der Transportcode ist bis auf das Worker-Limit
unverändert.

## Bekannte Einschränkungen

- Die Registry reserviert Speicher für 1024 Einträge, auch wenn die Limits
  kleiner sind.
- Die Schlüssel gelten für die Dienste Envoy ext_authz und Traefik
  ForwardAuth. Der lighttpd-Sidecar parst sie wie jeden Common-Schlüssel, hat
  aber keinen Response-Companion.

## Verbleibende Risiken

Ein Host mit hohem Gesamtlimit erhöht damit auch das MRC1-Worker-Limit (bis zu
1040 Threads). `common/docs/transaction-phase-contract.de.md` nennt diese Regel.

## Nicht ausgeführte Prüfungen mit Begründung

- Live-Läufe von Envoy und Traefik mit Response-Companion: Transportprotokoll
  und Claim-Pfad sind unverändert; die Registry-Semantik deckt der Unit-Test
  ab.
- Lokales Sonar ist auf Anweisung des Betreibers ausgesetzt; SonarQube Cloud
  gilt für den Pull-Request.

## Finaler Diff- und Review-Status

Der eingegrenzte Diff wurde vor dem Commit Datei für Datei geprüft. CI, Review
und das Quality Gate von SonarQube Cloud werden am Pull-Request abgelesen;
dieser Record trifft darüber keine Aussage.
