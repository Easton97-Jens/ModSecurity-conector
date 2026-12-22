# Nativer HAProxy-HTX-Connector

**Sprache:** [English](haproxy.md) | Deutsch

Das ausgewählte Profil `haproxy-htx` ist ein C-Filter, der direkt in einen
versionsgeprüften gepatchten HAProxy-Quellbaum einkompiliert wird. Der
repository-eigene Filter, das libModSecurity-Binding, der Mapper und
Common-Quellen werden von
[`htx-overlay/build-overlay.sh`](../../connectors/haproxy/htx-overlay/build-overlay.sh)
kopiert. Ein eigenständig laufender Connector-Dienst gehört nicht dazu.

## Build

Einen geprüften HAProxy-Quellbaum passend zu
[`version-contract.json`](../../connectors/haproxy/htx-overlay/version-contract.json),
passende libModSecurity-Header/-Bibliothek und einen externen `BUILD_ROOT`
wählen. Dann `make -C connectors/haproxy build-htx-overlay` ausführen.
Das Makefile baut das Binding-Archiv, prüft das Overlay und kompiliert den
gepatchten Host. `check-htx-overlay` prüft nur das Quell-Overlay ohne Traffic.

## Annahme der Request-URI

Der native HTX-Filter akzeptiert eine Request-URI mit bis zu `8192` Byte.
Eine längere URI erhält HTTP `414`, bevor der Filter den Request-Snapshot
kopiert oder eine native Transaktion startet. Die konfigurierte Event-Ausgabe
erfasst einen korrelierten Protokollfehler ohne die überlange URI.
HAProxys eigene Parser- und Puffergrenzen können eine Anfrage früher abweisen.

## Laufzeitgrenze

Der Quellcode stellt HTX-Request- und Response-Hooks für
ModSecurity-Transaktionen bereit. Kompilierung, Link oder deklarierte
Capability sind noch kein P1–P4-Laufzeitergebnis. Aktuelle Hostartefakte
müssen Binary, Regeln, Status-/Aktionsbeobachtungen und Laufkennung belegen.
P4-Spätaktionen, Streaming, HTTP/2 und weitere Transportaussagen brauchen
jeweils eigene Host-Nachweise. Siehe [Tests](../testing-and-evidence.de.md),
[Body-Inspection](../body-inspection-review-matrix.de.md) und
[Capabilities](../../connectors/haproxy/capabilities.json).
