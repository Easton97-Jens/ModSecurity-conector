# Change Record: CR-20261129-envoy-framework-pin

**Sprache:** [English](CR-20261129-envoy-framework-pin.md) | Deutsch

## Identität

| Feld | Wert |
| --- | --- |
| Change-ID | CR-20261129-envoy-framework-pin |
| Datum (UTC) | 2026-11-29 |
| Basis-Revision | `fb4a0b5b3c1f8da85a8ca449a280cebb9dc6ddec` |

## Motivation und Problemstellung

Die Vorlage für die klassische Envoy-Autorisierung im bisherigen Framework-Pin setzt `/auth` vor das Request-Target. Framework [#199](https://github.com/Easton97-Jens/ModSecurity-test-Framework/pull/199) erhält den Downstream-Pfad samt Query, den Parent [#468](https://github.com/Easton97-Jens/ModSecurity-conector/pull/468) prüft.

## Akzeptanzkriterien

Der Pin muss `445bb43477db43d096f5ef21961aaca5266f67a5` angeben und konsistent im Lock und in den Workflow-Referenzen stehen. Der Framework-MRTS-Gitlink bleibt `488e75388d917615feecab91650c3278b9c78b1e`. Die gepinnte Vorlage muss das Request-Target erhalten.

## Implementierungsentscheidung und Begründung

Der ausgewählte Commit ist der Squash-Merge von Framework #199 und ein Nachfolger des bisherigen Pins `801389bfc7973d771b32be758c2babe19a7c92f0`. Er enthält die Wartungs-Staging-Fälle aus Framework #204. Der Parent-Komponentensynchronisierer regeneriert den Versions-Lock und die Workflow-Projektionen.

## Geänderte Dateien

`modules/ModSecurity-test-Framework`, `ci/tooling/project-versions.lock.json`, 22 registrierte Projektionen in `.github/workflows/` und dieses englisch-deutsche Change-Record-Paar.

## Ausgeführte Befehle

`verify-framework-candidate-contract.py` bestand mit dem ursprünglichen und dem aktualisierten Parent-Lock. `sync-framework-component-versions.py --validate`, `--sync`, `--check` und `--verify-primary` bestanden. `generate_compiler_guides.py` lief durch. `git diff --check` bestand für den Pin-Diff.

## Security-Auswirkung

Die Envoy-Vorlage erhält jetzt das Request-Target, das die Autorisierungsgrenze in Parent #468 erwartet. Die gepinnten Workflow-Referenzen bleiben an genaue Commits gebunden.

## Runtime-Evidence

Der Kandidatenvertrag prüfte die bestehende NGINX-Policy-Projektion und den MRTS-Gitlink des Kandidaten. Das belegt die Pin-Integrität. Die Envoy-Hostabnahme gehört zu Parent #468.

## Bekannte Einschränkungen

Der Pin ändert das Verhalten der Framework-Vorlage und der Testauswahl. Das Envoy-Produktverhalten richtet sich nach der Parent-Revision, die die Vorlage ausführt.

## Verbleibende Risiken

Künftige Framework-Pins benötigen passende Lock- und Workflow-Referenzen. Der Envoy-Pfadvertrag setzt die passende Autorisierungsvorlage voraus.

## Nicht ausgeführte Prüfungen mit Begründung

Die Hosted-Prüfungen laufen auf dem veröffentlichten PR. Der Nutzer hat lokalen Sonar ausgesetzt. Die Envoy-Hostprüfungen werden bei Parent #468 festgehalten.

## Finaler Diff- und Review-Status

Der geprüfte Diff umfasst den Framework-Gitlink, seine registrierten Projektionen und das Change-Record-Paar.
