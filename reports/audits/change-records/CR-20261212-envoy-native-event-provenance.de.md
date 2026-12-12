# Native Envoy-ext_proc-Ereignisse an eine Dienstlaufkennung binden

**Sprache** | [English](CR-20261212-envoy-native-event-provenance.md)

## Identität

| Feld | Wert |
| --- | --- |
| Änderungs-ID | CR-20261212-envoy-native-event-provenance |
| UTC-Datum | 2026-12-12 |
| Parent-Basisrevision | `ef831c055074de9d2806ad9cafc8eeecd1b54777` |

## Motivation und Entscheidung

Die Audit-Abnahme muss das native Common-Ereignis und den ModSecurity-Audit-Eintrag desselben ext_proc-Vorgangs zusammenführen. Der Processor liest die optionale Variable `MSCONNECTOR_ENVOY_NATIVE_RUN_ID` beim Dienststart und reicht die vertrauenswürdige Kennung an Common weiter. Er prüft Zeichenvorrat und Länge und speichert den Wert in der Runtime-Instanz. HTTP-Anfragen können diese Kennung nicht setzen.

## Validierung

Der native Dienst wurde gegen die gepinnte libmodsecurity gebaut. Eine gültige Kennung und die Standardkonfiguration bestanden die Startprüfung. Eine ungültige Kennung löste den nativen Konfigurationsfehler aus. Echte TLS-HTTP/1.1-Proben prüften die rohen Common-Ereignisse, ModSecurity-Audit-Einträge und den Ressourcenabbau. Die Framework-Spezialprüfungen und der endgültige integrierte Abnahmelauf erfolgen getrennt.
