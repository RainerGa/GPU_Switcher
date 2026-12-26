# GPU Switcher

[![Linux build](https://github.com/RainerGa/GPU_Switcher/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/RainerGa/GPU_Switcher/actions/workflows/build.yml)
[![GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg)](https://www.rust-lang.org/)

[English](README.md) · **Deutsch**

GPU Switcher wählt die Grafikkarte für deine nächste **KDE-Plasma-6-Sitzung unter Wayland**. Du kannst zwischen zwei Karten wechseln und nach einem Neustart automatisch zur Standardkarte zurückkehren.

## Warum GPU Switcher entstanden ist

Wenn ich ein großes Sprachmodell (LLM) lokal ausführe, möchte ich die stärkste Grafikkarte im Rechner bei Bedarf exklusiv für KI-Berechnungen nutzen. Im Alltag belegt auch der Desktop einen Teil ihres Grafikspeichers. Wechsle ich mit Plasma auf die zweite Karte, bleibt mehr VRAM für die Modellgewichte und den Kontext des Sprachmodells. Gleichzeitig kann ich am Desktop weiterarbeiten.

Für die exklusive Nutzung wähle ich die stärkere Karte in der KI-Anwendung aus und prüfe, ob andere Prozesse darauf zugreifen. GPU Switcher steuert nur die GPU-Auswahl für den Desktop.

**Beispiel:** Die RTX 4060 ist als Standard eingerichtet. Du wechselst zur GTX 650 Ti und meldest dich erneut an. Weitere Anmeldungen im selben Systemstart nutzen weiterhin die GTX. Nach einem Neustart wählt Plasma wieder die RTX, sofern sie verfügbar ist.

## Voraussetzungen

- Linux mit KDE Plasma 6, Wayland und systemd-logind
- Ein verbundenes Display und ein DRM-Geräteknoten für die Zielkarte
- Rust stable und Cargo zum Kompilieren
- Polkit und `/usr/sbin/modprobe` für die optionale Treiberaktivierung

## Installation

Führe die Befehle im Projektverzeichnis als angemeldeter Benutzer aus. Das Plasma-Startskript erwartet das Programm unter `~/.local/bin/gpu-switcher`.

```sh
cargo test --locked
cargo build --release --locked
install -Dm755 target/release/gpu-switcher ~/.local/bin/gpu-switcher
```

## Standard-GPU einrichten

Ermittle die PCI-Adresse mit `status` und ersetze die Beispieladresse durch deine eigene. `--dry-run` zeigt den vorgesehenen Skriptpfad. Erst der zweite Aufruf von `setup` schreibt das Skript.

```sh
~/.local/bin/gpu-switcher status
~/.local/bin/gpu-switcher setup 0000:09:00.0 --dry-run
~/.local/bin/gpu-switcher setup 0000:09:00.0
```

## GPU wechseln

> **Speichere deine Arbeit.** Ein bestätigter Wechsel beendet die aktuelle Sitzung. Halte eine Textkonsole für die Wiederherstellung bereit.

Prüfe die Zielkarte mit `status`. Im Beispiel ist `card1` die zweite GPU. Prüfe den Ablauf vor dem Wechsel.

```sh
~/.local/bin/gpu-switcher use card1 --dry-run
~/.local/bin/gpu-switcher use card1
```

Melde dich erneut an und wechsle bei Bedarf den Monitoreingang. `use` akzeptiert auch PCI-Adressen, DRM-Geräteknoten und erkannte `by-path`-Pfade. `switch` wählt die andere Karte, wenn genau zwei Karten ein Display haben und KWin eine eindeutige Auswahl meldet. Beide Befehle benötigen eine numerische `XDG_SESSION_ID`. `--yes` überspringt die Bestätigung.

## Treiber aktivieren

Fehlt der Treiber, prüfe zuerst mit `~/.local/bin/gpu-switcher enable 0000:04:00.0 --dry-run` den geplanten Vorgang. Verwende die PCI-Adresse deiner Karte. Ohne Adresse setzt `enable` genau eine ungebundene GPU voraus. Nach der Prüfung kannst du den Befehl ohne `--dry-run` ausführen und erneut `status` prüfen.

Das Programm versucht `amdgpu` für AMD, `i915` für Intel und `nouveau` für NVIDIA. Prüfe die Kompatibilität vorher. Das Laden eines Moduls kann weitere Geräte betreffen. **Nouveau neben dem proprietären NVIDIA-Treiber kann das System destabilisieren** und erfordert eine ausdrückliche Bestätigung.

## Funktionsweise und Grenzen

- Das Startskript unter `${XDG_CONFIG_HOME:-$HOME/.config}/plasma-workspace/env/gpu-switcher.sh` ermittelt den aktuellen DRM-Pfad und setzt `KWIN_DRM_DEVICES` für dein Benutzerkonto. Firmware und Bootloader steuern das erste Bootbild.
- Die temporäre Auswahl steht mit der Linux-Boot-ID in `~/.local/state/gpu-switcher/selection`. Bei neuer Boot-ID gilt die Standardkarte. Ist die Zielkarte nicht verfügbar, versucht das Programm die Standardkarte und danach die Boot-GPU.
- `status` zeigt die geplante Auswahl und die ermittelte KWin-Vorgabe. Prüfe Bildausgabe und Renderer separat. Treiber bleiben geladen. Andere Prozesse und Treiberreservierungen können VRAM belegen. Prüfe die Belegung beispielsweise mit `nvidia-smi` auf unterstützten Karten.
- Automatisierte Tests prüfen unter anderem die GPU-Auswahl und den Wechsel der Boot-ID. Ein vollständiger Hardwarewechsel mit VRAM-Messung in beide Richtungen steht noch aus.

## Wiederherstellung

Scheitert das Sitzungsende, kann die Auswahl bereits gespeichert sein. Melde dich neu an oder starte den Rechner neu. Bei Problemen mit der grafischen Anmeldung verschiebe das Startskript über eine Textkonsole aus dem Verzeichnis `env`. Frühere systemweite Einträge in `/etc/environment` musst du separat zurücksetzen.

## Lizenz

[GNU General Public License v3.0](LICENSE)
