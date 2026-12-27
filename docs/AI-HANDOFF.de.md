# KI-Übergabe

**Sprache:** [English](AI-HANDOFF.md) | Deutsch

Aktuelle Wartung (2026-12-27): RTK- und Sonar-Integrationen sind auf Wunsch des Eigentümers aus `rust` entfernt. Frühere Scanner- und Wrapper-Belege unten sind historische Nachweise, keine aktuellen Anforderungen.

## Stand und Ziel

Stand **2026-11-28 UTC** (Claude Code). Ziel: Upstream ModSecurity-nginx #410
(`satisfy any`), die Kontextprüfung im Request-Body-Post-Handler aus #411 und
die offenen Upstream-PRs #421 (von den Regeln gesehene Chunked-/
`Connection`-Header) und #423 (von den Regeln gesehenes absolutes `Location`)
in den Parent-NGINX-Connector übernehmen und bei jedem anderen Connector
anwenden, bei dem derselbe Fehler besteht. Parent-Branch:
`claude/nginx-upstream-sync-20261128`; Basis
`48c4672dc07458411288570515bb8357f1e9e581`. Lieferziel: ein Draft-PR aus
diesem Branch auf `Easton97-Jens/ModSecurity-conector`; vor dem Weiterarbeiten
dessen aktuellen Head sowie CI-Status zurücklesen. Ein Merge ist
nicht freigegeben.

