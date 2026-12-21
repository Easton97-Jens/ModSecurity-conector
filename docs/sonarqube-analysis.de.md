# SonarQube-Cloud-Analyse

**Sprache:** [English](sonarqube-analysis.md) | Deutsch

## Aktuelles lokales Sonar-Free-Verfahren (2026-11-07)

Den vorhandenen SSH-Starter `sonar` / `/usr/local/bin/sonar-with-env` verwenden.
Projektdateien, Codex und Git bleiben auf der lokalen Arbeitsstation; native
CLI und Secrets-Scanner laufen auf dem separaten Sonar-Host, den der Starter
per SSH erreicht. Dessen Adresse ist lokale Host-Konfiguration und wird hier
nicht festgehalten. Keine lokale native CLI
installieren und keine globalen Hooks, Vertrauenseinstellungen, Zugangsdaten,
SSH-Schlüssel oder Abonnements ändern. Sonar MCP bleibt deaktiviert.
Die lokale Betriebsregel des Repositorys ist
[die Sonar-Free-Policy](../.codex/context/sonarqube-policy.md).

Vor jedem Lesen einer Datei oder Durchsuchen ihres Inhalts ausdrücklich die
Datei oder ihre exakt ausgewählten Bytes mit `analyze secrets` prüfen. Eine
reine Dateinamensuche darf vorausgehen. Rohe Scannerausgabe unterdrücken, den
tatsächlichen Exitstatus prüfen und nur nach abgeschlossenem Exit 0 fortfahren.
Findings, Scannerfehler, nicht verfügbare Scans und unvollständige Ergebnisse
stoppen weitere Dateilesezugriffe und Änderungen bis zur Klärung; niemals rohe
Findings oder Zugangsdatenwerte ausgeben. Geänderte Bytes vor erneutem Lesen
nochmals prüfen. Beispielsweise muss die Shell diesen Befehl mit Exit 0 beenden,
bevor die ausgewählte Datei gelesen wird:

```sh
rtk bypass /usr/local/bin/sonar-with-env analyze secrets --stdin < path/to/file > /dev/null 2>&1
```

Die installierten globalen Sonar-Hooks `UserPromptSubmit` und
`PostToolUse/apply_patch` prüfen ausschließlich deterministisch Secrets; letzterer
wählt die tatsächlich bearbeiteten Dateien aus. Diese Hooks und ihre
Scanner-Kindprozesse verwenden den direkten Starter **ohne RTK**. Interaktive
und vom Agenten gestartete Shellbefehle behalten RTK wie hier gezeigt; der
bestehende unabhängige RTK-Hook `PreToolUse/Bash` bleibt wirksam. Globale
Sonar-Registrierungen nicht in die Projektkonfiguration kopieren. Bestehende
Git-Secrets-Prüfungen bleiben wirksam.

Nach einer sauberen Secrets-Prüfung darf die Entwicklung ohne erfolgreichen
Vortex-, STANDARD- oder DEEP-Lauf fortgesetzt werden. Aggregiertes `sonar
analyze`, Vortex-/agentische Analyse, kostenpflichtige Remediation oder
Advanced-Security/SCA nicht automatisch aufrufen. Nur verfügbare Free-Funktionen
gehören zu diesem lokalen Verfahren.

Den eigenen Schlüssel jedes Repositorys aus `.sonar-config.json`
(`project.projectKey`) oder `sonar-project.properties` (`sonar.projectKey`)
ermitteln, nachdem die ausgewählte Binding-Datei geprüft wurde. Existieren beide
Bindings, müssen sie übereinstimmen. Bei fehlendem oder mehrdeutigem Binding vor
projektspezifischen Abfragen nach dem Schlüssel fragen; eigenständige
Secrets-Scans bleiben möglich. Niemals einen globalen Standard, den Schlüssel
eines Nachbar-Repositorys oder eines Advisory-/nativen Zielprojekts verwenden.
Das aktuelle Parent-Binding lautet `Easton97-Jens_ModSecurity-conector`;
ausdrücklich übergeben:

```sh
rtk bypass /usr/local/bin/sonar-with-env remote project
rtk bypass /usr/local/bin/sonar-with-env list projects
rtk bypass /usr/local/bin/sonar-with-env list issues -p Easton97-Jens_ModSecurity-conector
rtk bypass /usr/local/bin/sonar-with-env quality-gate status -p Easton97-Jens_ModSecurity-conector
```

Verfügbare Free-Lesezugriffe umfassen Projektbestand, Issues, Quality Gate,
Metriken, Coverage und Duplikation. Für die letzten drei unterstützte lesende
`api get`-Operationen mit demselben ausdrücklichen Schlüssel im Projektparameter
der API verwenden; vor Auswahl von Endpunkt und Parametern aktuelle Hilfe und
ausgewiesene Fähigkeiten des Starters prüfen. Hilfe oder Fähigkeitsausgabe
allein belegt weder erfolgreichen Scan noch Authentifizierung.

Cloud-Ergebnisse beschreiben die **zuletzt in der Cloud analysierte Revision**,
nicht ungeprüfte lokale Änderungen. Eine lokale Secrets-Prüfung belegt nur das
Secrets-Ergebnis des geprüften Inhalts; sie ist keine vollständige
Codequalitätsanalyse. Bestehende CI-SonarScanner-Analysen, Quellumfang und
unabhängige Projekte, unterstützte Analyzermodi, CI-verwaltete Authentifizierung
und Gate-Warteprüfungen innerhalb der Free-Grenzen erhalten. CI behält ihren
eigenen Ausführungskontext. Unabhängig anwendbare PR-Quality-Gates benötigen
weiterhin ein abschließend bestandenes Ergebnis für die **aktuelle PR-Head-SHA**;
veraltete, ausstehende, gescheiterte oder unzugängliche Ergebnisse sind kein
Erfolg. Gates, Tests, Coverage-Schwellen, Regeln oder Ausschlüsse nicht zum
Erreichen eines Erfolgs abschwächen.

Die bereitgestellte Installationsabnahme vom 2026-11-07 dokumentiert Exit 0 der
Scanner-Kindprozesse für Prompt- und Apply-Patch-Prüfungen; die Exitstatus der
Hook-Handler-Prozesse sind unbekannt. Dies ist frühere Evidence und keine frische
Abnahme automatischer Ereignisse für diesen Checkout oder diese Sitzung.
Manuelle Scanner- oder Handler-Aufrufe belegen kein neues automatisches Ereignis;
dafür ist aktuelle Ereignis-/Sitzungsevidence erforderlich.

## Analyse des Rust-Workspace

Der Workflow `sonarqube.yml`, sein Quellumfang in
[`sonar-project.properties`](../sonar-project.properties) und das Warten auf
das Quality Gate bleiben bestehen. Der Scan selbst läuft über die gepinnte
Framework-Action `sonar-private`, deren Analyseprofile noch den früheren
C/C++-Baum adressieren. Die Analyse der Rust-Crates und das Entfernen der
C/C++-Profile brauchen ein Framework-Update; bis dahin beschreibt das
Sonar-Ergebnis nicht den Rust-Code.

## Historische Aufzeichnung

Die revisionsgebundenen Analyseaufzeichnungen der C/C++-Zeit (native
Zielprojekte, Compilation-Database-Workflow, die Abschlüsse von PR #382 und
PR #421) bleiben in der Git-Historie dieser Datei beim Stand `f6804b6f`. Sie
beschreiben nur diese Revisionen.
