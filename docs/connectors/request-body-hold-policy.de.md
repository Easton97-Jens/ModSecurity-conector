# Request-Body-Hold-Richtlinie

**Sprache:** [English](request-body-hold-policy.md) | Deutsch

Beschlossen am 14.12.2026. Dieses Dokument legt eine Projektanforderung fest,
kein Runtime-Ergebnis. Die Connector-Leitfäden beschreiben das ausgelieferte
Verhalten; diese Richtlinie definiert den geforderten Endzustand und die
Acceptance-Evidenz, die eine Route dorthin befördert.

## Anforderung

- In jedem ausgewählten Routenprofil, das ein disruptives Request-Ergebnis
  erzeugen kann (Blocking-Profile: <code>safe</code>, <code>strict</code>,
  <code>all</code> mit <code>SecRuleEngine On</code>), darf der Connector
  Request-Body-Bytes vor Abschluss des Common-Phase-2-Urteils nicht an den
  Upstream freigeben. Bei einem Phase-2-Deny erhält das Backend null
  Body-Bytes.
- Inkrementelles Senden bleibt nur für den P4-Response-Body-Pfad nach der
  Response-Commitment erlaubt, gemäß der
  [Runtime-Failure-Policy](runtime-failure-policy.de.md). Die Request-Phasen
  P1--P3 warten auf ihr Urteil.
- <code>off</code> und <code>DetectionOnly</code> erzwingen keine Urteile;
  dort ist der Hold nicht erforderlich, und Streaming-Modi bleiben für diese
  nicht-blockierenden Betriebsformen verfügbar.
- Ein Hold-Modus ist keine Präfix-Inspektion. Angebotene, zurückgehaltene und
  belegt inspizierte Bytes sind verschiedene Fakten; unvollständige,
  limitierte oder fehlgeschlagene Eingabe scheitert fail-closed, statt ein
  Präfix weiterzuleiten.

## Mechanismus und Ist-Zustand je Route

| Route | Hold-Mechanismus | Aktueller Default | Lücke zu dieser Richtlinie |
| --- | --- | --- | --- |
| NGINX nativ | Access-Phase liest den vollständigen Body vor dem Upstream-Dispatch | Hält bereits, auch bei HTTP/2 und HTTP/3 | Keine |
| lighttpd gepatcht | Host hält die Request-Queue, bis natives P2 abgeschlossen ist | Hält bereits | Keine |
| HAProxy HTX | <code>option http-buffer-request</code> plus <code>request-body-mode buffered</code> | Von den sperrenden Beispielkonfigurationen (`safe`, `strict`, `all`) gewählt; ohne diese Einstellungen wird der Body durchgereicht | Keine mit diesen Einstellungen. Ein Body, der nicht in `tune.bufsize` passt, bekommt `413` |
| Apache nativ | Prüfung vor dem Weiterleiten | Nur Entwurf, nicht umgesetzt | Umsetzung und Host-Abnahme erforderlich; bis dahin erfüllt Apache diese Richtlinie nicht |

Die lokalen Tests vom 25.12.2026 haben das Backend direkt beobachtet: Bei
NGINX, lighttpd und HAProxy in der Einstellung oben erreichte eine gesperrte
Anfrage das Backend nicht, weder mit `Content-Length` noch in Chunks. Bei
Apache erreichte eine gesperrte Anfrage mit Chunks das Backend.

## Acceptance-Evidenz je Route

Eine Route erfüllt diese Richtlinie nur mit einem aktuellen Host-Lauf, der
alles Folgende zeigt. Komponenten- oder Source-Evidenz ersetzt das nicht.

1. Backend-Receipt-Probe: ein Phase-2-Deny mit Fixed-Length-Body und mit
   Chunked-Body; das aufzeichnende Backend sieht null Body-Bytes und keine
   partielle Body-Zustellung.
2. Keep-alive: ein folgender Request auf derselben Verbindung verhält sich
   normal.
3. Fail-closed: Hold-Kapazitätserschöpfung, Spool-, Timeout- und Limit-Fehler
   lehnen ab oder brechen ab, statt weiterzuleiten.
4. P4 unverändert: Response-Streaming folgt der bestehenden Policy, und der
   Lauf zeichnet die tatsächlich sichtbaren Ergebnisse auf.
5. Profilumfang: der Lauf nennt das Profil; <code>off</code>- und
   <code>DetectionOnly</code>-Läufe erheben keinen Blocking-Claim.

## Ausrollung

- Jeder Connector stellt in einer eigenen Änderung seinen Blocking-Default um
  und ergänzt seine Acceptance-Evidenz; beteiligte gepinnte Framework-Fälle
  sind Framework-first. Offen ist nur noch Apache.
- Nachdem eine Route die Richtlinie erfüllt, verweisen ihr Leitfaden, ihr
  Capability-Manifest und die
  [Body-Inspection-Review-Matrix](../body-inspection-review-matrix.de.md)
  auf dieses Dokument, statt die Streaming-Grenze als akzeptierten Zustand
  zu beschreiben.
