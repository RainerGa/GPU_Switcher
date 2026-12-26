# GPU Switcher für Linux – Grafikkarte wechseln unter KDE Plasma 6 mit Wayland

[![Linux-Build](https://github.com/RainerGa/GPU_Switcher/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/RainerGa/GPU_Switcher/actions/workflows/build.yml)
[![GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg)](https://www.rust-lang.org/)

[English](README.md) · **Deutsch**

Wechsle unter Linux zwischen zwei Grafikkarten, um VRAM für lokale Sprachmodelle freizugeben. GPU Switcher verlagert den KDE-Plasma-Desktop bei der Anmeldung, schaltet die bisherigen Bildausgänge ab und wählt den passenden HDMI- oder DisplayPort-Ton.

Ich habe GPU Switcher entwickelt, damit auf meiner stärksten Grafikkarte mehr Speicher für die Modellgewichte und den Kontext eines großen Sprachmodells (LLM) bleibt. Welche GPU das Modell nutzt, stellst du in der KI-Anwendung ein.

Der Desktop wechselt die Grafikkarte bei der nächsten Anmeldung. GPU Switcher wählt auch den passenden Audioausgang automatisch aus. Nach einem Neustart nutzt Plasma wieder die mit `setup` eingerichtete Standardgrafikkarte, sofern sie verfügbar ist.

[Teststand](#teststand) · [Installation](#installation) · [Status prüfen](#status-prüfen) · [Standardgrafikkarte einrichten](#standardgrafikkarte-einrichten) · [Geführter Wechsel](#geführter-wechsel) · [GPU wechseln](#gpu-wechseln) · [Treiber laden](#treiber-laden) · [Wiederherstellung](#wiederherstellung)

> [!IMPORTANT]
> Falls du Version 0.1.0 vor der Aktualisierung heruntergeladen hast, prüfe die Ausgabe von `~/.local/bin/gpu-switcher --help`. Die erste Fassung überspringt mit `--yes` auch die Sicherheitsabfrage. In der aktualisierten Fassung bleibt die letzte Bestätigung Pflicht.

## Teststand

Prüfungen im Dezember 2026

- `cargo test --locked` — alle 23 Unit-Tests bestehen.
- `cargo build --release --locked` — der Release-Build kompiliert ohne Fehler.
- CLI-Smoketest — `--help` und `status` laufen wie dokumentiert.
- Hardwaretest auf dem Referenzsystem (NVIDIA RTX 4060 und NVIDIA GTX 650 Ti, KDE Plasma 6 unter Wayland) — GPU-Erkennung, Standardauswahl und Wechsel funktionieren korrekt.
- Soundumschaltung mit simuliertem `pactl` in beide Richtungen getestet, auch bei verzögertem Audiostart. Der Hardwaretest oben betrifft den GPU-Wechsel.
- Abschaltung der GTX 650 Ti mit `outputs` in einer laufenden RTX-Sitzung geprüft. HDMI meldete `connected`, `disabled` und `Off`. Ein OpenGL-Rechentest auf der GTX lieferte 64 von 64 korrekten Werten. Der automatische Aufruf bei Neuanmeldung und die Abschaltung der RTX beim Rückwechsel sind noch nicht auf Hardware geprüft.

## Installation

Du brauchst Linux mit KDE Plasma 6 unter Wayland, systemd-logind und `libdrm.so.2`. Für den Wechsel muss `XDG_SESSION_ID` eine Zahl enthalten.

> [!IMPORTANT]
> **Führe alle Befehle als normaler Benutzer ohne `sudo` in deiner Plasma-Sitzung aus.** Das gilt auch für die Installation und für `enable`. `auto`, `enable` und der optionale Befehl `plasma-login` fordern bei Bedarf über `pkexec` Administratorrechte an. Mit `--dry-run` entfällt diese Abfrage.

Lade für Linux auf x86-64 das [Archiv](https://github.com/RainerGa/GPU_Switcher/releases/download/v1.0.0/gpu-switcher-1.0.0-linux-x86_64.tar.gz) und die [Prüfsumme](https://github.com/RainerGa/GPU_Switcher/releases/download/v1.0.0/SHA256SUMS) in dasselbe Verzeichnis. Öffne dort ein Terminal. Die folgenden Befehle installieren das Programm nur bei erfolgreicher Prüfung.

```sh
sha256sum -c SHA256SUMS &&
  tar -xzf gpu-switcher-1.0.0-linux-x86_64.tar.gz &&
  install -Dm755 gpu-switcher-1.0.0/gpu-switcher ~/.local/bin/gpu-switcher
```

Wenn du das Programm selbst kompilieren möchtest, benötigst du eine aktuelle stabile Rust-Toolchain mit Cargo. Im Projektverzeichnis, in dem `Cargo.toml` liegt, führst du diese Befehle aus.

```sh
cargo test --locked
cargo build --release --locked
install -Dm755 target/release/gpu-switcher ~/.local/bin/gpu-switcher
```

Der Installationsbefehl legt das Programm unter `~/.local/bin/gpu-switcher` ab und ersetzt dort eine ältere Kopie. Das Plasma-Startskript ruft genau diesen Pfad auf. Verwende ihn auch im Terminal, damit du dieselbe Version testest, die Plasma beim Anmelden nutzt.

## Status prüfen

```sh
~/.local/bin/gpu-switcher status
```

`status` liest die Konfiguration, die erkannten Grafikkarten und die verfügbaren Anschlüsse aus. Am Ende stehen passende Folgebefehle mit den Geräteadressen deines Rechners. Prüfe zuerst, welche Grafikkarte als Ziel infrage kommt. Ersetze in allen folgenden Beispielen die PCI-Adressen durch die Adressen deines Rechners.

| Anzeige | Bedeutung und nächster Schritt |
| --- | --- |
| `card0 [0000:09:00.0]` | `card0` ist der aktuelle Gerätename. Die Nummer kann sich nach einem Neustart ändern. Verwende für `setup` die PCI-Adresse in eckigen Klammern. |
| `Knoten: /dev/dri/card0` und `Bildschirm: ja` | Linux stellt einen DRM-Geräteknoten bereit und erkennt mindestens einen verbundenen Ausgang. Diese Grafikkarte kommt für den Wechsel infrage. |
| `Bildschirm: nein` | Prüfe Kabel, Adapter und Monitor. Rufe danach erneut `status` auf. |
| `Grafikkarten ohne gebundenen Treiber` | Linux erkennt das PCI-Gerät. Lies vor einer Aktivierung den Abschnitt [Treiber laden](#treiber-laden). |
| `Zuerst setup <PCI-Adresse> ausführen` | Richte zunächst die Standardgrafikkarte ein. |

**Beispiel mit RTX 4060 und GTX 650 Ti.** Die RTX 4060 an `0000:09:00.0` hat den Geräteknoten `/dev/dri/card0` und einen verbundenen Ausgang `DP-2`. Die GTX 650 Ti an `0000:04:00.0` steht unter den Geräten ohne gebundenen Treiber. In diesem Zustand kannst du die RTX als Standard einrichten. Für den Wechsel zur GTX fehlen noch Treiber, Geräteknoten und ein erkannter Monitoranschluss.

### Welche GPU ist ausgewählt?

| Zeile in der Ausgabe | Was sie aussagt |
| --- | --- |
| `Standard-GPU beim Start` | Die mit `setup` hinterlegte PCI-Adresse für dein Benutzerkonto. `Boot-Grafik=ja` zeigt dagegen die vom System als Boot-GPU markierte Grafikkarte. |
| `Nächste Anmeldung` | Der DRM-Pfad, den das Programm anhand der aktuellen Hardware für die nächste Plasma-Sitzung ermittelt. Eine gültige temporäre Auswahl hat Vorrang. |
| `KDE (läuft)` | Der Wert von `KWIN_DRM_DEVICES` aus der Umgebung von `kwin_wayland` für die aktuelle Sitzung, sofern er eindeutig lesbar ist. Andernfalls prüft das Programm den geerbten Wert anhand der aktiven Ausgänge von Plasma und Linux. |

Fehlt die Angabe unter **Nächste Anmeldung**, führe zuerst `setup` aus. Hast du die Standardgrafikkarte bereits eingerichtet, prüfe, ob sie oder die Boot-GPU einen Geräteknoten und einen verbundenen Ausgang hat.

Fehlt die KWin-Angabe, kann `switch` die andere Grafikkarte nicht eindeutig bestimmen. Verwende dann `use` mit der PCI-Adresse deiner Zielgrafikkarte. Ein übereinstimmender Pfad bestätigt die Vorgabe für KWin. Die tatsächliche Nutzung prüfst du [nach der Anmeldung](#3-nach-der-anmeldung).

### Bildausgabe der bisherigen Karte abschalten

Diese Funktion ist im aktuellen Quellstand enthalten. Prüfe, ob `gpu-switcher --help` den Befehl `outputs` aufführt. Fehlt er, installiere den lokalen Build wie oben beschrieben. Für die Abschaltung brauchst du `kscreen-doctor`, `jq`, `timeout`, die systemd-Benutzersitzung mit `systemd-run` und `systemd-notify` sowie Zugriff auf den DRM-Knoten der bisherigen GPU.

Bei `auto`, `switch` und `use` merkt sich das Programm die PCI-Adressen der Zielkarte und der bisherigen Karte für den laufenden Systemstart. Nach der Anmeldung prüft es, ob alle aktiven Plasma-Ausgänge eindeutig zur Zielkarte gehören. Nur dann schaltet es die aktiven Ausgänge der bisherigen Karte ab. Bei unklarer Zuordnung, fehlenden Werkzeugen oder belegter DRM-Steuerung unterbleibt die Abschaltung. Die Anmeldung und die Audioauswahl laufen unabhängig davon.

Die Abschaltung funktioniert nach demselben Prinzip in beiden Richtungen. Entscheidend sind die PCI-Adressen und die aktiven DRM-Ausgänge. Der Hersteller und das Modell spielen bei der Zuordnung keine Rolle. Auch bei mehr als zwei Karten betrifft die Abschaltung nur die bisherige Desktop-GPU. Der Treiber muss die Steuerung der Bildausgabe über Linux DRM/KMS unterstützen. Die Zuordnung wurde mit simulierten AMD-, Intel- und NVIDIA-Karten sowie identischen Modellen getestet.

Wenn der alte Monitoreingang noch ein gestörtes Bild anzeigt, kannst du die Abschaltung in der laufenden Sitzung nachholen. Prüfe vor dem zweiten Befehl die angezeigte PCI-Adresse und die Ausgänge. Bei einer älteren Auswahl ohne gespeicherte Quellkarte muss die Zielkarte zum gespeicherten GPU-Paar gehören.

```sh
gpu-switcher outputs --dry-run
gpu-switcher outputs
gpu-switcher status
```

`Bildschirm: ja` und `Ausgabe aktiviert: nein` bedeuten, dass der Monitor angeschlossen bleibt und die Ausgabe aus ist. Der Treiber bleibt geladen. Der temporäre Benutzerdienst `gpu-switcher-outputs.service` hält die Geräteverbindung ohne DRM-Steuerrecht bis zum Sitzungsende offen. So kann beim Schließen der letzten Verbindung die Konsolenausgabe nicht sofort zurückkehren. Beim Rückwechsel richtet KWin die Ausgabe der gewählten Karte neu ein. Die Monitoreingänge wählst du wie bisher.

Bei Problemen prüfe `journalctl --user -u gpu-switcher-outputs.service -b`. Mit `systemctl --user stop gpu-switcher-outputs.service` gibst du die Verbindung vorzeitig frei. Ob die Konsole dann ein Bild ausgibt, hängt vom Treiber ab.

### Soundausgabe prüfen

Für die automatische Auswahl brauchst du `pactl` und einen PulseAudio-kompatiblen Audiodienst wie PipeWire mit pipewire-pulse. Bei `auto`, `switch` und `use` setzt GPU Switcher nach der Bestätigung den Standardausgang der Zielkarte. Bei der Plasma-Anmeldung prüft er die Auswahl erneut und wartet bei Bedarf bis zu 30 Sekunden auf den Audioausgang. Nach einem Update aktualisiert der erste bestätigte Wechsel das bestehende Startskript. Mit `setup` kannst du es auch direkt aktualisieren.

Vergleiche nach der Anmeldung **Standard-Audioausgabe** in `gpu-switcher status` mit `pactl list short sinks`. Für die GPU `0000:04:00.0` passt beispielsweise `alsa_output.pci-0000_04_00.1.hdmi-stereo`. Die GPU und ihr Audiogerät teilen sich die PCI-Adresse bis auf die Funktionsnummer. Fehlt der Ausgang, prüfe in den Plasma-Audioeinstellungen das HDMI- oder DisplayPort-Profil. Der GPU-Wechsel läuft auch bei einem Audiofehler weiter.

## Standardgrafikkarte einrichten

Wähle die GPU, die Plasma nach einem Neustart des Rechners verwenden soll. Die Grafikkarte muss in `status` einen verbundenen Ausgang haben.

1. Prüfe die Auswahl und den Speicherort des Startskripts.

   ```sh
   ~/.local/bin/gpu-switcher setup 0000:09:00.0 --dry-run
   ```

2. Wenn die Auswahl stimmt, schreibe das Startskript für dein Benutzerkonto.

   ```sh
   ~/.local/bin/gpu-switcher setup 0000:09:00.0
   ```

3. Kontrolliere mit `status` die Zeile **Standard-GPU beim Start**. `setup` beendet keine Sitzung. Die neue Vorgabe greift beim nächsten Plasma-Start, sofern für diesen Systemstart keine temporäre Auswahl vorliegt.

Das Skript liegt standardmäßig unter `~/.config/plasma-workspace/env/gpu-switcher.sh`. Bei gesetztem `XDG_CONFIG_HOME` verwendet das Programm dieses Verzeichnis anstelle von `~/.config`. Ein vorhandenes Skript mit fremdem oder verändertem Inhalt überschreibt `setup` nicht.

## Geführter Wechsel

Mit `auto` prüfst du den Status, aktivierst bei Bedarf die Zielgrafikkarte und wechselst in einem Aufruf. Richte zuerst die Standardgrafikkarte mit `setup` ein. Für `auto` benötigst du den aktuellen Quellstand. Prüfe mit `--help`, ob deine Version den Befehl kennt.

Teste den Ablauf zuerst mit der PCI-Adresse der Zielgrafikkarte.

```sh
~/.local/bin/gpu-switcher auto 0000:04:00.0 --dry-run
```

Ist die Zielgrafikkarte noch ohne Treiber, zeigt die Vorschau das geplante Modul. Erst nach dem Laden lassen sich der Geräteknoten und der Monitoranschluss prüfen. Bei Problemen mit der grafischen Anmeldung beachte vor dem Wechsel den Abschnitt zum [Anmeldebildschirm](#anmeldebildschirm-auf-eine-gpu-beschränken).

Zum Wechsel führst du denselben Befehl ohne `--dry-run` aus. Ein bereits gebundener Treiber wird weiterverwendet. Nach einer Aktivierung wartet das Programm bis zu drei Sekunden auf Geräteknoten und Monitor. Fehlt einer davon, bleibt die Sitzung offen. Ein bereits geladener Treiber kann auch nach einem Abbruch aktiv bleiben.

Nach deiner letzten Bestätigung speichert GPU Switcher beide PCI-Adressen unter `~/.config/gpu-switcher/pair` bzw. in `$XDG_CONFIG_HOME/gpu-switcher/pair`. Die GPU-Auswahl für den Desktop gilt bis zum Neustart. Das Grafikkartenpaar bleibt gespeichert.

**Beim nächsten Mal genügt ein Aufruf ohne Parameter.**

```sh
~/.local/bin/gpu-switcher
```

Mit `j` startest du den geführten Wechsel. Mit `n` oder der Eingabetaste öffnest du die Hilfe. Ohne eingerichtete Standardgrafikkarte oder ohne interaktives Terminal erscheint direkt die Hilfe.

Bei genau zwei erkannten PCI-Grafikkarten funktioniert der Aufruf bereits nach `setup`. Bei mehr Grafikkarten legst du das Paar zuerst mit `auto <PCI-Adresse>` fest. `auto` wählt jeweils die andere Grafikkarte des Paars. Ist die aktuelle Grafikkarte unklar, wählst du das Ziel mit `1` oder `2`. Die Sicherheitsabfrage vor dem Abmelden bleibt auch bei `--yes` Pflicht.

## Anmeldebildschirm auf eine GPU beschränken

Der Plasma-Anmeldebildschirm startet eine eigene KWin-Instanz, bevor deine persönliche GPU-Auswahl greift. Bei zwei angeschlossenen Grafikkarten kann deshalb das Anmeldefenster auf einem anderen Ausgang erscheinen als der Desktop. Beim Test mit RTX 4060 und GTX 650 Ti war die grafische Anmeldung im automatischen Betrieb unbedienbar.

Der experimentelle Befehl `plasma-login` ist im aktuellen Quellcode enthalten. Prüfe mit `--help`, ob deine Version ihn anbietet. Er setzt Plasma Login mit dem Dienst `plasma-login-kwin_wayland.service` und ein `systemctl` mit Unterstützung für `edit --stdin --drop-in` voraus. Um die Anmeldung auf der vertrauten RTX zu belassen, prüfe zuerst die Vorschau mit ihrer PCI-Adresse.

```sh
~/.local/bin/gpu-switcher plasma-login 0000:09:00.0 --dry-run
```

Nach Prüfung kannst du denselben Befehl ohne `--dry-run` ausführen. Nach Bestätigung schreibt er über Polkit eine Vorgabe für **alle Benutzer bis zum Neustart** in `/run/systemd/user/plasma-login-kwin_wayland.service.d/90-gpu-switcher.conf`. Die Sitzung bleibt offen. `status` zeigt die gespeicherte Vorgabe. Sie greift beim nächsten Start des KWin-Dienstes mit neu geladener Konfiguration.

Wenn du danach die GTX mit `use` für deinen Desktop wählst, lasse den Monitor für die Anmeldung auf der RTX. Schalte erst nach der Anmeldung auf die GTX um. Ein Neustart entfernt beide temporären Vorgaben. Dieser Ablauf wurde erfolgreich getestet.

## GPU wechseln

> [!WARNING]
> **Speichere deine Arbeit vor dem Wechsel.** Nach der letzten Bestätigung fordert GPU Switcher das Ende deiner Sitzung an. Prüfe, an welchem Eingang des Monitors das Kabel der Zielgrafikkarte steckt und wie du diesen Eingang über **Source** oder **Input** auswählst.

### 1. Zielgrafikkarte prüfen

Nimm die PCI-Adresse der Zielgrafikkarte aus `status`. Im Beispiel ist die GTX 650 Ti erst dann als Ziel geeignet, wenn Linux ihren Geräteknoten und einen verbundenen Ausgang anzeigt.

```sh
~/.local/bin/gpu-switcher use 0000:04:00.0 --dry-run
```

Vergleiche Modell, Adresse und Ausgang im Wechselplan mit deiner Verkabelung. `DP-2` bezeichnet beispielsweise einen Ausgang der Grafikkarte. Welcher Eingang am Monitor dazu gehört, hängt vom Kabel ab.

### 2. Wechsel bestätigen

Führe den Befehl erst aus, wenn du den Wechsel wirklich durchführen möchtest.

```sh
~/.local/bin/gpu-switcher use 0000:04:00.0
```

Das Programm fragt zuerst, ob du die GPU wechseln möchtest. Anschließend fragt es, ob du alles gespeichert, die Kabelverbindung geprüft und den richtigen Monitoreingang ermittelt hast. Bestätige erst dann mit `j` oder `ja`.

`--yes` oder `-y` überspringt in der aktualisierten Version 0.1.0 nur die erste Frage. Die letzte Bestätigung erfordert ein interaktives Terminal. Bei Nein, leerer Eingabe oder fehlendem Terminal bricht das Programm vor dem Speichern der Auswahl ab.

Nach der Bestätigung speichert GPU Switcher die PCI-Adresse für diesen Systemstart und ruft `loginctl terminate-session` für die aktuelle Sitzung auf. Wähle bei Bedarf den passenden Monitoreingang und melde dich erneut an.

### 3. Nach der Anmeldung

```sh
~/.local/bin/gpu-switcher status
```

Vergleiche **Nächste Anmeldung** und **KDE (läuft)** mit dem Geräteknoten der Zielgrafikkarte. Prüfe, ob der Desktop über den erwarteten Anschluss sichtbar ist. Bei unterstützten NVIDIA-Grafikkarten zeigt `nvidia-smi` die Speicherbelegung und die erfassten GPU-Prozesse.

Wähle für dein LLM die stärkere Grafikkarte in der KI-Anwendung aus. GPU Switcher reserviert keinen VRAM und sperrt andere Prozesse nicht aus. Auch Treiber können Speicher belegen. Der Hardwaretest für den Wechsel in beide Richtungen mit anschließender VRAM-Messung ist erfolgreich abgeschlossen.

### Zurück zur Standardgrafikkarte

Für einen sofortigen Rückwechsel verwendest du `use` mit der PCI-Adresse der Standardgrafikkarte. Prüfe den Ablauf zuerst mit `--dry-run`. Alternativ startest du den Rechner neu. Eine erneute Anmeldung ohne Rechnerneustart behält die temporäre Auswahl bei.

## Befehle und Trockenlauf

`--dry-run` oder `-n` zeigt den geplanten Ablauf anhand der aktuellen Hardware und Konfiguration. Das Programm schreibt dabei keine Dateien, lädt keine Treiber, fordert keine Administratorrechte an und beendet keine Sitzung. Die Vorschau kann weder eine erfolgreiche Treiberbindung noch ein Bild nach der Anmeldung garantieren.

| Befehl | Wirkung | Vorschau mit `--dry-run` |
| --- | --- | --- |
| `auto [PCI-Adresse]` | Zeigt den Status, aktiviert bei Bedarf die Zielgrafikkarte und wechselt nach Bestätigung. | Zeigt den Wechselplan oder die nötige Treiberaktivierung. |
| `status` | Zeigt Geräte, Auswahl und Folgebefehle. | Bereits ein reiner Lesevorgang. |
| `outputs` | Schaltet die Ausgänge der bisherigen GPU ohne Abmeldung ab. | Prüft die Zuordnung und zeigt die betroffenen Ausgänge. |
| `setup <PCI-Adresse>` | Richtet die Standardgrafikkarte für Plasma ein. | Zeigt Grafikkarte und Pfad des Startskripts. |
| `use <Grafikkarte>` | Wählt eine bestimmte GPU und beendet nach Bestätigung die Sitzung. | Zeigt Ziel, erkannte Ausgänge, DRM-Pfad und geplantes Sitzungsende. |
| `switch` | Wählt die andere Grafikkarte, wenn genau zwei Grafikkarten verbundene Ausgänge haben und die KWin-Vorgabe eindeutig zu einer davon passt. | Ermittelt die andere Grafikkarte und zeigt denselben Wechselplan wie `use`. |
| `enable [PCI-Adresse]` | Versucht, eine Grafikkarte ohne gebundenen Treiber zu aktivieren. | Zeigt das vorgesehene Treibermodul und die mögliche PCI-Bindung. |
| `--help` oder `-h` | Zeigt die Befehlsübersicht. | Keine weitere Aktion. |

`use` akzeptiert auch den aktuellen Grafikkartennamen (`card1`), den DRM-Geräteknoten (`/dev/dri/card1`) oder den von `status` angezeigten Pfad unter `/dev/dri/by-path/`. Für wiederholte Aufrufe empfiehlt sich die PCI-Adresse.

## Treiber laden

`enable` ist nur für PCI-Grafikkarten ohne gebundenen Treiber vorgesehen. Starte den Befehl ohne `sudo`. GPU Switcher verwendet Polkit mit `pkexec`, um `/usr/sbin/modprobe` mit Administratorrechten auszuführen. Muss das Programm die Grafikkarte anschließend noch an den Treiber binden, kann eine zweite Abfrage erscheinen. Ohne PCI-Adresse funktioniert die automatische Auswahl nur bei genau einer ungebundenen Grafikkarte.

> [!WARNING]
> **Bei einer RTX 4060 mit geladenem NVIDIA-Kernelmodul und einer ungebundenen GTX 650 Ti ist besondere Vorsicht nötig.** GPU Switcher schlägt für die GTX `nouveau` vor. Beide Treiber gleichzeitig zu laden kann das System destabilisieren. Prüfe die Treiberkombination vor der Aktivierung. Wenn du ihre Verträglichkeit nicht einschätzen kannst, bleibe beim Trockenlauf.

```sh
~/.local/bin/gpu-switcher enable 0000:04:00.0 --dry-run
```

GPU Switcher wählt das Modul nach Hersteller aus. Für AMD schlägt es `amdgpu` vor, für Intel `i915` und für NVIDIA `nouveau`. Die Auswahl berücksichtigt das konkrete Modell und dessen Treiberunterstützung nicht. Das Laden des Moduls kann weitere Geräte betreffen.

Wenn du die Kompatibilität geprüft hast, kannst du den Befehl ohne `--dry-run` ausführen. Erkennt das Programm das geladene NVIDIA-Modul, verlangt es vor dem Laden von `nouveau` eine ausdrückliche Bestätigung. Nach dem Laden versucht es bei Bedarf, das PCI-Gerät über die `bind`-Schnittstelle des Treibers zu verbinden. Prüfe anschließend mit `status`, ob ein Geräteknoten und ein verbundener Ausgang vorhanden sind.

## Wiederherstellung

- **Die Sitzung läuft weiter.** Wenn `loginctl` scheitert, kann die Auswahl bereits gespeichert sein. Prüfe `status` und melde dich bei Bedarf manuell ab und wieder an.
- **Der Bildschirm bleibt dunkel.** Prüfe zuerst den Monitoreingang. Nach einem Rechnerneustart verfällt die temporäre Auswahl. Wähle dann den Eingang der Standardgrafikkarte.
- **Die grafische Anmeldung scheitert weiterhin.** Wechsle auf eine Textkonsole, beispielsweise mit `Strg+Alt+F3`, und melde dich als derselbe Benutzer an. Verschiebe das Startskript aus dem Plasma-Verzeichnis. Das folgende Kommando fragt vor dem Überschreiben einer vorhandenen Sicherung nach.

  ```sh
  config_dir="${XDG_CONFIG_HOME:-$HOME/.config}"
  mv -i "$config_dir/plasma-workspace/env/gpu-switcher.sh" "$config_dir/gpu-switcher.sh.disabled"
  ```

  Melde dich anschließend erneut grafisch an. Falls eine frühere Version `KWIN_DRM_DEVICES` in `/etc/environment` eingetragen hat, prüfe diese systemweite Einstellung separat.

## Wie Plasma die Grafikkarte auswählt

Das Startskript ermittelt bei jeder Anmeldung den aktuellen DRM-Pfad und setzt `KWIN_DRM_DEVICES` für KWin. Die temporäre Auswahl steht zusammen mit der Linux-Boot-ID in `~/.local/state/gpu-switcher/selection`. Ein Neustart erzeugt eine neue Boot-ID.

Das Programm prüft zuerst die Auswahl für die aktuelle Boot-ID, dann die Standardgrafikkarte und zuletzt die als Boot-GPU markierte Grafikkarte. Es benötigt jeweils einen erkannten Geräteknoten und einen verbundenen Ausgang. Findet es keine passende Grafikkarte, entfernt das Skript die Vorgabe aus seiner Umgebung. Welche Grafikkarte das Bild beim Hochfahren ausgibt, bestimmen Firmware und Bootloader.

## Lizenz

[GNU General Public License v3.0](LICENSE)
