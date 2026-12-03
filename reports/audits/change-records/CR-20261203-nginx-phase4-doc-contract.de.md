# Change Record: CR-20261203-nginx-phase4-doc-contract

**Sprache:** [English](CR-20261203-nginx-phase4-doc-contract.md) | Deutsch


## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261203-nginx-phase4-doc-contract |
| Datum (UTC) | 2026-12-03 |
| Basis-Revision | `f823be9541d053afcb82980caba2ecdd8ab89de7` |

## Motivation und Problemstellung

Die Anleitung beschrieb den MIME-Scope noch als Entscheidung des Connectors und stellte einen archivierten Fixture-Fehlschlag als aktuell dar.

## Akzeptanzkriterien

Beide Anleitungen beschreiben die MIME-Auswahl durch die Engine und die fehlende Precommit-Fähigkeit. Historische Beobachtungen behalten ihre Revisionen.

## Implementierungsentscheidung und Begründung

Die Anleitungen benennen die MIME- und Limit-Direktiven der Engine, dokumentieren den P4-Entscheidungszeitpunkt im Body-Filter und ordnen den früheren Fixture-Fehlschlag zeitlich ein.

## Geänderte Dateien

`docs/connectors/nginx.md` und `docs/connectors/nginx.de.md` wurden angepasst. Dieser zweisprachige Änderungsnachweis begleitet die Änderung.

## Ausgeführte Befehle

`rtk make check-bilingual-docs check-doc-links` und `rtk bypass git diff --check` bestanden auf Parent `f823be95` mit Framework `1b8a0905`.

## Security-Auswirkung

Die Dokumentation präzisiert, wie Administratoren P4-Konfiguration und Nachweise lesen.

## Runtime-Evidence

Beide Anleitungen beschreiben denselben Vertrag. Die genannten Hostbeobachtungen behalten ihre ursprünglichen Quellrevisionen.

## Bekannte Einschränkungen

NGINX deklariert `phase4_pre_commit_deny` im aktuellen Body-Filter-Pfad als `not_implemented`.

## Verbleibende Risiken

Eine künftige Body-Entscheidung vor Header-Commit braucht einen eigenen Produktvertrag und einen nativen Nachweis.

## Nicht ausgeführte Prüfungen mit Begründung

Die Runtime-Abnahme gehört zu den revisionsgebundenen NGINX-Läufen. Die Dokumentationsprüfungen prüfen die geänderten Anleitungen.

## Finaler Diff- und Review-Status

Der Dokumentationsdiff wurde gegen die Anforderungen und auf Whitespace geprüft. GitHub prüft den Head des PR-Entwurfs.
