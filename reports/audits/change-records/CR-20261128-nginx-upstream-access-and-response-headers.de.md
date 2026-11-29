# Change Record: CR-20261128-nginx-upstream-access-and-response-headers

**Sprache:** [English](CR-20261128-nginx-upstream-access-and-response-headers.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261128-nginx-upstream-access-and-response-headers |
| Datum (UTC) | 2026-11-28 |
| Basis-Revision | `48c4672dc07458411288570515bb8357f1e9e581` |

## Motivation und Problemstellung

Upstream-master von ModSecurity-nginx ist 33 Commits über die importierte
Basis `9eb44fd9ab0988756e1ab8ce5aa5548ddbe57846` hinaus, bis
`8de0e0ec5b786d9a6f2d23133f63eced730b2f7d`. Ein Abgleich mit dem
adapter-eigenen Source ergab einen Sicherheitsfehler und zwei Fehler in der
Sicht der Regeln, die auch den Parent-NGINX-Connector betreffen:

1. Upstream #410: Der Connector läuft in `NGX_HTTP_ACCESS_PHASE` und gab den
   401/403/407-Status einer Regel an `ngx_http_core_access_phase()` zurück.
   Unter `satisfy any` wertet dieser Checker den Status als eine Stimme und
   liefert die Anfrage aus, wenn `allow`, `auth_basic` oder `auth_request` den
   Client zulässt. Eine von einer Regel abgelehnte Anfrage wurde dann
   ausgeliefert (WAF-Bypass), während Error- und Audit-Log eine Ablehnung
   verzeichneten.
2. Offener Upstream-PR #421: Der Chunked-Filter von NGINX läuft nach dem
   Connector, daher sahen die Regeln `Transfer-Encoding`-/`Connection`-/
   `Content-Length`-Werte, die von dem abweichen, was NGINX sendet.
3. Offener Upstream-PR #423: Die terminalen Header-Filter von NGINX machen
   nach dem Connector aus einem relativen `Location` eine absolute URL, daher
   sahen die Regeln den relativen Wert.

Außerdem fehlte die defensive Kontextprüfung im Request-Body-Post-Handler aus
Upstream #411. Der Nutzer hat beauftragt, #410, die Kontextprüfung, #421 und
#423 zu übernehmen und sie bei jedem Connector anzuwenden, bei dem derselbe
Fehler besteht.

## Akzeptanzkriterien

- Unter `satisfy any` wird eine Intervention der Request-Phasen durchgesetzt,
  einschließlich Request-Body- und Body-Limit-Fällen; unter `satisfy all`
  wird der Status weiter an den Checker zurückgegeben, sodass `auth_delay`
  greift.
- Der Connector meldet dem Access-Phase-Checker nie `NGX_OK`.
- Auf HTTP/1.x sehen die Regeln das `Transfer-Encoding`, `Connection` und bei
  Trailern das fehlende `Content-Length`, das NGINX sendet; HTTP/2 und HTTP/3
  behalten die bestehende Hop-by-Hop-Unterdrückung.
- Mit `absolute_redirect on` enthält `RESPONSE_HEADERS:Location` die absolute
  URL, die NGINX über HTTP/1.1, HTTP/2 und TLS sendet; mit
  `absolute_redirect off` bleibt der relative Wert erhalten.
- `ngx_http_modsecurity_request_read()` behandelt einen fehlenden Kontext mit
  Alert-Log und 500 statt einer NULL-Dereferenzierung.
- Die anderen fünf Host-Familien sind auf dieselben Fehlerklassen geprüft.
- Der native NGINX-Compile-Check für C17, C23 und c2y besteht mit
  `-Wall -Wextra -Werror`.

## Implementierungsentscheidung und Begründung

- `ngx_http_modsecurity_access_result()` wird einmal an jedem Ausgang von
  `ngx_http_modsecurity_access_handler()` angewendet statt an den fünf
  Upstream-Aufrufstellen, weil der Parent-Access-Handler die Ergebnisse von
  Header, Body und Wiedereinstieg über
  `ngx_http_modsecurity_request_result()` und
  `ngx_http_modsecurity_request_terminal_status()` bündelt. Ein Status ab 300
  wird unter `satisfy any` mit `ngx_http_finalize_request()` finalisiert und
  als `NGX_DONE` gemeldet, unter `satisfy all` unverändert zurückgegeben.
  `NGX_OK` wird als `NGX_DECLINED` gemeldet: Unter `satisfy any` würde
  `NGX_OK` Zugriff gewähren und `deny`/`auth_basic` überspringen. Der aktuelle
  Handler gibt kein `NGX_OK` zurück; die Abbildung verhindert eine spätere
  Regression.
- Die Kontextprüfung läuft wie upstream nach `r->main->count--`, damit das
  folgende `ngx_http_finalize_request()` die Referenz freigibt, die
  `ngx_http_read_client_request_body()` genommen hat.
- `ngx_http_modsecurity_chunked_outcome()` und `ngx_http_modsecurity_location()`
  folgen Upstream #421/#423 mit `const`-Anpassungen. Sie werden von den
  bestehenden Parent-Resolvern und von der auf
  `ngx_http_modsecurity_next_header()` aufbauenden Response-Header-Schleife
  genutzt. Die Parent-Guards für HTTP/2 und HTTP/3 in den Resolvern für
  `Connection` und `Transfer-Encoding` bleiben vorgeschaltet.
- Upstream #366, #379 und die `create_ctx()`-/`Server`-Teile von #411 waren
  im Parent-Source bereits abgedeckt und werden nicht erneut angewendet.
  Upstream-Dokumentation, CI, `.oss-scanner` und Test::Nginx-Dateien werden
  nicht importiert.
- Connectorübergreifende Prüfung, mit dem Ergebnis, dass kein anderer
  Connector eine Änderung braucht:
  - Apache führt Phase 1 in `post_read_request` und Phase 2 in `fixups` aus
    (`connectors/apache/src/mod_security3.c`). Beide liegen außerhalb der
    `Satisfy Any`-Kombination aus Zugriffsprüfung und Authentifizierung, und
    ein Fehlerstatus dort ist endgültig. Seine Body-Filter prüfen den Kontext
    bereits. Apache synthetisiert keine Hop-by-Hop-Response-Header für die
    Regeln und schreibt `Location` nach der Inspektion nicht um.
  - Der native HAProxy-HTX-Filter setzt mit `http_reply_and_close()` durch.
    Beim SPOE-Profil entscheidet die `http-request`-Regelreihenfolge des
    Betreibers; das ist Konfiguration, kein Connector-Code. Keine
    synthetischen Hop-by-Hop-Header.
  - Die Envoy-Pfade ext_proc/ext_authz und die Traefik-Pfade
    native/forwardAuth setzen über eine sofortige bzw. lokale Response durch;
    kein späteres Zugriffsmodul kann die Anfrage zulassen. Envoy filtert
    Hop-by-Hop-Header heraus, und Traefik setzt `Location` nur für seinen
    eigenen Redirect.
  - lighttpd kennt keine ODER-Kombination von Zugriffsmodulen. Sein
    Request-Body-Hook prüft den Kontext bereits, und der Stock-Sidecar
    entfernt `Connection`/`Keep-Alive`.

## Geänderte Dateien

- `connectors/nginx/src/ngx_http_modsecurity_access.c`
- `connectors/nginx/src/ngx_http_modsecurity_header_filter.c`
- `connectors/nginx/SOURCE_MAP.json`
- `connectors/nginx/ORIGIN.md`, `connectors/nginx/ORIGIN.de.md`
- `connectors/nginx/README.md`, `connectors/nginx/README.de.md`
- `reports/audits/change-records/CR-20261128-nginx-upstream-access-and-response-headers.md`,
  `reports/audits/change-records/CR-20261128-nginx-upstream-access-and-response-headers.de.md`
- `docs/AI-HANDOFF.md`, `docs/AI-HANDOFF.de.md`

## Ausgeführte Befehle

Alle Befehle liefen im Task-Worktree auf dem Branch
`claude/nginx-upstream-sync-20261128` mit der run-privaten Umgebung aus
`.codex/bin/msc-test-env.sh` (`MSC_RUN_ID=nginx-upstream-sync-20261128`).

| Befehl | Ergebnis |
| --- | --- |
| `SECURITY_TOOLS_AUTO=0 rtk make check-nginx-c-standards` | bestanden: C17, C23 und c2y kompilieren mit `-Wall -Wextra -Werror` |
| `rtk bypass sh modules/ModSecurity-test-Framework/ci/provisioning/prepare-nginx-build.sh` (`NGINX_PROTOCOL_PROFILE=h1` und `h1-h2`, Fix und `origin/master`-Baseline) | bestanden: vier NGINX-1.31.8-Builds mit dem gepinnten libModSecurity-v3.0.17-Präfix; `ldd` löst `libmodsecurity.so.3` und `libpcre2-8.so.0` aus dem Codex-Komponenten-Cache auf, nicht aus `/usr/lib` |
| run-privater H1-Regressionsclient (39 Prüfungen), Fix und Baseline | Fix 35/39, Baseline 20/39; die vier verbleibenden Abweichungen sind lokale Common-Regeln (siehe unten) |
| run-private H2/TLS-Prüfungen mit `curl` (8 Prüfungen), Fix und Baseline | Fix 8/8, Baseline 4/8 |
| `rtk make check-bilingual-docs` | bestanden |
| `rtk make check-doc-links` | bestanden |
| `rtk make check-variable-documentation` | bestanden |
| `rtk make check-nginx-c-standard-wiring` | bestanden |
| `ci/tools/new-change-record.py check` | bestanden (nur Struktur) |
| `rtk bypass git diff --check` | bestanden |
| `rtk make check-nginx-common-adoption` mit dem gepinnten Framework `b4d619127a3fbd2a4074998e874c592d693413b9` | fehlgeschlagen: „reviewed validated wrapper surface“ und „reviewed synthetic and chained traversal“; der gepinnte Vertrag verlangt, dass verkettete Header unverändert übergeben werden, was #423 für `Location` bewusst ändert |
| derselbe Checker aus dem Framework-Branch `claude/nginx-location-contract-20261128` | bestanden (77/77) für diesen Branch und für `origin/master` |
| lokale Pin-Vorbereitung: `ci/tools/sync-framework-component-versions.py --validate`/`--sync`/`--check` und `--verify-primary --staged` für Framework `3ee3ac86a76e4b732a366bd3c72ca3e9213f0216`; `.codex/bin/validate-codex-inheritance.py --check`; `rtk make check-nginx-common-adoption` mit diesem Pin | alle bestanden; den Commit verweigerte der Sonar-Pre-Commit-Hook, der einen gestagten Gitlink nur mit betreiberseitiger Freigabe zulässt, daher wurde die lokale Vorbereitung verworfen |
| Start des Workflows `update-submodules.yml` (Run `46236663674`) | erfolgreich; Parent-PR #465 mit identischem Pin-Diff, gemergt als `master` `0c2698a2f75993510be85403827524f3d1958b77` |
| SonarCloud an diesem PR bei `f8f4bfa0234511794a79774807ff0a522f33b986` | Quality Gate bestanden mit zwei neuen MINOR-Code-Smells `c:S1659` in `ngx_http_modsecurity_header_filter.c` (`ngx_uint_t port, https;`, `ngx_str_t key, value;`) |
| Framework-PR #195 (Vertrag akzeptiert eine Deklaration pro inspizierter Kopie), Parent-Pin-PR #466 aus `update-submodules.yml`, serverseitiges Branch-Update dieses PR | gemergt als Framework-`master` `987cd75434a7fd46d18b5140cc35e45ec36a57c7` und Parent-`master` `252991a5aeb045683d0b0bc14ce44894658a9005`; dieser Branch bei `51fbad1860b9fe601ccd9e1499cf920674a7953c` |
| `rtk make check-nginx-c-standards`, `check-nginx-common-adoption`, `check-nginx-c-standard-wiring` mit Framework `987cd75434a7fd46d18b5140cc35e45ec36a57c7` nach Aufteilung beider Deklarationen | bestanden (Compile-Ebene; die Änderung betrifft nur Deklarationen, daher kein neuer Laufzeittest) |

## Security-Auswirkung

Grenze: die NGINX-Access-Phase. Voraussetzung für den Bypass: eine Location
mit `satisfy any` und ein Zugriffsmodul, das den Client zulässt
(vertrauenswürdige Adresse, Basic-Auth-Benutzer, erfolgreiches
`auth_request`). Auswirkung vor dem Fix: Ein solcher Client wurde trotz einer
ModSecurity-Entscheidung 401/403/407 in Phase 1 oder 2 bedient,
einschließlich Request-Body-Regeln und `SecRequestBodyLimitAction Reject`,
und die Response wurde nicht inspiziert. Nicht authentifizierte Clients, die
kein Zugriffsmodul zulässt, wurden ohnehin abgewiesen. Nach dem Fix sind
solche Interventionen in beiden Modi endgültig. Der Connector kann über
`NGX_OK` keinen Zugriff mehr gewähren.

Die Änderungen aus #421/#423 verbessern die Treue der Regelsicht.
Verhaltensänderung: `RESPONSE_HEADERS:Location` enthält bei aktivem
`absolute_redirect` jetzt die absolute URL. Regeln gegen einen relativen Pfad
(zum Beispiel `@beginsWith /admin`) müssen angepasst werden. Die eigenen
Response-Header von NGINX werden nicht verändert. Es werden keine
Zugangsdaten, Request-Bodies oder Payloads aufgezeichnet.

## Runtime-Evidence

Run-ID `nginx-upstream-sync-20261128`, NGINX 1.31.8 aus dem gepinnten Archiv
gebaut (SHA-256 `0652b760b3b772d2ec17b47c2fc15d9a95e6fe35cd5b877eadc1a62d9bc75af1`),
libModSecurity `1925753989ccce977cdaae417b55c9726c7cf02c` (v3.0.17), keine
CRS- oder MRTS-Regeln. Die Szenarien bilden Upstream
`tests/modsecurity-satisfy.t` und die Testdateien der PRs #421/#423 nach.
Baseline ist der unveränderte Connector-Source aus `origin/master`.

| Szenario | Baseline | Fix |
| --- | --- | --- |
| `satisfy any`, Regel 401/403 in Phase 1 und 2 | 200 (ausgeliefert) | 401/403 |
| `satisfy any`, Regel 407 in Phase 1 und 2 | 200 (ausgeliefert) | 403 (Common-Normalisierung) |
| `satisfy any`, Request-Body-Regel 403 | 405 (Static-Handler erreicht) | 403 |
| `satisfy any`, Body-Limit-Reject in einem und zwei Buffern | 405 | 403 |
| `satisfy any`, Redirect 302 und unauffällige Anfragen | 302/200/405 | unverändert |
| `satisfy all`, Regel 401 mit `auth_delay 1s` | 401 nach 1,003 s | 401 nach 1,001 s |
| HTTP/1.1-Chunked-Response, Regel auf `Transfer-Encoding: chunked` | 200 (nicht gesehen) | 403 (gesehen) |
| `chunked_transfer_encoding off` / HTTP/1.0-Keep-Alive, Regel auf `Connection != close` | 403 | 200 |
| Trailer: `Transfer-Encoding` gesehen / `Content-Length` fehlt | 200 / 403 | 403 / 200 |
| Guards für HTTP/1.0, HEAD, bekannte Länge, HTTP/1.1-Keep-Alive | unverändert | unverändert |
| absolutes `Location` (Host, `server_name_in_redirect`, `port_in_redirect off`) | 301 (relativ gesehen) | 403 (absolut gesehen) |
| `absolute_redirect off`, anderer Host | unverändert | unverändert |
| HTTP/2: `satisfy any`, Block 403 | 200 | 403 |
| HTTP/2: kein `Transfer-Encoding`/`Connection` gesehen | 200 | 200 |
| HTTP/2 und HTTP/1.1 über TLS: absolutes `https://`-`Location` | 301 | 403 |
| HTTP/1.1 über TLS: Chunked gesehen | 200 | 403 |

Vier Upstream-Erwartungen gelten für diesen Connector nicht: Die
Common-Block-Status-Tabelle lässt 407 nicht zu und setzt den Standard-Status
403 ein, der weiterhin durchgesetzt wird; und der Common-Request-Mapper weist
eine HTTP/1.0-Anfrage ohne `Host` mit 400 ab (`missing hostname`), sodass der
`Location`-Zweig „lokale Adresse“ bei aktivem ModSecurity nicht erreichbar
ist. Rohergebnisse:
`/var/tmp/codex/ModSecurity-conector/runs/nginx-upstream-sync-20261128/rt-{fix,base}/results.json`
und `rt-h2-{fix,base}/results.txt`.

## Bekannte Einschränkungen

- HTTP/3 wurde weder gebaut noch ausgeführt. Der HTTP/3-Zweig von
  `ngx_http_modsecurity_location()` (`https`-Schema) und der unveränderte
  H3-Hop-by-Hop-Guard sind nur auf Source-Ebene geprüft.
- Die Kontextprüfung im Request-Body-Post-Handler ist defensiv; kein Test
  erreicht einen fehlenden Kontext.
- Der Graceful-Shutdown-Zweig des `Connection`-Resolvers
  (`ngx_terminate`/`ngx_exiting`) wurde nicht ausgeführt.
- Filter, die nach dem Connector laufen und die Länge ändern (gzip, range),
  werden weiterhin nicht nachgebildet, wie Upstream #421 dokumentiert.
- Die Laufzeitprüfungen liefen mit `master_process off` und ohne
  CRS-/MRTS-Regeln. Sie sind fokussierte run-private Evidence, kein
  kanonischer Lifecycle, Framework-Fall oder Matrix-Ergebnis.

## Verbleibende Risiken

- Die PRs #421 und #423 waren upstream noch offen. Ihre endgültige
  Upstream-Form kann abweichen und einen weiteren Abgleich erfordern.
- Deployments mit Regeln auf relative `Location`-Werte ändern ihr Verhalten.
- Die Upstream-PRs #414, #416 und #417 berühren dieselben Resolver; eine
  spätere Übernahme braucht ein sorgfältiges Zusammenführen.

## Nicht ausgeführte Prüfungen mit Begründung

- `make smoke-nginx` und andere Spezial-Smokes: archivierter Katalog, der
  eine ausdrückliche `ON_DEMAND_TESTS=1`-Freigabe braucht; die fokussierten
  Vorher/Nachher-Prüfungen decken das geänderte Verhalten ab.
- Kein neuer Framework-Fall: Die NGINX-Szenarien für `satisfy any`, Chunked
  und `Location` brauchen hostspezifische Direktiven, der I12-Pfad ist
  eingefroren, und die kompakte Default-Suite wurde nicht erweitert.
- HTTP/3-Laufzeit: erfordert den QUIC-Build mit Download des gepinnten
  OpenSSL-Source, außerhalb dieses Scopes.
- Sanitizer-, Valgrind- und Static-Analysis-Läufe: für diese Übernahme nicht
  angefordert.
- Andere Connectoren: Es war keine Source-Änderung nötig, daher lief für sie
  kein Build oder Laufzeittest.

## Finaler Diff- und Review-Status

Der Diff umfasst die elf oben aufgeführten Dateien und wurde vor jedem
Commit geprüft. Mit dem auf `b4d619127a3fbd2a4074998e874c592d693413b9`
gepinnten Framework schlug `check-nginx-common-adoption` aufgrund seines
Vertrags vor #423 fehl. Die begleitende Framework-Änderung (gepaarter
Framework-Change-Record `CR-20261128-nginx-location-collection-contract`,
PR #189) wurde als Framework-`master` `3ee3ac86a76e4b732a366bd3c72ca3e9213f0216`
gemergt. Den Gitlink hat danach Parent-PR #465 aus dem geschützten Workflow
`update-submodules.yml` auf Parent-`master` aktualisiert, gemergt als
`0c2698a2f75993510be85403827524f3d1958b77`; dieser Branch übernimmt `master`
über serverseitige Branch-Updates (`f8f4bfa0`, `51fbad18`), und sein Diff
gegen `master` enthält keine Gitlink-Änderung. Die beiden Code-Smells
`c:S1659` sind durch Aufteilung beider Deklarationen nach Framework-PR #195
und Parent-Pin-PR #466 behoben. Auf Anweisung des Nutzers ist die lokale
Sonar-Integration für Folge-Commit und Push ausgesetzt; Secret-Scanning der
Pull-Request-CI und SonarCloud bleiben wirksam. Ein Merge dieses PR ist nicht freigegeben; CI-, Review- und
Sonar-Ergebnisse werden am Pull Request zurückgelesen.
