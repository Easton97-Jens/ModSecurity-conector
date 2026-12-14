# NGINX: Abnahmeplan für Phase 2

**Sprache:** [English](nginx-phase2-acceptance.md) | Deutsch

Status: geplant, `NOT EXECUTED`. Umfang: Profil `nginx` dieses Repos
(`native-nginx-http-module`), HTTP/1.1, direktes lokales Backend. Ein Build
mit dem separaten OWASP-Upstream-Connector ist kein Nachweis für diese Route.

## Isolierten Lauf vorbereiten

Ohne Root-Rechte in einer isolierten oder kurzlebigen Testumgebung arbeiten.
NGINX und ein protokollierendes Echo-Backend nur an Loopback binden. Getrennte
Ports sowie laufspezifische Pfade für Konfiguration, PID, Logs und temporäre
Daten verwenden. Keine produktiven Listener oder Regelsätze übernehmen.
Parent- und Framework-Commit, NGINX-Build/Version, Modul- und
libModSecurity-Revision, effektive Route, Protokoll, Blocking-Modus,
Body-Prüfung und Proxy-Request-Pufferung festhalten. Eine neue Lauf-ID
verwenden. Der [NGINX-Leitfaden](nginx.de.md) dokumentiert
`make check-config-nginx` und `make full-lifecycle-nginx`. Erfasst die
ausgewählte Suite keinen Eingang am Backend, ist eine separate Einzelprobe nötig.

## Beide Ergebnisse prüfen

Nur künstliche POST-Daten verwenden. Body-Prüfung und Blocking aktivieren.
Eine Testregel in Phase 2 soll einen harmlosen Marker im Body mit HTTP 403
ablehnen. Pro Anfrage eine eigene Korrelations-ID verwenden. Das Backend
muss den Eingang vor der Antwort protokollieren. Client-Ergebnis,
WAF-Entscheidung und Backend-Protokoll demselben Lauf zuordnen.

| Fall | Client erwartet | WAF-Nachweis erwartet | Eingang am Backend erwartet |
| --- | --- | --- | --- |
| Normaler POST ohne Marker | 2xx vom Backend | Kein Deny für die ID | Genau ein Eingang mit dieser ID |
| POST mit künstlichem Marker | 403 | Deny der Phase-2-Testregel für die ID | Kein Eingang mit dieser ID |
| Normaler POST nach Ablehnung | 2xx vom Backend | Kein Deny für die ID | Genau ein Eingang mit dieser ID |

Beide Kontrolleingänge und die vollständige Ausgabe des Protokolls prüfen,
bevor ein fehlender Eintrag gewertet wird. 403 allein genügt nicht. Soll,
Ist, Regel-ID und Artefaktpfade festhalten. Wenn Aufbau oder Protokollierung
den Nachweis nicht ermöglichen: `BLOCKED`. Nicht ausgeführte Fälle bleiben
`NOT EXECUTED`, abweichende Ergebnisse sind `FAIL`. Beide Testprozesse
beenden und nur bereinigte Nachweise unter der Lauf-ID behalten.

Ein PASS gilt nur für diesen Fall, diese Konfiguration und diesen Commit.
Er ersetzt weder den ausgewählten Kernlauf im
[Readiness-Bericht](../../reports/current/readiness.de.md) noch Nachweise für
CRS, weitere Protokolle oder Routen. Er ist keine Produktivfreigabe.
