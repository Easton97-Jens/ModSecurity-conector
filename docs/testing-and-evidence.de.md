# Tests und Nachweise

**Sprache:** [English](testing-and-evidence.md) | Deutsch

## Geltungsbereich

Diese Anleitung beschreibt, wie der Rust-Workspace getestet wird und was jede
Prüfung belegen kann. Das Bestehen einer Ebene bedeutet nicht, dass eine andere
bestanden ist. Begrenzte native Host-Läufe für Apache, NGINX H1/H2, Envoy,
HAProxy und lighttpd liegen für ihre aufgezeichneten Quellpaare vor. Sie
qualifizieren weder den gemergten Head noch alle Protokolle und Profile. Die
vollständige Rust-Profilabnahme bleibt 0/10; diese Anleitung erhebt keinen
Produktions-, breiten Paritäts- oder Vollmatrix-Anspruch.

## Testebenen

| Ebene | Wo | Belegt | Belegt nicht |
| --- | --- | --- | --- |
| Unit-Tests | `#[cfg(test)]`-Module in jedem Crate | Das Verhalten eines Moduls, einschließlich seiner dokumentierten Abweichungen von C | Verhalten über Module hinweg oder mit einem Host |
| Tests auf exakte Ausgabe | Event-Serialisierung in `modsecurity-core` | Byte-genaue Ausgabe der JSON-Serialisierer gegen erwartete Strings | Fachliche Richtigkeit der Eingabe |
| Engine-Tests | `modsecurity-rs` mit dem Feature `engine` | Die Anbindung an die gewählte echte libModSecurity v3.0.19: Regeln laden, Transaktionen, Interventionen, Threads. Das Build-Skript erzwingt getrennt das API-Minimum v3.0.18 | Verhalten eines Host-Connectors |
| Mock-Backend | `modsecurity-rs` mit dem Feature `mock` | Den API-Vertrag der Anbindung ohne libModSecurity | Engine-Verhalten |
| Doku-Build | `cargo doc` mit Warnungen als Fehler | Doku-Links und Doku-Syntax | Richtigkeit des Texts |
| Lints | rustfmt, clippy mit Warnungen als Fehler | Formatierung und Lint-Regeln | Korrektheit |

`make test-rust` führt all das aus; die [Build-Anleitung](build/README.de.md)
erklärt die Voraussetzungen und die [Variablenreferenz](reference/variables.de.md)
die Optionen.

## Differentialtests gegen C

Portierte Einheiten nennen in ihrer Dokumentation ihr C-Vorbild. Ein früheres
begrenztes Portierungskorpus wurde mit der C-Implementierung des Stands `f6804b6f`
verglichen: Ein Generator mit festem Startwert erzeugte Eingaben, ein C-Harness
und ein Rust-Harness verarbeiteten sie, und die Ausgaben mussten exakt
übereinstimmen. Absichtlich veränderte Kopien des C-Codes (Mutanten) prüften,
dass der Vergleich Unterschiede erkennt. Sein Ergebnis gilt nur für diese
ausgewählten Eingaben. Später portierter Code und die eingehende
`rust`-Basis benötigen eigene Differential- und Host-Nachweise; das alte Korpus
belegt keine Gesamtparität.

Generatoren und Harnesses sind lokale Portierungswerkzeuge und nicht Teil des
Repositorys. Ein Differentiallauf belegt die Übereinstimmung nur für die
erzeugten Eingaben. Die noch nicht vollständig portierten C-Einheiten bleiben
als Vorlagen in `common/`; siehe die
[Common-Design-Notiz](../common/docs/design.de.md).

## CI-Workflows

| Workflow | Prüft |
| --- | --- |
| `test-rust.yml` | Baut libModSecurity v3.0.19 aus dem prüfsummengeprüften Release und führt `make test-rust` mit `CLIPPY=require` aus, auf Rust 1.90 und Stable |
| `lint.yml` | Pflichtdokumentation, zweisprachige Dokumentation und SPDX-Header |
| `ci-security-codeql.yml` | CodeQL für GitHub Actions und Rust |
| `ci-security-secrets.yml`, `ci-security-osv.yml`, `ci-security-scorecard.yml`, `ci-security-workflow-lint.yml` | Secret-Scan, Abhängigkeitswarnungen, OpenSSF Scorecard, Workflow-Lint |
| `verified-report-governance.yml` | Report-Governance |
| `update-*.yml`, `cleanup-artifacts.yml` | Wartung: Python-Version, Framework-Submodul, Workflow-Tools, Artefakt-Bereinigung |

Workflows mit dem gepinnten Framework verwenden dessen exakt gewählte Revision.
Rust-spezifische Adapter- und Schutztests entstehen im zugehörigen Framework-
Branch. Eine bestandene Framework-Unit- oder native Loader-Prüfung belegt nur
diese Ebene; Parent-/Framework-Quellpaar und aktuelle Head-CI brauchen eigene
Prüfung. Die datierte [Übergabe](AI-HANDOFF.de.md) und die
[NGINX-Routennachweise](../modsecurity-connectors/nginx/README.de.md#aktuelle-stock-host-matrix-2026-12-24)
halten begrenzte H1-/H2-Ergebnisse mit ursprünglichen Quellen und Grenzen fest,
keine vollständige Host-Abnahme.

## Statusvokabular

| Status | Bedeutung |
| --- | --- |
| `PASS` | Die gewählte Prüfung hat ihre festgehaltenen Bedingungen erfüllt |
| `FAIL` | Eine geforderte Bedingung wurde nicht erfüllt |
| `BLOCKED` | Eine erklärte Voraussetzung war nicht verfügbar oder unsicher (Exit-Code `77`) |
| `SKIPPED` | Ein optionaler Schritt lief nicht, zum Beispiel clippy bei `CLIPPY=auto`, wenn es nicht installiert ist |
| `NOT EXECUTED` | Die Prüfung wurde bewusst nicht ausgeführt |

Ein Build, ein bestandener Unit-Test oder ein generierter Report macht aus einer
nicht ausgeführten Host-Prüfung kein `PASS`.

## Lokale Entwicklung und Sicherheit

Build-, Cache- und Testausgaben gehören außerhalb des Checkouts
(`OUTPUT_ROOT`). Eine fehlende Voraussetzung wird als `BLOCKED` gemeldet, statt
still installiert oder durch ein fremdes System-Binary ersetzt zu werden.

## Verwandte Referenzen

- [Architektur](architecture.de.md)
- [Build-Anleitung](build/README.de.md)
- [Variablen](reference/variables.de.md)
- [ADR-003](decisions/ADR-003-shared-p1-p4-lifecycle-semantics.de.md)
- [Gemeinsamer Transaktions- und Phasenvertrag](../common/docs/transaction-phase-contract.de.md)
