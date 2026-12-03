# Change Record: CR-20261203-haproxy-spop-native-terminal-v3

**Sprache:** [English](CR-20261203-haproxy-spop-native-terminal-v3.md) | Deutsch

Lokaler Quell-/Dokumentationscheckpoint; Runtime- und Delivery-Qualifikation stehen noch aus.

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261203-haproxy-spop-native-terminal-v3 |
| Datum (UTC) | 2026-12-03 |
| Basis-Revision | `f823be9541d053afcb82980caba2ecdd8ab89de7` |

## Motivation und Problemstellung

Der HAProxy-Response-Companion klassifizierte gesunde terminale Strict-Interventionen als Connectorfehler und bewahrte den nativen Response-Body-Limit-Typ nicht im MRC1-Ergebnis. Damit fehlte die saubere Unterscheidung zwischen Policy-Intervention und technischem Fehler.

## Akzeptanzkriterien

Natives Response-Reject in einem geschlossenen typisierten Ergebnis bewahren; MRC1 v3 auf allen Peers ohne Fallback verlangen; HAProxy-Ausgabe bei Reject in jedem Modus stoppen; technische RELEASE-/Close-Fehler erhalten; unabhängige Host-/Wire-Belege und Grenzen der Geschwister dokumentieren.

## Implementierungsentscheidung und Begründung

RESULT-Payload-Byte 3 Bit 0 transportiert ausschließlich erfolgreiches natives Response-Body-Reject bei RESPONSE_EOS oder OUTCOME mit DENY/403, ohne Fehler und mit leeren Regel-/Redirect-Feldern. Unbekannte oder widersprüchliche Felder schlagen fail-closed fehl. Exakte v3-Gleichheit verwirft ältere Peers, bevor eine untypisierte Entscheidung falsch klassifiziert werden kann. HAProxys sauberes Strict-/Reject-Aktionslog folgt erfolgreichem terminalem Cleanup; technische Fehler bleiben Fehler. Envoy-/Traefik-Go-Peers verwenden v3 und verwerfen ununterstützte typisierte Ergebnisse als Protokollfehler.

## Geänderte Dateien

Produktquellen: `common/runtime/response_companion_client.c`, `common/runtime/response_companion_client.h`, `common/runtime/response_companion_protocol.h`, `common/runtime/response_companion_transport.c`, `common/runtime/response_companion_transport.h`, `connectors/haproxy/htx-overlay/haproxy_modsecurity_htx_filter.c`, `connectors/envoy/ext_proc/internal/responseobserver/protocol.go` und `connectors/traefik/response_observer/observer.go`. Dokumentationspaare: `common/docs/transaction-phase-contract`, `connectors/haproxy/README`, `docs/connectors/haproxy`, `connectors/traefik/response_observer/README` und `connectors/envoy/ext_proc/README`. Wiederverwendbare C-/Go-Regressionsfixtures werden getrennt im Framework gepflegt; der Parent-Gitlink gehört nicht zu diesem Quellschnitt.

## Ausgeführte Befehle

Das versionierte Erzeugungswerkzeug wurde über `rtk bypass` mit dem ausgewählten Framework-eigenen Interpreter und explizitem Parent-/Framework-Importkontext ausgeführt: `ci/tools/new-change-record.py create --name haproxy-spop-native-terminal-v3 --base-revision f823be9541d053afcb82980caba2ecdd8ab89de7 --date 2026-12-03`, Exit 0. Erste Versuche ohne einen oder beide Framework-Importpfade scheiterten vor der Erzeugung und wurden korrigiert. Anschließend wurde `ordinary_pair_errors()` des aktuellen Framework-Bilingual-Checkers ausschließlich auf die fünf bearbeiteten Dokumentationspaare und dieses Change-Record-Paar angewendet: sechs Paare bestanden mit Exit 0 (nur Struktur). Repository-weite Dokumentations-/Linkprüfungen bleiben beim Hauptagenten, da dieser Worker nur das zuvor gescannte zugewiesene Material liest.

## Security-Auswirkung

Response-Größe und -Inhalt können ein natives Limit auslösen. Die private MRC1-Grenze bewahrt dessen Typ und verwirft unbekannte Flags, widersprüchlichen Status/Operation/Text und alte Protokollversionen. Eine Stream-Abbruchanforderung erzeugt keinen beobachteten Clienttransportzustand. Technische terminale Cleanup-Fehler bleiben sichtbar. Dieser Klassifikationsfix behauptet keinen Enforcement-Bypass.

## Runtime-Evidence

Dieser Record behauptet nur Quell- und fokussiertes Komponentenverhalten. Frühere Harness-Evidenz bleibt an ihr aufgezeichnetes Quellen-/Protokollpaar gebunden. Frische native HAProxy-Strict-/Reject-Belege für Host, rohen Client, Folgeanfrage, Cleanup und aufbewahrte Originale des finalen Quellenpaars sind weiterhin erforderlich.

## Bekannte Einschränkungen

MRC1 v3 verlangt koordinierte Observer-/Listener-Upgrades; v1/v2-Peers schlagen fail-closed fehl. Envoy-/Traefik-Go-Response-Observer verwerfen typisiertes natives Response-Reject absichtlich und sind nicht für eine saubere Reject-Hostwirkung qualifiziert. Bereits weitergeleitete Bytes lassen sich nicht zurückholen.

## Verbleibende Risiken

Die neuen Terminalpfade verlangen unabhängigen Quellreview, Builds aktueller Quellen und Host-/Wire-Ausführung. Ein erfolgreicher Komponententest beweist weder Downstream-Trunkierung noch Streamisolation. Die Ausgangsbasis steht oben; jeder Master-Vorwärts-Merge verlangt erneute Validierung.

## Nicht ausgeführte Prüfungen mit Begründung

Frische native HAProxy-Hostabnahme, vollständige Transport-Threaded-Runtime, CI/SonarQubeCloud-Prüfungen ohne neue Issues auf finaler Quelle und Masterintegration werden hier nicht behauptet; sie gehören zu nachfolgenden quellengebundenen Delivery- und Runtime-Meilensteinen.

## Finaler Diff- und Review-Status

Die Änderungen sind an diesem Dokumentationscheckpoint lokal und uncommitted. Unabhängiger Review, Integration der aktuellen Basis, PR-Erstellung und Delivery-Gates bleiben beim Hauptagenten. Commit-SHA, PR-Nummer und Mergeresultat werden nicht erfunden.
