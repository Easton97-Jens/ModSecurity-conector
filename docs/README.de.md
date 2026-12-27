# Dokumentation

**Sprache:** [English](README.md) | Deutsch

Das Repository ist ein Rust-Workspace. Vollständig portierte Common-C-Dateien
sind entfernt (letzter vollständiger C-Stand `f6804b6f`); `common/` enthält die
noch nicht vollständig portierten Einheiten und `connectors/` die früheren
C/Go-Host-Connectoren, beide als Vorlagen für die Rust-Neuschreibung.

## Dokumentation nach Aufgabe

| Aufgabe | Anleitung |
| --- | --- |
| Crates und Engine-Anbindung verstehen | [Architektur](architecture.de.md) |
| Workspace bauen und testen | [Tests und Nachweise](testing-and-evidence.de.md), [Build-Anleitung](build/README.de.md), [Versions-Pins](reference/version-pins.de.md) |
| Gemeinsamen P1–P4-Lebenszyklus einhalten | [ADR-003](decisions/ADR-003-shared-p1-p4-lifecycle-semantics.de.md) und der [Entscheidungsindex](decisions/README.de.md) |
| An CI oder Analyse arbeiten | [CI-Einstiegspunkte](../ci/README.de.md) und [Sicherheitswerkzeuge](security/ci-security-tooling.de.md) |
| Eine geprüfte Abhängigkeit anheben | [Geprüfte Versions-Upgrades](reviewed-version-upgrades.de.md) |
| Änderung oder externe Quelle nachverfolgen | [Änderungsnachverfolgung](change-traceability.de.md) und [Herkunfts- und Lizenzhinweise](../licenses/README.de.md) |
| Begriff nachschlagen | [Glossar](reference/glossary.de.md) |
| Schwachstelle melden | [Sicherheitsrichtlinie](../SECURITY.de.md) |

## Pflege der Dokumentation

Englische und deutsche Fassung gemeinsam pflegen. Die Rust-API-Dokumentation
steht in den Crates (`cargo doc`); jedes portierte Element nennt dort sein
C-Vorbild.
Die alten C-/Go-Anleitungen und Beispiele sind Referenzeingaben, kein Nachweis
einer vollständigen Profilabnahme eines Rust-Host-Pfads.
