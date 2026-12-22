# Historischer E2d2-Prüfstand

**Sprache:** [English](E2D2_VERIFICATION_REPORT.md) | Deutsch

Das übernommene Dokument beschreibt einen früheren Migrationsstand vom
2026-12-21. Seine Abschlusserklärung belegt weder den Abschluss der aktuellen
Rust-Migration noch die Qualifikation aktueller Quell-/SDK-/Host-Kombinationen.

## Historisch berichtete Werte

| Gegenstand | Wert laut übernommenem Dokument |
| --- | --- |
| Runtime-Differentialtest | 70 Vergleiche: 20 anfängliche und 50 erweiterte Fälle |
| Core-Unit-Tests | 455 |
| Engine-SDK | libModSecurity 3.0.18 |
| Toolchain | Rust 1.93.1; damals angegebenes MSRV 1.88 |
| Berichtete Prüfungen | Format, Core-Kompilierung, Unit-Tests und make test-rust |

Dies sind historische Behauptungen, keine für den aktuellen Zwischenstand erneut
ausgeführten Prüfungen. Zur Reproduktion des genauen Umfangs wären ursprüngliche
Treiber und vollständige Nachweise nötig. Sie belegen weder Host-Abnahme aller
Profile, vollständige Mutationstests, projektweite sichere Mehrkernverarbeitung
noch den Abschluss von E3/E4.

## Aktuell maßgebliche Quellen

Versionierte Implementierung und [aktueller Change Record](reports/audits/change-records/CR-20261222-rust-runtime-native-backends.de.md)
beschreiben den tatsächlichen Stand und frisch beobachtete Prüfungen. Die
[aktuelle Roadmap](RUST_MIGRATION_EXECUTION_PLAN.de.md) hält ausstehende Arbeit fest.
Aktuell wird das unveränderte offizielle GitHub-Release libModSecurity v3.0.19
verwendet; das API-Minimum bleibt 3.0.18, Workspace-MSRV ist 1.90.

Vertrauliche übernommene C-Beobachtungen stehen ausschließlich in der ignorierten
privaten lokalen Befunddatei. Dieser leserbezogene Prüfstand enthält keine
Befunddetails oder Freigabe dieser Beobachtungen. Bisherige Implementierungen
bleiben Referenzen bis zur vollständigen Abnahme ihres jeweiligen Rust-Ersatzes.
