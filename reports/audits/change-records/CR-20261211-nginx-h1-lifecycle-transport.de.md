# Change Record

**Sprache:** [English](CR-20261211-nginx-h1-lifecycle-transport.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-nginx-h1-lifecycle-transport |
| UTC | 2026-12-11 |
| Parent-Basis | `931d778a` |

## Änderung

Beim nativen Lesen des Bodys einer Hauptanfrage erreichen dekodierte Bytes libModSecurity bereits vor der Ablage durch NGINX. Die Regel wird bei vollständigem Body ausgewertet. Für einen beim Lesen beobachteten Abbruch oder Timeout erfasst P2 den Hostgrund und verwendet den vorhandenen Cancellation-Vertrag. Hat ein anderer nativer Handler den Body eingelesen, wird die vorhandene Verarbeitung des gespeicherten Bodys verwendet.

Für kleine lokale Antworten, die in der ersten Body-Chain der Hauptanfrage vollständig vorliegen, findet die P4-Auswertung im Safe- oder Strict-Modus vor der Ausgabe statt. Deny verwendet die vorhandene native Fehlerfinalisierung. Eine unvollständige erste Chain gibt wartende Header frei und setzt das Streaming fort.

## Belege

Die lokalen Entwicklungsläufe verwenden NGINX 1.31.8 und libModSecurity 3.0.17. Die Abbruchproben beobachteten vor jeder Clientaktion acht übergebene Bytes, eine Cancellation und eine Freigabe. Der Idle-Timeout ergab intern 408 und einen leeren HTTP-Datenstrom zum Client. Der über zwei Chunks gesendete Marker löste nach dem zweiten Append eine vollständige 403-Antwort aus. In den lokalen P4-Kontrollen ergab Regel 1100301 HTTP 403 bei ungesendeten Originalheadern und ohne Ausgabe des Markers. Die Upstream-Streamingkontrolle lieferte das erste Byte vor EOS des Upstreams.

Native Framework-Belege und der offiziell gepinnte Vollauf brauchen ihre eigene Integration und Prüfung. Die gepinnte Engine führt P1-Drop als Deny aus.
