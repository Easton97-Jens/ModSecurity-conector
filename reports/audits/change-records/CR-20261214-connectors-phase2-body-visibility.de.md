# Change Record: CR-20261214-connectors-phase2-body-visibility

**Sprache:** [English](CR-20261214-connectors-phase2-body-visibility.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261214-connectors-phase2-body-visibility |
| Datum (UTC) | 2026-12-14 |
| Basis-Revision | `04527454e6f4f8a67f97cf62b06b8e28490c76a6` |

## Motivation und Problemstellung

Eine externe Auswertung vom 12.12.2026 fand, dass die Nutzer-Leitfäden nicht je Route aussagen, wann der Upstream Request-Body-Bytes relativ zum Phase-2-Urteil erhält. Das ist relevant, weil ein Phase-2-Block das Backend nur auf Routen schützt, die den Body zurückhalten. Nur Dokumentation.

## Akzeptanzkriterien

Jeder Connector-Leitfaden führt die Request-Body-Sichtbarkeit seiner ausgewählten Route relativ zum Phase-2-Urteil an, nennt den vorhandenen Opt-in-Halte- bzw. Puffermodus und verweist auf dessen Quelle. Das Connector-README verweist auf diese Aussagen.

## Implementierungsentscheidung und Begründung

Ein einheitlicher Abschnitt `Request body before the Phase 2 verdict` je Leitfaden statt eines neuen Dokuments, damit die Aussage neben Architektur und Grenzen der Route steht. Die Aussagen folgen den gemergten Opt-in-Modi (HAProxy `request-body-mode buffered`, Envoy `EXT_PROC_REQUEST_BODY_MODE=BUFFERED`, Traefik Request-Hold) und dem bestehenden Verhalten von lighttpd/NGINX. Das Apache-Pre-Forward-Gate wird als reines Design benannt, mit Link auf den Plan.

## Geänderte Dateien

- `docs/connectors/nginx.md` und `docs/connectors/nginx.de.md`
- `docs/connectors/apache.md` und `docs/connectors/apache.de.md`
- `docs/connectors/haproxy.md` und `docs/connectors/haproxy.de.md`
- `docs/connectors/envoy.md` und `docs/connectors/envoy.de.md`
- `docs/connectors/traefik.md` und `docs/connectors/traefik.de.md`
- `docs/connectors/lighttpd.md` und `docs/connectors/lighttpd.de.md`
- `docs/connectors/README.md` und `docs/connectors/README.de.md`
- dieses EN/DE-Change-Record-Paar

## Ausgeführte Befehle

- `check-bilingual-docs` (Framework-Makefile-Target): bestanden, 514 bilingual Paare geprüft.
- Bilingual-Prüfung der Parent-CI (`connector_suite/.../check-bilingual-docs.py`): `bilingual docs ok`.
- `check-repository-path-references.py` (Parent-CI-Kopie): `PASS`.
- `git diff --check`: sauber.

## Security-Auswirkung

Keine. Es wird kein Code, keine Konfigurationsvorgabe, kein Check und keine Evidence-Datei geändert; die Doku benennt bestehende Phase-2-Expositionsgrenzen, statt Blocking-Semantik zu unterstellen, wo Routen streamen.

## Runtime-Evidence

Keine. Zu einer Dokumentationsänderung gehört kein Connector-Host-Lauf; die Aussagen beschreiben gemergtes Quellverhalten und sind kein Runtime-Nachweis.

## Bekannte Einschränkungen

Das Apache-Pre-Forward-Gate bleibt reines Design (`apache-phase-gate-plan.md`); bis es implementiert und am Host verifiziert ist, exponiert Apache-Streaming inspizierte Buckets vor dem P2-Urteil an den Handler. Der Traefik-Hold ist experimentell; der Envoy-gepufferte Modus ist evidence-scoped. Keine Aussage dieser Änderung behauptet ein Runtime-Ergebnis.

## Verbleibende Risiken

Die Aussagen müssen mitgeführt werden, wenn sich das Apache-Gate, die Traefik-Hold-Semantik oder der Envoy-gepufferte Modus ändern. Capability-Manifeste, die ein Kompatibilitätsprofil beschreiben, sind von diesem Record nicht berührt.

## Nicht ausgeführte Prüfungen mit Begründung

`check-doc-links` lief gegen den Framework-Baum; die Parent-Lint-Workflows führen `check-bilingual-docs` und `check-repository-path-references` aus, beide hier ausgeführt. Zu dieser Dokumentationsänderung gehören kein Runtime-Lauf, keine Framework-Matrix und kein Sonar-Lauf.

## Finaler Diff- und Review-Status

Entwurf zur Review. Nur Dokumentation; keine Framework-, MRTS-, Gitlink-, Workflow- oder Quellcode-Änderung.
