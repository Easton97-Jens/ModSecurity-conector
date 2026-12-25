# Betrieb und Sicherheit

**Sprache:** [English](operations-and-security.md) | Deutsch

## Schnellorientierung

Lesen Sie diesen Guide, bevor ein Connector außerhalb eines wegwerfbaren
lokalen Tests betrieben wird. Eine sichere Ausgangsbasis ist einfach:

- Listener, Admin-Endpunkte, Prozessoren und private Companions auf Loopback
  oder private UDS begrenzen, sofern Exposition nicht ausdrücklich geplant ist;
- generierte Runtime-/Build-/Evidence-Daten außerhalb des Source-Checkouts halten;
- begrenzte Request-/Response-, Header-, Message-/Frame-, Timeout- und
  Speicherlimits verwenden, statt Schutzmechanismen zu entfernen;
- Rules-Dateien, Sockets, Logs, Eventdateien, Credentials und Service-Identitäten
  nach Least Privilege schützen;
- niemals Secrets, Cookies, Authorization-Werte, Private Keys oder
  Request-/Response-Bodies in Run-IDs oder Review-Evidence schreiben.

Eine Beispielkonfiguration ist für sich allein kein sicheres Deployment.
Host-Exposition, TLS, Service-Accounts, Dateisystemrechte, Logging/Retention und
Netzwerkpolicy bleiben deployment-spezifische Entscheidungen.

## Geltungsbereich

Dieser Guide fasst repositoryweite Betriebs- und Sicherheitsgrenzen zusammen.
Er ist keine Produktions-Deployment-Anleitung und behauptet nicht, dass ein
Connector produktionsreif, laufzeitsicher, sicherheitsverifiziert,
CRS-verifiziert oder für jedes Protokoll beziehungsweise jeden Testcase
vollständig ist.

## Deployment-Grenze

Ein ausgewählter Connector wird nur mit seinem dokumentierten Host-Build,
seiner Konfiguration, seinen Regeln und Runtime-Voraussetzungen betrieben.
Build-, Cache-, Runtime-, Log- und Evidence-Verzeichnisse müssen außerhalb des
Checkouts beschreibbar sein. Das Repository schreibt keinen
entwicklerspezifischen absoluten Pfad vor.

| Bereich | Erforderliche Praxis | Grenze |
| --- | --- | --- |
| Build/Cache | Dokumentierte extern beschreibbare Roots und festgelegte/ausgewählte Inputs verwenden | Ein erfolgreicher Build ist kein Hostverkehrsnachweis |
| Runtime | Nur den ausgewählten Host/das Profil mit expliziten Inputs starten | Eine Startprüfung ist kein Request-/Response-Test |
| Evidence | Nicht geheime Run-ID und begrenzten Evidence-Root verwenden | Ein Lauf verallgemeinert nicht auf ein anderes Profil |
| Konfiguration | Nur geprüfte Host-, Runtime- und Regelinputs laden | Eine Konfigurationsprüfung ist kein Lifecycle-Ergebnis |

## Logs, Artefakte und Datenschutz

Logs und Artefakte sollen die minimal nötigen Metadaten enthalten, um eine
ausgewählte Beobachtung zu erklären. Result- und Eventdatensätze bleiben
payload-sicher. Zugangsdaten, Session-Material, Cookies, Authorization-Header,
private Schlüssel, Zertifikate, Request-Bodies, Response-Bodies oder
host-private Pfade gehören nicht in eingecheckte Dokumentation oder Artefakte.

Logausgabe wird in der Betriebsumgebung rotiert oder begrenzt. Behalten werden
die Run-ID, das ausgewählte Profil, die effektive nicht geheime Konfiguration,
die Connector-Identität und die Artefaktprovenienz, die der passende Validator
erfordert.

## Limits, Timeouts und Buffering

