# Prüfmatrix zur Body-Inspection

**Sprache:** [English](body-inspection-review-matrix.md) | Deutsch

Diese aktuelle Übersicht beschreibt die vier nativen Hostwege. Quell- und
Build-Nachweise sind von vollständiger gehosteter HTTP-Abnahme getrennt; keine
Zeile behauptet eine vollständige Protokoll- oder Laufzeitmatrix.

| Profil | Request-/Response-Route | Aktuelle Grenze |
| --- | --- | --- |
| Apache native | Speicher-/Dateichunks erreichen P2; APR-Responsebrigaden erreichen P4 und erhalten natives Reject bis EOS. | Komponenten-/APR-Kontrollen bestehen; eine vollständige aktuelle httpd-Protokoll-/Commit-Matrix ist nicht belegt. |
| NGINX native | Validierte Speicher-/Dateieingaben sind inkrementell; Responsechunks und einmaliges EOS erreichen P4. | Quell-/Contractnachweise bestehen; eine vollständige aktuelle Hostmatrix für Speicher/Dateien und späten Abbruch ist nicht belegt. |
| HAProxy native HTX | Geliehene HTX-Request-/Responseblöcke und EOS nutzen den nativen Streamingpfad. | Für die vollständige Protokoll-/Strict-Matrix ist eine eigene integrierte Qualifikation nötig. |
| lighttpd patched native | Validierte Speicher-/Dateichunks erreichen P2 und Responsechunks/EOS erreichen P4. | Quell-/Contractnachweise bestehen; eine vollständige aktuelle Patched-Hostmatrix ist nicht belegt. |

## Gemeinsamer Vertrag

- Native Engine-Direktiven besitzen Inspection-Limits und Aktionen. Connectoren
  leiten keine Limits aus Regeln ab, fügen keine Direktiven ein und wählen kein
  Inspection-Präfix.
- Angebotene, gespeicherte und nachweislich inspizierte Bytes sind verschiedene
  Fakten. DetectionOnly erzeugt kein disruptives Ergebnis.
- Common schließt P2/P4 einmalig ab, erhält den ersten technischen Fehler und
  lehnt Wiedereintritt nach Terminalfehler ab. EOS wird nur bei Hostzufuhr erfasst.
- Pointer-, Bereichs-, Descriptor-, Frame-, Timeout- und Korrelationsgrenzen sind
  Schutzmechanismen, keine kumulativen Bodybudgets.

## Verbleibende Limits

| Limit | Bedeutung |
| --- | --- |
| `SecRequestBody*` / `SecResponseBody*` | Native Engine-Policy. |

Builds, statische Contracts und Komponententests belegen nur ihre eigene Ebene.
Aktuelle Laufstatus stehen im [Readiness-Bericht](../reports/current/readiness.de.md);
historische PR-Abschlüsse gelten nur für ihre aufgezeichneten Revisionen.
