# Request-Body-Hold-Richtlinie

**Sprache:** [English](request-body-hold-policy.md) | Deutsch

Am 14.12.2026 für die früheren C-/Go-Pfade beschlossen und als Rust-Migrationsziel
erhalten. Dies ist eine Anforderung, kein aktuelles Rust-Laufzeitergebnis.
Rust-Crate-Leitfäden und Quellen beschreiben implementiertes Verhalten; die
vollständige Profilabnahme bleibt 0/10. Die Referenzmechanismen unten belegen
keine Rust-Parität.

## Anforderung

- In jedem ausgewählten Routenprofil, das ein disruptives Request-Ergebnis
  erzeugen kann (Blocking-Profile: <code>safe</code>, <code>strict</code>,
  <code>all</code> mit <code>SecRuleEngine On</code>), darf der Connector
  Request-Body-Bytes vor Abschluss des Common-Phase-2-Urteils nicht an den
  Upstream freigeben. Bei einem Phase-2-Deny erhält das Backend null
  Body-Bytes.
- Inkrementelles Senden bleibt nur für den P4-Response-Body-Pfad nach der
  Response-Commitment erlaubt, gemäß der
  [Rust-Lebenszyklusübersicht](../architecture.de.md#connector-neutraler-kern). Die Request-Phasen
  P1--P3 warten auf ihr Urteil.
- <code>off</code> und <code>DetectionOnly</code> erzwingen keine Urteile;
  dort ist der Hold nicht erforderlich, und Streaming-Modi bleiben für diese
  nicht-blockierenden Betriebsformen verfügbar.
- Ein Hold-Modus ist keine Präfix-Inspektion. Angebotene, zurückgehaltene und
  belegt inspizierte Bytes sind verschiedene Fakten; unvollständige,
  limitierte oder fehlgeschlagene Eingabe scheitert fail-closed, statt ein
  Präfix weiterzuleiten.

## Referenzmechanismen und aktuelle Rust-Lücken

| Route | Früherer C-/Go-Mechanismus oder Ziel | Rust-Quelle und fehlender Nachweis |
| --- | --- | --- |
| [NGINX nativ](../../modsecurity-connectors/nginx/README.de.md#besitz-und-phasen) | Die Access-Phase hielt den Body vor der Upstream-Weitergabe. | Rust liest den Body vor P2-Abschluss; vollständige Fixed-/Chunked-Receipt-, Fehler- und Profilabnahme bleibt zu belegen. |
| [lighttpd Stock-Sidecar](../../modsecurity-connectors/lighttpd/README.de.md) | Privater Spool mit Replay nach P2-Freigabe. | Rust hat einen privaten Spool; vollständige Hold-/Fehler- und client-sichtbare Abnahme bleiben zu belegen. |
| [lighttpd gepatcht](../../modsecurity-connectors/lighttpd/README.de.md#natives-gepatchtes-plugin) | Die Host-Request-Queue blieb bis P2 erhalten. | Rust bildet geliehene Body-Bereiche ab; vollständiger Pre-Upstream-Hold und Fehlernachweise fehlen noch. |
| [HAProxy HTX](../../modsecurity-connectors/haproxy/README.de.md#native-direkte-htx-engine) | Blocking-Beispielbündel wählten `http-buffer-request` und gepufferten Modus. | Der aktuelle direkte Rust-Pfad sagt kein Zurückhalten der Anfrage zu; Gate portieren und prüfen. |
| [Envoy ext_proc](../../modsecurity-connectors/engvoyext_proc/README.de.md) | Blocking-Vorlagen wählten gepufferten Request-Modus. | Rust akzeptiert den ausgewählten gepufferten Modus; vollständige Hold- und Chunked-Body-Host-Abnahme bleibt zu belegen. |
| [Traefik nativ UDS](../../modsecurity-connectors/traefik/README.de.md#asynchroner-produktdienst) | Die Go-Middleware wählte ein privates `requestHoldDirectory`. | Rust-Dienstarbeit belegt keinen Host-Middleware-Hold; Host-Pfad portieren und prüfen. |
| [Apache nativ](../../modsecurity-connectors/apache/README.de.md#direktiven-und-lebenszyklus) | Früherer Entwurf eines Pre-Forward-Gates. | Rust nutzt privaten APR-Spool mit Replay; GETLINE, Filtermodi und vollständige Host-Abnahme bleiben offen. |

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

- Jeder Rust-Pfad wählt und prüft sein Blocking-Profil-Gate in einer eigenen
  Änderung; wiederverwendbare Framework-Fälle werden zuerst im Framework
  aktualisiert. Die vollständige Nachweismatrix oben gilt für jeden Pfad,
  einschließlich NGINX und lighttpd.
- Nach Erfüllung des Ziels Rust-Crate-Leitfaden, Capability-Deklaration und
  [Rust-Architektur](../architecture.de.md#verhaltenserhalt) mit exakt
  quellgebundenen Nachweisen aktualisieren. Bis dahin die Lücke statt eines
  behaupteten Abnahmezustands festhalten.
