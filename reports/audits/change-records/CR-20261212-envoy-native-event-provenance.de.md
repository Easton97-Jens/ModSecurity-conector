# Native Envoy-ext_proc-Ereignisse an eine Dienstlaufkennung binden

**Sprache:** [English](CR-20261212-envoy-native-event-provenance.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261212-envoy-native-event-provenance |
| Datum (UTC) | 2026-12-12 |
| Basis-Revision | `ef831c055074de9d2806ad9cafc8eeecd1b54777` |

## Motivation und Problemstellung

Die Audit-Abnahme muss das native Common-Ereignis und den ModSecurity-Audit-Eintrag desselben ext_proc-Vorgangs zusammenführen. Ohne vertrauenswürdige Laufkennung lässt sich diese Zuordnung nicht belegen.

## Akzeptanzkriterien

- Eine vom Dienst gesetzte Laufkennung an Common übergeben, ohne dass eine Anfrage sie wählen kann.
- Ungültige oder zu lange Kennungen bereits beim Start ablehnen.
- Das Standardverhalten ohne optionale Kennung erhalten.
- Nativen Build, Startprüfung, Ereignisbindung am Host und Cleanup belegen.

## Implementierungsentscheidung und Begründung

Der Processor liest `MSCONNECTOR_ENVOY_NATIVE_RUN_ID` einmal beim Dienststart, prüft Zeichenvorrat und Länge und speichert den Wert in seiner Runtime-Instanz. Der Wert stammt aus der Prozessumgebung des Betreibers und nicht aus Anfrage-Headern oder Body-Daten.

## Geänderte Dateien

Envoy-ext_proc-Processor, Common-Runtime-Engine-Anbindung, zugehörige fokussierte Tests und dieser EN/DE-Änderungsbericht.

## Ausgeführte Befehle

Der native Envoy-Dienst wurde gegen die gepinnte libmodsecurity gebaut. Eine gültige Kennung und die Standardkonfiguration bestanden die Startprüfung; eine ungültige Kennung wurde abgewiesen. TLS-HTTP/1.1-Hostproben prüften Common-Ereignisse, ModSecurity-Audit-Einträge und Dienst-Cleanup. Der Kandidatenlauf `make full-lifecycle-envoy-ext-proc` endete mit Make-Exit 2, weil 13 ausgewählte Fälle nicht ausgeführt wurden.

## Security-Auswirkung

Der Dienstbetreiber steuert die Kennung. Ihre Prüfung erfolgt vor der Verkehrsannahme. HTTP-Clients können sie weder vorgeben noch überschreiben.

## Runtime-Evidence

Die fokussierten Envoy-Hostproben und der Kandidatenlauf `envoy80-json-budget-20261212` dokumentieren die native Ereignisherkunft. Die Artefaktvalidierung des Kandidatenlaufs bestand; die strenge 80-Fälle-Vollständigkeitsprüfung scheiterte an 13 nicht ausgeführten Fällen.

## Bekannte Einschränkungen

Die vollständige Envoy-Abnahme mit 80 Fällen und der endgültige Parent-/Framework-Pin stehen noch aus. Fokussierte Hostproben und der Kandidatenlauf belegen keine abschließende integrierte Abnahme.

## Verbleibende Risiken

Für die 13 nicht ausgeführten Fälle und den exakten integrierten Kandidaten fehlen noch native und CI-Belege.

## Nicht ausgeführte Prüfungen mit Begründung

Der abschließende integrierte Gesamtlauf kann erst nach Aufnahme sämtlicher benötigter Testpfade in den Framework-Kandidaten und dessen offizieller Pin-Aktualisierung geltend gemacht werden.

## Finaler Diff- und Review-Status

Dieser Bericht beschreibt die begrenzte Parent-Produktänderung. Ihr PR und der zugehörige Framework-PR sind noch in Prüfung und nicht integriert.
