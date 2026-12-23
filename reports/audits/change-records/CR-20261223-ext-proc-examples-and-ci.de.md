# Change Record: CR-20261223-ext-proc-examples-and-ci

**Sprache:** [English](CR-20261223-ext-proc-examples-and-ci.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261223-ext-proc-examples-and-ci |
| Datum (UTC) | 2026-12-23 |
| Basis-Revision | `8be16b3b8dc7cad054f7676a3431181043bb346b` |

## Motivation und Problemstellung

Eine Prüfung der Connectoren meldete Probleme im Envoy-Adapter `ext_proc`, in mitgelieferten Beispielkonfigurationen, in der Betriebsdokumentation und bei den Auslösern der Sicherheits-Workflows. Jeder Punkt wurde vor dieser Änderung am Code geprüft.

## Akzeptanzkriterien

- Ein Phasenfehler einer Envoy-Transaktion bleibt auf diese Transaktion begrenzt, wenn ihr Abschluss gelingt.
- Die geänderten HAProxy-Beispiele lassen sich mit dem festgelegten HAProxy-Build laden.
- Die Dokumentation beschreibt das Verhalten des Codes.
- Die Sicherheits-Workflows laufen auch für Pull Requests gegen `ModSecurity-conectoren`.
- Kein vorhandener Test verliert sein Ergebnis.

## Implementierungsentscheidung und Begründung

| Bereich | Änderung |
| --- | --- |
| Envoy `ext_proc` | `Close()` liest den gemerkten Adapterfehler vor dem geprüften Schließen. Ein gemerkter Phasenfehler mit erfolgreichem Abschluss gilt jetzt als lokaler Fehler, so wie ein Phasenfehler des Abschlusses selbst. Ein nicht geschriebenes Ereignis zählt weiterhin als Fehler des Dienstes. |
| Envoy `ext_proc` | Lehnt der Adapter Header wegen seiner eigenen Grenzwerte ab, erwartet er keine Bestätigung dieser Entscheidung durch die Engine mehr. |
| Envoy-Beispiele | Die vier `ext-proc`-Beispiele senden die Request-Attribute, die der Adapter braucht. |
| HAProxy-HTX-Beispiele | `rules-file` und `request-body-mode` stehen jetzt in der Reihenfolge, die der Filter-Parser erwartet. |
| HAProxy-SPOE-Beispiel | Das Request-only-Beispiel antwortet mit 503, wenn kein Ergebnis des Agenten vorliegt. |
| Dokumentation | Der Autorisierungsdienst lauscht nur auf Loopback und führt Transaktionen parallel aus. Neue Abschnitte beschreiben private Sockets, die nach einem Absturz liegen bleiben, und dass `ext_authz` und `forwardAuth` nur die weitergereichten Header prüfen. |
| Workflows | CodeQL, OSV, Scorecard, Secret-Scan und die Findings-Regressionen laufen auch für Pull Requests gegen `ModSecurity-conectoren`. |

Die C-Funktion `msc_envoy_ext_proc_transaction_close_checked()` behält ihre Signatur, weil Framework-Tests sie aufrufen. Eine kleine neue Funktion liefert stattdessen den gemerkten Fehler.

## Geänderte Dateien

- `connectors/envoy/ext_proc/internal/processor/`: `common_runtime_bridge.c`, `common_runtime_bridge.h`, `common_runtime_engine.go`, `processor.go`
- `examples/envoy/ext-proc/{all,off,safe,strict}/envoy.yaml.in`
- `examples/haproxy/{all,safe,strict}/haproxy-htx.cfg`, `examples/haproxy/compatibility-spoe/haproxy-request-only.cfg`
- `docs/operations-and-security.md`, `docs/connectors/envoy.md`, `docs/connectors/traefik.md` und ihre deutschen Fassungen
- `.github/workflows/`: `ci-findings-regressions.yml`, `ci-security-codeql.yml`, `ci-security-osv.yml`, `ci-security-scorecard.yml`, `ci-security-secrets.yml`
- Dieses Change-Record-Paar

## Ausgeführte Befehle

| Befehl | Ergebnis |
| --- | --- |
| Go-Tests des `ext_proc`-Prozessors mit libModSecurity 3.0.19, einschließlich neuer lokaler Regressionstests | Exit 0 |
| Framework-Tests `test_envoy_bridge_failures` und `test_i10_envoy_finish` | 21 bestehen |
| Aktive Testgruppen für Envoy, Traefik und lighttpd sowie 4 Go-Module | Exit 0 |
| `haproxy -c` (3.2.29 mit HTX-Overlay) für die geänderten Beispiele | HTX-Beispiele: vorher abgelehnt, jetzt angenommen. SPOE-Beispiel: vorher und jetzt angenommen |
| `actionlint` für die geänderten Workflows und `test_ci_security_workflows` | kein Befund, 48 bestehen |
| Prüfskripte des Repositorys für Common, Connectoren und Dokumentation | jedes Skript mit demselben Ergebnis wie auf der Basisrevision |
| Beispieltests `test_logical_connector_all_examples` und `test_logical_connector_example_matrix` | je ein Fehlfall, derselbe wie auf der Basisrevision |

## Security-Auswirkung

Die Änderungen machen den Adapter robuster und die Beispiele strenger. Keine Prüfung, kein Grenzwert und keine Schwärzung wird schwächer. Für den Connector-Branch laufen mehr Sicherheits-Workflows.

## Runtime-Evidence

Es wurde keine Runtime-Evidence erhoben oder behauptet. Kein Envoy- oder HAProxy-Host hat mit dieser Änderung eine Anfrage verarbeitet.

## Bekannte Einschränkungen

- `ext_authz` und `forwardAuth` prüfen weiterhin nur die Header, die der Proxy weiterreicht. Die Beispiele bleiben unverändert, weil der Betreiber über das Weiterreichen von Cookies und Anmeldedaten entscheidet.
- Ein Dienst mit privatem Socket startet weiterhin nicht, solange eine alte Socket-Datei vorhanden ist. Das ist beabsichtigt; die Dokumentation beschreibt jetzt das Vorgehen.
- `test-connectors-with-crs-no-mrts.yml` läuft weiterhin nur für `master`, weil ein Framework-Test diesen Auslöser verlangt.

## Verbleibende Risiken

Die Regressionstests zu den `ext_proc`-Änderungen gehören ins Framework und folgen in einem eigenen Pull Request. Bis dahin decken die aktiven Testgruppen diese beiden Fälle nicht ab.

## Nicht ausgeführte Prüfungen mit Begründung

- Host-Kampagnen mit Envoy und HAProxy: Sie brauchen eine eigene Freigabe.
- Lokaler Sonar-Secrets-Scan: Der Scanner-Host war nicht erreichbar. Stattdessen hat `gitleaks` die Änderung geprüft.

## Finaler Diff- und Review-Status

Der vollständige Diff wurde geprüft. Die Änderung wird als Draft-Pull-Request für CI und SonarQube Cloud bereitgestellt.
