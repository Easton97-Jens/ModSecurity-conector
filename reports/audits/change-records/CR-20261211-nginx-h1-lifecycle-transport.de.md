# Change Record

**Sprache:** [English](CR-20261211-nginx-h1-lifecycle-transport.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261211-nginx-h1-lifecycle-transport |
| Datum (UTC) | 2026-12-11 |
| Basis-Revision | `931d778a` |


## Motivation und Problemstellung

Bei unterbrochenem nativem Requestbody-Lesen fehlten ein phasengenauer Transportbeleg und Engine-Eingang vor der Cancellation. Kleine vollständige lokale Antworten benötigten außerdem eine P4-Entscheidung vor der Ausgabe ihrer Originalheader.

## Akzeptanzkriterien

Tatsächlicher dekodierter Body-Eingang ist vor dem Abbruch nachzuweisen. Der Hostgrund wird erfasst und die native Transaktion genau einmal freigegeben. Eine vollständige erste lokale Antwortchain erlaubt ein tatsächliches Deny vor dem Commit. Streaming liefert weiterhin das erste Byte vor EOS des Upstreams.

## Implementierungsentscheidung und Begründung

Beim nativen Lesen des Bodys einer Hauptanfrage erreichen dekodierte Bytes libModSecurity bereits vor der Ablage durch NGINX. Die Regel wird bei vollständigem Body ausgewertet. Für einen beim Lesen beobachteten Abbruch oder Timeout erfasst P2 den Hostgrund und verwendet den vorhandenen Cancellation-Vertrag. Hat ein anderer nativer Handler den Body eingelesen, wird die vorhandene Verarbeitung des gespeicherten Bodys verwendet.

Für kleine lokale Antworten, die in der ersten Body-Chain der Hauptanfrage vollständig vorliegen, findet die P4-Auswertung im Safe- oder Strict-Modus vor der Ausgabe statt. Deny verwendet die vorhandene native Fehlerfinalisierung. Eine unvollständige erste Chain gibt wartende Header frei und setzt das Streaming fort.

## Geänderte Dateien

Die nativen NGINX-Access-, Body-, Header- und Logpfade, die Modulinitialisierung und der gemeinsame Requestkontext implementieren diese Grenzen. Die englische und deutsche Connector-Dokumentation beschreiben den Umfang.

## Ausgeführte Befehle

NGINX 1.31.8 wurde mit der gepinnten libModSecurity 3.0.17 gebaut. Native lokale Requestbody-, P4- und Streaming-Diagnosetreiber prüften die erzeugten Entwicklungsbuilds.

## Security-Auswirkung

Die bestehenden Engine-Interventions- und Cancellation-Verträge bleiben für die Durchsetzung maßgeblich. Tatsächliche native Ereignisse erfassen Bodyzähler und Hostgrund. Der begrenzte Pfad vor dem Commit erfordert einen bekannten positiven Content-Length bis 64 KiB und eine vollständige erste Chain der Hauptanfrage.

## Runtime-Evidence

Die lokalen Entwicklungsläufe verwenden NGINX 1.31.8 und libModSecurity 3.0.17. Die Abbruchproben beobachteten vor jeder Clientaktion acht übergebene Bytes, eine Cancellation und eine Freigabe. Der Idle-Timeout ergab intern 408 und einen leeren HTTP-Datenstrom zum Client. Der über zwei Chunks gesendete Marker löste nach dem zweiten Append eine vollständige 403-Antwort aus. In den lokalen P4-Kontrollen ergab Regel 1100301 HTTP 403 bei ungesendeten Originalheadern und ohne Ausgabe des Markers. Die Upstream-Streamingkontrolle lieferte das erste Byte vor EOS des Upstreams.

Alle 129 ausgewählten Fälle bestanden den privaten H1-Lauf auf Parent `7629a75f` und Framework `2ddb282d`. Der unabhängige kanonische Evidenzleser und die Transport-Hardening-Prüfung waren erfolgreich.

## Bekannte Einschränkungen

Die gepinnte libModSecurity 3.0.17 meldet Phase-1-Drop als Deny. Die zugehörigen Drop- und Abortfälle benötigen ein eigenständiges natives Engine-Ergebnis. Die offizielle gepinnte H1-Abnahme folgt nach der Integration dieser Parent-Revision.

## Verbleibende Risiken

Weitere Besitzer gespeicherter Bodys, dateibasierte Bodys, asynchrone Ausgabe und Antwortgrenzen benötigen die jeweils geltenden Regressionstests. CI am aktuellen Head und kanonische Evidenz bestimmen die Integrationsreife.

## Nicht ausgeführte Prüfungen mit Begründung

Die vollständige Lifecycle-Matrix auf den final integrierten Parent- und Framework-Revisionen steht aus. Die dokumentierten lokalen Läufe belegen die beobachteten Entwicklungspfade.

## Finaler Diff- und Review-Status

Parent-PR #520 ist für CI am aktuellen Head und Review geöffnet. Er enthält Connector-Änderungen und zweisprachige Dokumentation. Der Framework-Gitlink wird über den separaten Submodul-Update-Workflow geliefert.