Die vorherige Pin-Kette MRTS → Framework → Parent ist abgeschlossen: Parent
#460 (`d21e34eb`) hat Framework `b4d619127a3fbd2a4074998e874c592d693413b9`
integriert. Die Details stehen weiter im
[Change Record vom 2026-11-22 (historisch)](https://github.com/Easton97-Jens/ModSecurity-conector/blob/0c8252d118b40afe680eab7f5cc88913568b8ba7/reports/audits/change-records/CR-20261122-reviewed-mrts-pin-chain.de.md).

## Relevante Komponenten und umgesetzte Arbeit

- `connectors/nginx/src/ngx_http_modsecurity_access.c`:
  `ngx_http_modsecurity_access_result()` finalisiert Interventionen der
  Access-Phase unter `satisfy any`, gibt unter `satisfy all` weiter den Status
  zurück und meldet `NGX_OK` als `NGX_DECLINED`;
  `ngx_http_modsecurity_request_read()` behandelt einen fehlenden Kontext.
- `connectors/nginx/src/ngx_http_modsecurity_header_filter.c`:
  `ngx_http_modsecurity_chunked_outcome()` (#421) und
  `ngx_http_modsecurity_location()` (#423).
- Provenienz in `connectors/nginx/SOURCE_MAP.json` sowie in Origin-Map und
  README (EN/DE); Fakten, Befehle und Laufzeitergebnisse in
  [CR-20261128-nginx-upstream-access-and-response-headers](../reports/audits/change-records/CR-20261128-nginx-upstream-access-and-response-headers.de.md).

Connectorübergreifende Prüfung: Apache (Phase 1 in `post_read_request`,
Phase 2 in `fixups`), HAProxy (HTX `http_reply_and_close()`, SPOE über die
Regelreihenfolge des Betreibers), Envoy, Traefik und lighttpd haben keinen
gleichartigen Fehler; daher wurde kein anderer Connector-Source geändert.

## Für den PR ausgewählte Änderungen

Die beiden NGINX-Source-Dateien, `SOURCE_MAP.json`, Origin-Map und README
(EN/DE), das Change-Record-Paar und dieses Handoff-Paar. Keine Änderung an
Framework, MRTS, Gitlink, Workflows oder Common.

## Entscheidungen, verworfene Ansätze und offene Arbeit

- Die `satisfy any`-Behandlung sitzt am einzigen Handler-Ausgang statt an den
  fünf Upstream-Aufrufstellen, weil der Parent-Handler alle Ergebnisse über
  `ngx_http_modsecurity_request_result()` bündelt.
- Kein Framework-Fall: Die Szenarien brauchen hostspezifische
  NGINX-Direktiven, der I12-Pfad ist eingefroren, und die kompakte
  Default-Suite wurde nicht erweitert. Evidence sind run-private
  Vorher/Nachher-Prüfungen.
- 407 wird durch die Common-Block-Status-Tabelle auf 403 normalisiert, und
  Anfragen ohne `Host` weist der Common-Request-Mapper ab; beides ist
  bestehende lokale Regelung und wird hier nicht geändert.
- Offen: HTTP/3-Laufzeit; ein weiterer Abgleich, falls sich Upstream
  #421/#423 vor dem Merge ändern; Upstream #414/#416/#417 berühren dieselben
  Resolver.

## Ausgeführte Prüfungen und Grenzen

| Bereich | Ergebnis und Grenze |
| --- | --- |
| `SECURITY_TOOLS_AUTO=0 rtk make check-nginx-c-standards` | bestanden (C17, C23, c2y mit `-Wall -Wextra -Werror`) |
| NGINX-1.31.8-Builds über `prepare-nginx-build.sh` | h1 und h1-h2, Fix und `origin/master`-Baseline; gepinnte libModSecurity v3.0.17 und PCRE2 aus dem Codex-Cache |
| run-private H1-Prüfungen (39) | Fix 35/39, Baseline 20/39; die vier Abweichungen sind die Common-Regeln zu 407 und `Host` |
| run-private H2/TLS-Prüfungen (8) | Fix 8/8, Baseline 4/8 |
| `rtk make check-nginx-common-adoption` | mit dem alten Pin `b4d6191` fehlgeschlagen (Sammlungsvertrag vor #423); besteht mit Framework `3ee3ac86`, das #465 jetzt auf `master` pinnt |

HTTP/3, Sanitizer, Valgrind, Spezial-Smokes und Framework-Fälle liefen
nicht. Rohergebnisse:
`$CODEX_RUN_ROOT/nginx-upstream-sync-20261128/` (lokale Run-Wurzel, nicht
versioniert).
Die Ergebnisse der Dokumentations- und Change-Record-Prüfungen stehen im
Change Record.

## Aus dem Repository ermittelte Start-, Build- und Testbefehle

Aktuelle `AGENTS.md`, geroutete Policies, das Root-`Makefile` und das
gepinnte Framework verwenden. Relevante Prüfungen für diese Änderung:
`make check-nginx-c-standards`, `make check-bilingual-docs`,
`make check-doc-links`, `ci/tools/new-change-record.py check` und
`git diff --check`. Lokale NGINX-Builds nutzen
`modules/ModSecurity-test-Framework/ci/provisioning/prepare-nginx-build.sh`
mit run-spezifischem `BUILD_ROOT` und `MSCONNECTOR_COMMON_SRC` auf
`common/src`.

## Nächste Schritte

1. Erledigt: Framework #189 gemergt (`3ee3ac86`); den Gitlink hat #465
   (`update-submodules.yml`, gemergt als `0c2698a2`) auf Parent-`master`
   aktualisiert, weil der lokale Pre-Commit-Hook einen gestagten Gitlink nur
   mit betreiberseitiger Freigabe zulässt. Folge für SonarCloud `c:S1659`:
   Framework #195 (`987cd754`) und Parent-Pin #466 (`252991a5`) gemergt; beide
   Deklarationen sind in diesem Branch aufgeteilt. Die lokale
   Sonar-Integration ist auf Anweisung des Nutzers ausgesetzt (Scanner:
   „Pending workspace limit reached“); Commits und Pushes laufen ohne lokalen
   Sonar-Hook, Secret-Scanning der PR-CI und SonarCloud bleiben wirksam.
2. Head, CI-Checks und Reviews des Draft-PR zu diesem
   Branch zurücklesen; nur task-eigene Befunde mit Folge-Commits beheben.
3. Falls sich Upstream #421 oder #423 vor dem Merge ändern, ihre finalen
   Heads mit `connectors/nginx/SOURCE_MAP.json` vergleichen und erneut
   abgleichen.
4. Optional: HTTP/3-Laufzeitprüfung mit dem Profil `h1-h2-h3-quic`.