| Kontrolle | Betriebszweck | Sicherheitsgrenze |
| --- | --- | --- |
| Header- und Body-Limits | Ressourcenverbrauch vor der Verarbeitung begrenzen | Ein höheres Limit ist kein Nachweis für sicheres Buffering |
| Request-/Response-Timeouts | Host- oder Bridge-Wartezeit begrenzen | Eine Timeout-Einstellung beweist keine Cancellation-Semantik |
| Response-Body-Scope | Engine-Inspektion und Bytes beschränken | Keinen connector-eigenen vollständigen Response-Puffer einführen, außer ein dokumentiertes Host-Sicherheitsgate erfordert ihn; Apache hält normalisierte Ausgabe unter einem endlichen fail-closed Limit bis EOS zurück |
| Event-/Log-Limits | Diagnostik begrenzt und payload-sicher halten | Trunkierung muss wahrheitsgemäß dargestellt werden |

Exakte Parser-Defaults und Hostkontexte stehen in den vollständigen
Connector-Konfigurationsreferenzen, nicht in diesem Betriebsüberblick.

### Zulassung des HTTP-Autorisierungsdiensts

Der gemeinsame HTTP-Autorisierungsdienst verlangt einen expliziten Wert für
`--listen`. Er akzeptiert nur `127.0.0.1` und `localhost` (auf Loopback
normalisiert); jede andere Adresse lehnt er ab. Der Standardwert von
`--max-connections` ist `128`; ein Aufrufer kann einen Wert von `1` bis `1024`
wählen. Jeder zugelassene Socket behält die bestehenden absoluten Read- und
Response-Deadlines. Sind alle Zulassungsslots belegt, schließt der Dienst eine
neu angenommene Verbindung sofort, statt eine unbegrenzte Queue oder
Worker-Menge anzulegen. Nach Freigabe eines Slots wird eine spätere Verbindung
wieder zugelassen.

Zugelassene Verbindungen führen ihre Common-Runtime-Transaktionen parallel aus.
Nacheinander laufen nur Aufrufe in die Host-Bindung und Schreibzugriffe auf die
gemeinsame Event-Ausgabe. Das ist keine Durchsatz- oder Cancellation-Garantie
für eine langsame Engine-Transaktion. Der Dienst hat kein TLS, keine
Client-Authentisierung und keine Netzwerk-Policy. Er muss deshalb auf Loopback
neben einer authentisierten, netzwerkseitig eingeschränkten Host-Integration
bleiben.

### Private Sockets nach einem Absturz

Response-Companion, Envoy-Response-Observer und Traefik-Engine-Dienst legen ihr
privates UDS selbst an und entfernen es beim normalen Stopp. Nach einem Absturz
oder `SIGKILL` bleibt die Socket-Datei liegen. Der nächste Start entfernt diesen
Rest selbst, aber nur, wenn alle Bedingungen erfüllt sind: Das Elternverzeichnis ist
privat, der Pfad ist ein Socket desselben Benutzers, und kein Prozess lauscht
darauf. Jede andere Datei und der Socket eines laufenden Dienstes bleiben liegen,
und der Start schlägt fehl.

Jeder Dienst sollte ein eigenes `0700`-Verzeichnis bekommen, zum Beispiel über
systemd `RuntimeDirectory=` mit `RuntimeDirectoryMode=0700`. Zwei Instanzen mit
demselben Socket-Pfad dürfen nicht im selben Moment starten.

## Updates, Origin und Dependency-Behandlung

Quellattribution, Lizenzen, Origin-Metadaten, festgelegte Komponenteninputs und
Adaptermetadaten bleiben mit den eingecheckten Quellen konsistent. Eine
Komponente wird nur über ihren dokumentierten Source-/Buildprozess aktualisiert;
danach laufen die passenden Konfigurations-, Vertrags- und Evidence-Prüfungen.
Eine geänderte Source-Revision befördert kein historisches Ergebnis.

