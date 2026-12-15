# Change Record: CR-20261215-nginx-upstream-v105

**Sprache:** [English](CR-20261215-nginx-upstream-v105.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261215-nginx-upstream-v105 |
| Datum (UTC) | 2026-12-15 |
| Basis-Revision | `9291def8e6b55d22b21227cdfe7e77fea921fd63` |

## Motivation und Problemstellung

Die zwölf Advisory-Klassen aus Upstream-[PR #452](https://github.com/owasp-modsecurity/ModSecurity-nginx/pull/452) bei
`8fc992d721b82261831f986d76187aa57d84ec95` für den Parent-NGINX-Connector prüfen; der Parent hat eine eigene
Common-Transaktions- und Cleanup-Architektur. Auch die zugehörigen früheren
Codeänderungen #439 und #398 werden ausgewählt.

## Akzeptanzkriterien

Vollständige Requests und Parent-Policy-Ownership erhalten; Read-Referenzen
und unterbrochenes Warten auflösen; technische Fehler nicht an ungeprüfte
Backends weiterleiten; Subrequest-Grenzen, kodierte Bytes und unterbrochene
Antworten nicht als vollständige Phase-4-Inspektion ansehen. Normales
natives Audit, explizite Early-Hints-Policy und Freigabe von
Konfigurationsfehlerspeicher erhalten.

## Implementierungsentscheidung und Begründung

Die [Ursprungsübersicht](../../../connectors/nginx/ORIGIN.de.md) dokumentiert
alle zwölf Advisory-Dispositionen. Bestehende Deskriptor-Reads, null-sichere
Body-Verarbeitung, Error-Page-Regel-Disposition und Location-Policy-Identität
bleiben bestehen. Der Common-Mapper verlangt gültige Originalmetadaten;
unvollständige Metadaten und abgelehntes Framing werden fail-closed
abgewiesen, statt als leere Strings dargestellt zu werden. Die Prüfung eines
unvollständigen Request-Präfixes autorisiert keine Weiterleitung. Das Audit
unterbrochener Antworten ist rein nativ und erzeugt weder eine künstliche
Common-P4-Completion noch eine späte Regelintervention. Kodierte Antworten
lassen Body-Bytes und das normale phase4_completion-Event aus. Die
Parent-Basisversion wird nicht als Upstream v1.0.5 umetikettiert.

## Geänderte Dateien

NGINX-Access-, Common-Kontext-, Mapper-, Modul-, Header-, Body- und
Logging-Quellen; SOURCE_MAP.json, README- und ORIGIN-EN/DE-Paare; optionale
`ci/tools/test-nginx-upstream-v105.py`; dieses Record-Paar.
Keine Änderungen an Common, Framework, MRTS, Gitlinks, Default-Case-Inventar oder CI.

## Ausgeführte Befehle

- `python3 ci/tools/test-nginx-upstream-v105.py`: bestanden; C17-Kompilierung
  mit `-Wall -Wextra -Werror` und ausgewählte produktive Funktionen mit
  simuliertem Hostzustand geprüft (Read-Lifecycle, fehlgeschlagener Read,
  abgelehntes Framing, URI-Methode, technischer Status, Encoding-Liste und
  Header-Framing).
- Basis-Kontrolle: vorherige Request-Post-Handler-/Read-Start-Funktionen
  in dieselbe lokale Fixture kompiliert; asynchrone Referenz-Assertion vor
  dem Fix erwartungsgemäß fehlgeschlagen.
- JSON-Quellkarten-Parsing und begrenzte Diff-Whitespace-Prüfung: bestanden.

## Security-Auswirkung

Technische Request- und Redirect-Fehler dürfen keinen ungeprüften Body
über eine konfigurierte Backend-Error-Page weiterleiten. Fehlendes natives
Response-EOS bleibt sichtbar und kodierter Inhalt wird nicht als geprüft
ausgewiesen. Upstream-Content-Encoding und Range-Weiterleitung benötigen
weiterhin explizite Betreiberkonfiguration wie im README beschrieben.

## Runtime-Evidence

Nur C17-Fixture mit simuliertem Host. Kein nativer NGINX-Hostlauf oder
vollständiger Modulbuild beansprucht; verpflichtende CI und Security-Gates
für den aktuellen Head bleiben aktiv.

## Bekannte Einschränkungen

Kein natives NGINX-/ModSecurity-SDK oder vorbereitete Runtime in dieser
Umgebung. Lokales RTK und Sonar sind vom Repository-Eigentümer für diesen
Draft ausdrücklich ausgenommen; gehostete Prüfungen bleiben unverändert.
Der Repository-spezifische Workstation-Goal-Execution-Skill ist hier nicht
installiert. Die Upstream-Konfigurationswarnung für Early Hints ist nicht
übernommen.

## Verbleibende Risiken

Exakter Host-Lifecycle, Protokoll- und natives Audit-Verhalten müssen durch
geeignete CI-/Runtime-Prüfungen bestätigt werden. Insbesondere wartende
P3-Error-Page, unterbrochenes P4-Audit, kodierte Bodies, interne Redirects
und ältere NGINX-Builds sind noch nicht host-verifiziert.

## Nicht ausgeführte Prüfungen mit Begründung

Vollständiger Modulbuild, native Regressionstests, H1/H2/H3-Matrix,
Bilingual-Check-Skript, Sonar und RTK sind in dieser eingeschränkten
GitHub-Umgebung nicht ausgeführt. Den Draft nicht allein aufgrund der
Fixture zu verified_pr hochstufen.

## Finaler Diff- und Review-Status

Begrenzter Kandidat für einen Draft-PR. Kein Master-Merge oder CI-Erfolg
behauptet.
