# Change Record: CR-20261230-rust-profile-completion

**Sprache:** [English](CR-20261230-rust-profile-completion.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261230-rust-profile-completion |
| Datum (UTC) | 2026-12-30 |
| Basis-Revision | `5c93451466c71a910254f68ee67d14451f488ca0` |

Status: `IN_PROGRESS`. Vollständige Profilabnahme: `0/9`.
Dieser Record begleitet den aktuellen Parent-Migrations-PR und wird für spätere
Pakete desselben PRs fortgeschrieben. Ein finales Migrations- oder
Auslieferungsergebnis wird nicht behauptet.

## Motivation und Problemstellung

Der Nutzer verlangt den vollständigen funktional gleichwertigen Rust-Ersatz
projekteigener C/C++/Go-Implementierungen und die Fertigstellung aller neun
verbleibenden Profile. Die aktuelle Arbeitsliste enthält 273 inventarisierte
C-family/Go-Pfade; eingebettete Implementierungen und Patches erfordern weitere
Klassifizierung und Ersatzprüfung. Inventar und reine Quellentfernung belegen
keine Gleichwertigkeit.

Das erste ausgewählte Parent-Paket ist die Apache-Responsefilter-Änderung in
`modsecurity-connectors/apache/src/ffi/response.rs`, gekennzeichnet durch den
vorbereiteten Quellübergang `d409` → `8b5`. Es behandelt `AP_FILTER_ERROR` und
leere Datenbrigaden. Root übernimmt die Integration. Der zugehörige
Framework-GET/P4-Caller und die Regressionen bleiben eine getrennte
Repository-Änderung.

## Akzeptanzkriterien

Das Apache-Paket benötigt Kompilierung der aktuellen Quellen, fokussierte
Native-Tests, Clippy und passende tatsächliche Hostbeobachtungen vor einer
Qualifikation. Reine Framework-Ergebnisse ersetzen diese Parent-Prüfungen nicht.

Die fortlaufende Migration muss Fähigkeiten erhalten und gleichwertiges
Verhalten für Apache native, NGINX native, HAProxy HTX, Envoy ext_proc,
Envoy ext_authz, Traefik native-UDS, Traefik forwardAuth, lighttpd patched native
und lighttpd stock sidecar belegen. Jede Projektimplementierung wird erst nach
der passenden Gleichwertigkeits- und Hostevidenz ihres Rust-Ersatzes retiriert;
Referenzen mit exakter Revision bleiben außerhalb des retirierten aktiven
Baums erhalten. Vollständiger Abschluss verlangt die übrige Implementierungsarbeit
und `9/9` abgenommene Profile.

## Implementierungsentscheidung und Begründung

Die Arbeit setzt vorhandene Rust-Implementierungen fort und gleicht konkrete
fehlende Verhaltensweisen paketweise ab. HAProxy direct Rust ist bereits
vorhanden; HAProxy SPOP wurde entfernt und liegt außerhalb der neun
verbleibenden Profile. Die projekteigene Go-Implementierung von Traefik und
die projekteigene Hook-Implementierung von lighttpd bleiben Ersatzarbeit.
Diese Fakten qualifizieren ihre vollständigen Profile nicht.

Das ausgewählte Apache-Responsepaket behandelt Outputfilterfehler und leere
Datenbrigaden über den bestehenden Rust-/Native-Callbackvertrag. Das
vorbereitete Delta ist eine Quelländerung und kein beobachteter erfolgreicher
Hostfix. Root pflegt Framework-Caller/-Tests und offizielle Quellmetadaten
getrennt über deren Owner. Die externe libModSecurity-Engine bleibt über
`modsecurity-rs` angebunden und wird von dieser Migration nicht ersetzt.

## Geänderte Dateien

- Ausgewählte Parent-Implementierung: `modsecurity-connectors/apache/src/ffi/response.rs`; Root verantwortet die Integration.
- `reports/audits/change-records/CR-20261230-rust-profile-completion.md` und `reports/audits/change-records/CR-20261230-rust-profile-completion.de.md`: dieses Fortschrittsrecord-Paar.

Spätere Parent-Pakete aktualisieren denselben Record und dessen Dateiliste.
Framework-GET/P4-Caller, Tests und Metadaten gehören zur getrennten Änderung
und sind keine Parent-Quelledits dieses Dokumentationsauftrags. Diese Aufgabe
ändert nur die zwei Records und erhält fremde Arbeit.

## Ausgeführte Befehle

Aktuelle Ergebnisse betreffen die Framework-Regression und Formatierung der
geänderten Quelle. Kompilierungs- und echte Hostprüfungen stehen an diesem
Quellcheckpoint noch aus.

| Befehl oder Verfahren | Tatsächlicher Status | Evidenzebene |
| --- | --- | --- |
| Natives `ci/tools/new-change-record.py create` mit Name `rust-profile-completion`, Datum `2026-12-30` und obiger Basis | Exit 0; beide Record-Scaffolds angelegt. | Ausschließlich Dokumentationsstruktur. |
| Natives `ci/tools/new-change-record.py check` | Exit 0; Recordstruktur PASS. | Nur Recordschema; keine Parent-Codeevidenz. |
| Von Root gemeldete Framework-Apache-Regression | RED: ein Fehler, `47 != 48`. | Framework-Caller-/Testregression; kein Parent-PASS. |
| Framework-Apache-Native-/Katalog-Unitmodule nach dem Port | Exit 0; alle 51 PASS. | 23 Native-Caller- und 28 Katalog-Unittests. |
| Ruff für beide geänderten Framework-Pythondateien | Exit 0. | Begrenzter Python-Lint. |
| Physisches Rust-1.90-rustfmt, geänderte response.rs, Edition 2021 | Exit 0. | Nur Quellformatierung. Stable-rustfmt ist nicht installiert. |
| Aktuelle Parent-Apache-Native-Regression/Build | `NOT_RUN`; Root muss Ergebnisse liefern. | Ausschließlich neue Parent-Quellen. |
| Aktuelles Parent-Clippy | `NOT_RUN`; Root muss Ergebnisse liefern. | Ausschließlich neue Parent-Quellen. |
| Compiler-/Stable-/MSRV-Prüfungen der aktuellen Quellen | `NOT_RUN`; Root muss Identitäten und Ergebnisse liefern. | Kompilierungs- und Toolchainevidenz. |
| Tatsächliche Host-/Protokollabnahme der neuen Quellen | `NOT_RUN`; Root muss laufgebundene Ergebnisse liefern. | Tatsächliche Profil-/Runtime-Evidenz. |

Ergebnisse des Framework-PRs `345` behalten ihre eigene Quell- und
Repository-Grenze. Aus diesem PR wird kein Parent-Native-, Clippy-, Compiler-
oder Host-PASS abgeleitet. Aktuelle Records und private Aufgabenevidenz gehören
zur fortlaufenden Arbeit `finish-nine-profiles-20261230`; Root ergänzt exakte
neue Ergebnisreferenzen, sobald die Prüfungen tatsächlich ausgeführt wurden.

## Security-Auswirkung

Dieses Paket betrifft Migrationsverhalten und Evidenzführung. C-Befunde oder
eine neue Sicherheitsbewertung sind nicht enthalten. Bestehende Validierungs-
und Testanforderungen bleiben anwendbar.

## Runtime-Evidence

Für dieses Apache-Paket wurde kein Parent-Native- oder tatsächliches
Hostergebnis der aktuellen Quellen geliefert. Historische Läufe behalten
ursprüngliche Quell-/Artefakt-/Profilidentitäten. Framework-Assertions-RED
und vorbereiteter Quellpatch belegen keine Runtime-Abnahme. Die vollständige
Profilabnahme bleibt `0/9`.

## Bekannte Einschränkungen

Die Gesamtmigration ist unvollständig. Die Arbeitsliste mit 273 Pfaden sowie
eingebetteten und Patch-Implementierungen bleibt offen. Dem ersten Apache-Delta
fehlen die oben genannten Parent-Prüfungen; Framework-GET/P4-Arbeit ist getrennt.
Weitere Profilpakete und ihre Gleichwertigkeits-/Retiremententscheidungen
bleiben ausstehend.

## Verbleibende Risiken

Quellen, Caller und Hostverhalten können bis zur Ausführung der exakten aktuellen
Kombination noch voneinander abweichen. Ein später ermitteltes lokales Paket-PASS
deckt ausschließlich seine protokollierten Bedingungen ab. Es schließt nicht
sämtliche Profil-, Protokoll-, Lifecycle-, Nebenläufigkeits-, Last- und
übrigen Implementierungsanforderungen.

## Nicht ausgeführte Prüfungen mit Begründung

Parent-Native-/Build-/Clippy-/Compiler- und tatsächliche Hostprüfungen sind hier
`NOT_RUN`; Root muss sie im finanzierten aktuellen Quellkontext ausführen und
tatsächliche Ergebnisse protokollieren. Dieser Dokumentationsauftrag führte
keine Builds, Tests, Netzoperationen oder Scans aus. Gehostete CI,
Updater-Wiederholung, repositoryweite Bilingual-/Linkprüfungen und Git-Diff-Review
bleiben in diesem Record `NOT_RUN` und bei Root. Die native Recordstrukturprüfung
ersetzt diese weitergehenden Dokumentationsprüfungen nicht. Coverage-Prozentsatz,
finaler Migrationsabschluss oder Merge werden nicht behauptet.

## Finaler Diff- und Review-Status

Dieses englisch-deutsche Paar verwendet vorgeschriebene Überschriften und
Identitätsfelder des nativen Scaffolds. Der Inhalt erfasst ausschließlich das
beobachtete Framework-RED und explizit unausgeführte Parent-Prüfungen. Beide
Dateien werden gemeinsam fortgeschrieben, sobald Root weitere Pakete/Ergebnisse
ergänzt. Der aktuelle Status bleibt `IN_PROGRESS`, `0/9`. Root übernimmt finale
Validierung, Commit, Push und Integration; dieses Dokumentpaar schließt die
Migration nicht ab.