Repository und Framework unterscheiden eine fehlende optionale Voraussetzung
von einem stillen Fallback. Globale Komponenten werden nicht installiert,
beliebige System-Binaries nicht als Ersatz verwendet und Runtime-Abhängigkeiten
nicht heruntergeladen, sofern der aufgerufene dokumentierte Workflow dies nicht
ausdrücklich erlaubt und aufzeichnet.

Connector-lokale <code>ORIGIN.md</code>, Source-Maps, Lizenzmaterial und
Adaptermetadaten bleiben die detaillierten Provenienzdatensätze. Hier bleibt
genug repositoryweiter Kontext erhalten, um zu erklären, dass ein
importierter/Upstream-Pfad kein Implementierungs- oder Laufzeitclaim ist.

| Komponente | Source-URL | Beobachteter Commit | Beobachtete Version | Lizenz |
| --- | --- | --- | --- | --- |
| ModSecurity-apache | https://github.com/owasp-modsecurity/ModSecurity-apache | <code>0488c77f69669584324b70460614a382224b4883</code> | <code>v0.0.9-beta1-26-g0488c77</code> | Apache-2.0 |
| ModSecurity-nginx | https://github.com/owasp-modsecurity/ModSecurity-nginx | <code>9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846</code> | <code>v1.0.4-14-g9eb44fd</code> | Apache-2.0 |

Apache-Attribution bleibt unter <code>licenses/apache/</code> und
<code>connectors/apache/ORIGIN.md</code>; produktive Apache-Quellen und
Autotools/APXS-Inputs sind adapter-eigen. NGINX-Attribution bleibt unter
<code>licenses/nginx/</code> und <code>connectors/nginx/ORIGIN.md</code>;
produktive Modulquellen und Konfiguration sind adapter-eigen. Die aufgezeichnete
NGINX-Phase-4-Source-Änderung aus
https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/377 bei
<code>3d72b004ff27a78ea19c6b945870e2cae62a97ac</code> befördert
<code>RESPONSE_BODY</code> nicht.

| Engine-Referenz | Source-URL | Beobachteter Commit | Beobachtete Version | Lizenz |
| --- | --- | --- | --- | --- |
| ModSecurity v2 | https://github.com/owasp-modsecurity/ModSecurity | <code>02eed22d74667b32091eece088a8ebdf64b6ba67</code> | <code>v2.9.13</code> | Apache-2.0 |
| ModSecurity v3 | https://github.com/owasp-modsecurity/ModSecurity | <code>0fb4aff98b4980cf6426697d5605c424e3d5bb60</code> | <code>v3.0.15</code> | Apache-2.0 |

Upstream-Git-Verzeichnisse oder generierte Build-Artefakte werden nicht
importiert. Origin-Maps und Lizenzkopien werden bei Änderungen importierter
Dateien aktualisiert. Jede künftige Source-Reduktion erfordert erhaltene
Attribution und passende isolierte Build-/Smoke-Evidence; die Git-Historie
bewahrt die entfernte Planungschronologie.

## Fehlerbehebung

| Symptom | Erste Prüfung | Nicht folgern |
| --- | --- | --- |
| Build- oder Konfigurationsfehler | Ausgewählter Compiler-/Build-Guide und Host-Config-Check-Ausgabe | Einen Source-Fehler ohne die gemeldete Stufe zu prüfen |
| Fehlende Runtime-Komponente | Deklarierte Komponenten-/Root-Variable und Blocked-Prerequisite-Ausgabe | Dass eine nicht zusammenhängende System-Binary gleichwertig ist |
| Unerwartetes P4-Ergebnis | Connector-Guide, Phase-Event, Commit-/EOS-Metadaten und ausgewähltes Profil | Eine Strict-Client-Aktion allein aus einem Regelmatch |
| Report-/Statusabweichung | Run-ID, effektive Konfiguration, normalisierte Records und Validator-Ausgabe | Dass eine generierte Zusammenfassung roher Laufzeitbeweis ist |

## Lighttpd-No-CRS-Fixture-Grenze

Der Lighttpd-No-CRS-Fixture-Lifecycle ist durch einen vertrauenswürdigen
Namespace-Runner isoliert. Root-eigene `/usr/bin/unshare`, das feste
`/usr/bin/dash` und `/usr/bin/mount` und danach `/usr/bin/bwrap` errichten eine
private User-, Mount- und PID-Grenze. Das Shell-Setup macht die Propagation
privat und mountet ein privates `nosuid,nodev,noexec`-tmpfs auf `/tmp`. Bwrap
stellt nur minimale schreibgeschützte System- und Runtime-Binds sowie den
exakten Task-eigenen Smoke-Root als einzigen beschreibbaren Bind bereit; der
Fixture-Root besitzt den Modus 0700.

Das Namespace-Setup ist die eng begrenzte privilegierte Komponente. Es muss
leere effektive, erlaubte, vererbbare, ambient und Bounding-Capability-Sets
sowie aktiviertes `no_new_privs` bestätigen, bevor der Harness fortfährt. Der
Harness behält keine Setup-Capability. Fehlende Capabilities,
Namespace-Unterstützung oder eine Voraussetzung für Execution-Isolation führen
zu einem fail-closed Abbruch; es gibt keinen Fallback aus Pfadprüfung und
anschließendem `rmdir`.

Die regulären und fehlerbedingten Lifecycles – Erfolg, Fixture-/Setup-Fehler,
Testfehler, Timeout, Signal, Helper-Absturz und teilweise Initialisierung –
beenden die Kindprozessgruppe und geben den privaten Namespace frei. Der finale
Namespace-State-Verifier prüft ausschließlich Capability-Sets, `no_new_privs`,
den Mount-Zustand und die Device/Inode-Identität (`dev:ino`) des festen
Fixture-Roots. Der Descriptor-I/O-Cleanup-Befehl prüft separat das
Allowlist-Inventar der Fixture-Blätter, behält jedes Blatt und löscht nichts
beziehungsweise löst den Fixture-Pfad nicht erneut auf. Alle Blätter und das
Verzeichnis verschwinden beim Abbau des privaten tmpfs-Namespace.

Bedrohungsmodell: Ein Prozess mit derselben UID kann den alten Fixture-Pfad
zwischen Inode-Prüfung und Löschung über einen Pfad umbenennen, ersetzen oder
neu anlegen. Der private Mount-Namespace und der kontrollierte beschreibbare
Root machen die Namespace-Freigabe zur Cleanup-Operation, sodass das
Host-Pfad-Race kein fremdes Verzeichnis zur Löschung auswählen kann.

Der verschachtelte lokale Validierungscontainer besitzt nur eine einzeilige
UID-/GID-Map und kann den vollständigen Produktionspfad für Nicht-root nicht
ausführen. Das bleibt eine lokale Validierungsgrenze und rechtfertigt keine
Abschwächung des fail-closed-Gates.

## Hardening-Backlog und Nicht-Claims

Transport-Hardening, Cancellation-Verhalten, Strict Late Intervention,
Performance, Protokollabdeckung, CRS-Vergleich, Restart-Verhalten und
erweiterte Katalogabdeckung bleiben getrennt evidence-gesteuert. Sie werden als
begrenzte Arbeitspunkte in aktuellen Reports oder Connector-Guides geführt,
statt historische Status-Snapshots in diesem Dokument zu bewahren.

## Verwandte Referenzen

- [Architektur](architecture.de.md)
- [Konfiguration](configuration.de.md)
- [Tests und Nachweise](testing-and-evidence.de.md)
- [Build-Dokumentation](build/README.de.md)
- [CI-Sicherheitswerkzeuge](security/ci-security-tooling.de.md)
- Connector-lokale <code>ORIGIN.md</code> und Source-Maps
