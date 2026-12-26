use std::env;
use std::fmt;

pub fn arg<T: fmt::Display>(value: &T) -> &dyn fmt::Display {
    value
}

pub fn fmt(template: &str, args: &[&dyn fmt::Display]) -> String {
    let mut out = String::new();
    let mut rest = template;
    for arg in args {
        match rest.find("{}") {
            Some(idx) => {
                out.push_str(&rest[..idx]);
                out.push_str(&arg.to_string());
                rest = &rest[idx + 2..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    De,
    En,
}

pub fn detect() -> Lang {
    detect_with(|var| env::var(var).ok())
}

fn detect_with(get: impl Fn(&str) -> Option<String>) -> Lang {
    for var in ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"] {
        let Some(value) = get(var) else { continue };
        let lower = value.to_lowercase();
        let locale = lower.split('.').next().unwrap_or("");
        if lower.is_empty() || locale == "c" || locale == "posix" {
            continue;
        }
        let german = lower
            .split([':', '_'])
            .any(|part| part == "de")
            || lower.starts_with("de");
        return if german { Lang::De } else { Lang::En };
    }
    Lang::En
}

pub struct T {
    pub app_name: &'static str,
    pub status_title: &'static str,
    pub sel_heading: &'static str,
    pub sel_saved: &'static str,
    pub sel_kwin: &'static str,
    pub sel_none: &'static str,
    pub sel_not_set: &'static str,
    pub sel_kwin_missing: &'static str,
    pub sel_ok: &'static str,
    pub sel_mismatch: &'static str,
    pub cards_heading: &'static str,
    pub cards_none: &'static str,
    pub lbl_driver: &'static str,
    pub lbl_boot_vga: &'static str,
    pub lbl_path: &'static str,
    pub lbl_node: &'static str,
    pub lbl_monitor: &'static str,
    pub lbl_no_driver: &'static str,
    pub lbl_yes: &'static str,
    pub lbl_no: &'static str,
    pub monitor_connected: &'static str,
    pub monitor_none: &'static str,
    pub unbound_heading: &'static str,
    pub next_steps: &'static str,
    pub check_vram: &'static str,
    pub after_activation: &'static str,
    pub switch_notice: &'static str,
    pub vram_unknown: &'static str,
    pub panel_title: &'static str,
    pub panel_current: &'static str,
    pub panel_target: &'static str,
    pub panel_switch: &'static str,
    pub panel_no_active: &'static str,
    pub steps_heading: &'static str,
    pub step_env: &'static str,
    pub step_env_hint: &'static str,
    pub step_session: &'static str,
    pub after_heading: &'static str,
    pub after_screen: &'static str,
    pub after_monitor: &'static str,
    pub after_monitor_new: &'static str,
    pub after_monitor_old: &'static str,
    pub after_monitor_fallback: &'static str,
    pub after_unsaved: &'static str,
    pub after_verify: &'static str,
    pub enable_no_unbound: &'static str,
    pub enable_multiple: &'static str,
    pub enable_pick: &'static str,
    pub enable_start: &'static str,
    pub enable_unknown_vendor: &'static str,
    pub enable_load_manually: &'static str,
    pub enable_warn: &'static str,
    pub confirm_nouveau: &'static str,
    pub aborted: &'static str,
    pub enable_failed: &'static str,
    pub enable_bind_failed: &'static str,
    pub enable_no_bind: &'static str,
    pub enable_success: &'static str,
    pub enable_has_outputs: &'static str,
    pub enable_no_outputs: &'static str,
    pub enable_no_card: &'static str,
    pub enable_no_card_later: &'static str,
    pub switch_need_two: &'static str,
    pub confirm_restart: &'static str,
    pub confirm_ready: &'static str,
    pub use_no_match: &'static str,
    pub use_warn_no_monitor: &'static str,
    pub switch_started: &'static str,
    pub switch_not_returned: &'static str,
    pub terminate_failed: &'static str,
    pub saved_manual: &'static str,
    pub prompt_suffix: &'static str,
    pub err_prefix: &'static str,
    pub err_cmd_start: &'static str,
    pub err_cmd_exit: &'static str,
    pub err_pkexec_tee_start: &'static str,
    pub err_tee_write: &'static str,
    pub err_tee_wait: &'static str,
    pub err_tee_exit: &'static str,
    pub err_session: &'static str,
    pub boot_default: &'static str,
    pub err_setup: &'static str,
    pub err_install: &'static str,
    pub help_setup: &'static str,
    pub err_node: &'static str,
    pub err_save_selection: &'static str,
    pub err_unknown_option: &'static str,
    pub err_unknown_command: &'static str,
    pub err_use_needs_card: &'static str,
    pub err_ambiguous: &'static str,
    pub err_no_device_match: &'static str,
    pub help_title: &'static str,
    pub help_privileges: &'static str,
    pub help_usage: &'static str,
    pub help_status: &'static str,
    pub help_enable: &'static str,
    pub help_switch: &'static str,
    pub help_use: &'static str,
    pub help_use_args: &'static str,
    pub help_options: &'static str,
    pub help_yes: &'static str,
    pub help_dry: &'static str,
    pub help_help: &'static str,
    pub help_example: &'static str,
}

impl T {
    pub fn new(lang: Lang) -> T {
        match lang {
            Lang::De => T {
                app_name: "gpu-switcher",
                status_title: "GPU-Wechsler — Status",
                sel_heading: "GPU-Auswahl:",
                sel_saved: "Nächste Anmeldung",
                sel_kwin: "KDE (läuft)",
                sel_none: "Keine GPU-Vorgabe ermittelt.",
                sel_not_set: "(nicht gesetzt)",
                sel_kwin_missing: "(keine eindeutige Vorgabe für diese Sitzung gefunden)",
                sel_ok: "-> beides stimmt überein",
                sel_mismatch: "Die Vorgaben unterscheiden sich.",
                cards_heading: "Grafikkarten im System:",
                cards_none: "(keine gefunden — auf dem Zielgerät ausführen, wo /dev/dri verfügbar ist)",
                lbl_driver: "Treiber",
                lbl_boot_vga: "Boot-Grafik",
                lbl_path: "Pfad (fest)",
                lbl_node: "Knoten",
                lbl_monitor: "Monitor",
                lbl_no_driver: "(kein Treiber)",
                lbl_yes: "ja",
                lbl_no: "nein",
                monitor_connected: "Bildschirm: ja — angeschlossene Ausgänge:",
                monitor_none: "Bildschirm: nein — kein Monitor angeschlossen",
                unbound_heading: "Grafikkarten ohne gebundenen Treiber:",
                check_vram: "NVIDIA-Speicherbelegung und Prozesse prüfen",
                after_activation: "Nur wenn status danach einen Geräteknoten und einen angeschlossenen Monitor zeigt:",
                next_steps: "Mögliche nächste Schritte",
                switch_notice: "Ein bestätigter Wechsel beendet die Sitzung. Vorher Arbeit speichern.",
                vram_unknown: "VRAM-Belegung und Rechenverfügbarkeit werden nicht geprüft.",
                panel_title: "GPU-Wechsler — Wechselplan",
                panel_current: "AKTUELL",
                panel_target: "ZIEL",
                panel_switch: "Wechsel",
                panel_no_active: "(keine Auswahl gemerkt)",
                steps_heading: "Geplanter Ablauf:",
                step_env: "GPU für diesen Systemstart festlegen",
                step_env_hint: "Beim Neustart gilt wieder die Standard-GPU.",
                step_session: "Anmeldung neu starten",
                after_heading: "Was du nach dem Umschalten tun musst:",
                after_screen: "1. Beim Beenden der Sitzung kann das Bild kurz ausfallen.",
                after_monitor: "2. Am Monitor umstellen: Der Monitor muss auf den Ausgang der NEUEN Grafikkarte zeigen.",
                after_monitor_new: "Ausgang der Zielkarte",
                after_monitor_old: "Bisheriger GPU-Ausgang",
                after_monitor_fallback: "   Falls kein Bild zurückkommt: Am Monitor den Eingang (Source/Input) umstellen, z.B. von DP auf HDMI.",
                after_unsaved: "3. Melde dich erneut an und öffne deine Programme.",
                after_verify: "4. Nach der erneuten Anmeldung prüfen",
                enable_no_unbound: "Keine nicht aktivierten Grafikkarten gefunden — alle Grafikkarten sind schon aktiv.",
                enable_multiple: "Mehrere nicht aktivierte Grafikkarten gefunden:",
                enable_pick: "Bitte angeben, welche aktiviert werden soll: gpu-switcher enable <pci-busid>",
                enable_start: "Aktiviere Grafikkarte",
                enable_unknown_vendor: "Unbekannter Hersteller {} für {} — kann keinen Treiber automatisch wählen.",
                enable_load_manually: "Den passenden Treiber manuell laden und erneut ausführen.",
                enable_warn: "WARNUNG: nouveau neben dem proprietären NVIDIA-Treiber kann das System destabilisieren. Die Treiberbindung ist nicht garantiert.",
                confirm_nouveau: "Trotz des Risikos mit nouveau fortfahren?",
                aborted: "Abgebrochen.",
                enable_failed: "Treiber {} konnte nicht geladen werden. Prüfe die Polkit-Freigabe und die Verfügbarkeit des Treibermoduls.",
                enable_bind_failed: "Hinweis: Das explizite Binden ist fehlgeschlagen; es passiert vielleicht beim nächsten Start.",
                enable_no_bind: "Hinweis: Der Treiber {} hat keine Bind-Schnittstelle; er bindet vielleicht automatisch.",
                enable_success: "Erfolg: {} ist jetzt aktiv als Grafikkarte {} (Treiber {}).",
                enable_has_outputs: "Ein Monitor ist angeschlossen.",
                enable_no_outputs: "Es ist noch kein Monitor angeschlossen — erst einen Monitor anschließen, um sie als Bildschirm-Grafikkarte zu nutzen.",
                enable_no_card: "Treiber geladen, aber für {} ist noch kein Kartenknoten erschienen.",
                enable_no_card_later: "Er erscheint vielleicht gleich oder nach einem Neustart.",
                switch_need_two: "Es werden genau 2 Grafikkarten mit Bildschirm benötigt, gefunden: {}",
                confirm_ready: "Hast du wirklich alles gespeichert, die Kabelverbindung zur Zielkarte geprüft und weißt du, wie du am Monitor den passenden Eingang wählst? Jetzt Sitzung beenden?",
                confirm_restart: "GPU für die nächste Anmeldung wechseln und die Sitzung beenden?",
                use_no_match: "Keine Grafikkarte passt zu '{}'",
                use_warn_no_monitor: "{} hat keinen angeschlossenen Monitor.",
                switch_started: "Beenden der Sitzung angefordert.",
                switch_not_returned: "Melde dich erneut an und wähle den passenden Monitoreingang.",
                terminate_failed: "Hinweis: Die Anmeldung ließ sich nicht automatisch beenden ({}).",
                saved_manual: "Die Auswahl ist gespeichert. Ab- und wieder anmelden, um sie zu übernehmen.",
                prompt_suffix: "[j/N]: ",
                err_prefix: "Fehler:",
                err_cmd_start: "`{}` konnte nicht gestartet werden: {}",
                err_cmd_exit: "`{} {}` endete mit {}",
                err_pkexec_tee_start: "`pkexec tee` konnte nicht gestartet werden: {}",
                err_tee_write: "Schreiben in `tee` fehlgeschlagen: {}",
                err_tee_wait: "Warten auf `tee` fehlgeschlagen: {}",
                err_tee_exit: "`pkexec tee` endete mit {}",
                err_session: "Numerische XDG_SESSION_ID fehlt. Wechsel abgebrochen.",
                boot_default: "Standard-GPU beim Start",
                err_setup: "Zuerst setup <PCI-Adresse> ausführen.",
                err_install: "Installation prüfen",
                help_setup: "Standard-GPU für Plasma festlegen",
                err_node: "DRM-Geräteknoten fehlt.",
                err_save_selection: "Auswahl konnte nicht gemerkt werden: {}",
                err_unknown_option: "Unbekannte Option '{}'",
                err_unknown_command: "Unbekannter Befehl '{}'",
                err_use_needs_card: "'use' braucht eine Angabe für die Grafikkarte",
                err_ambiguous: "Keine eindeutige KWin-Auswahl für zwei Karten. Ziel mit use <card> angeben.",
                err_no_device_match: "Keine nicht aktivierte Grafikkarte passt zu '{}'",
                help_title: "gpu-switcher — Grafikkarte für die nächste Plasma-Anmeldung wählen",
                help_privileges: "Alle Befehle als normaler Benutzer ohne sudo ausführen.\nNur enable fordert bei Bedarf über pkexec Administratorrechte an.\nMit --dry-run entfällt die Rechteanforderung.",
                help_usage: "Verwendung:",
                help_status: "Grafikkarten und aktuelle Auswahl anzeigen",
                help_enable: "Treiber für eine ungebundene Grafikkarte laden",
                help_switch: "Zur anderen Bildschirm-Grafikkarte wechseln",
                help_use: "Zu einer bestimmten Grafikkarte wechseln",
                help_use_args: "(card1, 0000:06:00.0, /dev/dri/by-path/pci-..., /dev/dri/card1)",
                help_options: "Optionen:",
                help_yes: "Erste Wechselabfrage überspringen. Sicherheitsbestätigung bleibt Pflicht.",
                help_dry: "Testmodus: zeigt den geplanten Ablauf, ändert nichts",
                help_help: "Diese Hilfe anzeigen",
                help_example: "Beispiel: gpu-switcher switch --dry-run   (zeigt nur an, was passieren würde)",
            },
            Lang::En => T {
                app_name: "gpu-switcher",
                status_title: "GPU Switcher — status",
                sel_heading: "GPU selection:",
                sel_saved: "Next login",
                sel_kwin: "KDE (running)",
                sel_none: "No GPU setting detected.",
                sel_not_set: "(not set)",
                sel_kwin_missing: "(no unique setting found for this session)",
                sel_ok: "-> both match",
                sel_mismatch: "The settings differ.",
                cards_heading: "Graphics cards in the system:",
                cards_none: "(none found — run on the target machine where /dev/dri is available)",
                lbl_driver: "Driver",
                lbl_boot_vga: "Boot graphics",
                lbl_path: "Path (stable)",
                lbl_node: "Node",
                lbl_monitor: "Monitor",
                lbl_no_driver: "(no driver)",
                lbl_yes: "yes",
                lbl_no: "no",
                monitor_connected: "Display: yes — connected outputs:",
                monitor_none: "Display: no — no monitor connected",
                unbound_heading: "Graphics cards without a bound driver:",
                check_vram: "Check NVIDIA memory usage and processes",
                after_activation: "Only if status then shows a device node and a connected display:",
                next_steps: "Available commands",
                switch_notice: "Confirming a switch ends the session. Save your work first.",
                vram_unknown: "VRAM usage and compute availability are not checked.",
                panel_title: "GPU Switcher — switch plan",
                panel_current: "CURRENT",
                panel_target: "TARGET",
                panel_switch: "switch",
                panel_no_active: "(no selection recorded)",
                steps_heading: "Planned steps:",
                step_env: "Set GPU for this boot",
                step_env_hint: "A reboot restores the default GPU.",
                step_session: "Restart the session",
                after_heading: "What you must do after switching:",
                after_screen: "1. The screen may go blank when the session ends.",
                after_monitor: "2. Switch at the monitor: it must use the output of the NEW graphics card.",
                after_monitor_new: "Target GPU output",
                after_monitor_old: "Previous GPU output",
                after_monitor_fallback: "   If no picture returns: change the monitor input (Source/Input), e.g. from DP to HDMI.",
                after_unsaved: "3. Sign in again and reopen your applications.",
                after_verify: "4. After signing in again, check",
                enable_no_unbound: "No inactive graphics cards found — all cards are already active.",
                enable_multiple: "Several inactive graphics cards found:",
                enable_pick: "Specify which one to enable: gpu-switcher enable <pci-busid>",
                enable_start: "Enabling graphics card",
                enable_unknown_vendor: "Unknown vendor {} for {} — cannot auto-select a driver.",
                enable_load_manually: "Load the matching kernel driver manually, then run again.",
                enable_warn: "WARNING: Loading nouveau alongside the proprietary NVIDIA driver can destabilize the system. Driver binding is not guaranteed.",
                confirm_nouveau: "Continue with nouveau despite the risk?",
                aborted: "Aborted.",
                enable_failed: "Failed to load driver {}. Check Polkit authorization and whether the driver module is available.",
                enable_bind_failed: "Note: the explicit bind failed; it may happen on the next boot.",
                enable_no_bind: "Note: driver {} has no bind interface; it may bind automatically.",
                enable_success: "Success: {} is now active as graphics card {} (driver {}).",
                enable_has_outputs: "A display is connected.",
                enable_no_outputs: "No monitor is connected yet — attach a monitor to use it as a display card.",
                enable_no_card: "Driver loaded, but no card node appeared for {} yet.",
                enable_no_card_later: "It may appear shortly or after a reboot.",
                switch_need_two: "Exactly 2 cards with a display are required, found: {}",
                confirm_ready: "Have you saved all work, checked the cable to the target GPU and confirmed how to select the correct monitor input? End the session now?",
                confirm_restart: "Switch GPUs for the next login and end this session?",
                use_no_match: "No graphics card matches '{}'",
                use_warn_no_monitor: "No monitor connected to {}.",
                switch_started: "Session termination requested.",
                switch_not_returned: "Sign in again and select the correct monitor input.",
                terminate_failed: "Note: the session could not be terminated automatically ({}).",
                saved_manual: "The selection is saved. Log out and back in to apply it.",
                prompt_suffix: "[y/N]: ",
                err_prefix: "Error:",
                err_cmd_start: "Failed to start `{}`: {}",
                err_cmd_exit: "`{} {}` exited with {}",
                err_pkexec_tee_start: "Failed to start `pkexec tee`: {}",
                err_tee_write: "Failed to write to `tee`: {}",
                err_tee_wait: "Failed to wait for `tee`: {}",
                err_tee_exit: "`pkexec tee` exited with {}",
                err_session: "Missing numeric XDG_SESSION_ID. Switch aborted.",
                boot_default: "Default GPU at boot",
                err_setup: "Run setup <PCI address> first.",
                err_install: "Check installation",
                help_setup: "Set the default GPU for Plasma",
                err_node: "Missing DRM device node.",
                err_save_selection: "Failed to record selection: {}",
                err_unknown_option: "Unknown option '{}'",
                err_unknown_command: "Unknown command '{}'",
                err_use_needs_card: "'use' requires a card argument",
                err_ambiguous: "Cannot identify the current card among exactly two displays. Specify a target with use <card>.",
                err_no_device_match: "No inactive graphics card matches '{}'",
                help_title: "gpu-switcher — choose the graphics card for your next Plasma login",
                help_privileges: "Run all commands as your regular user without sudo.\nOnly enable requests administrator privileges through pkexec when needed.\nWith --dry-run, no privileges are requested.",
                help_usage: "Usage:",
                help_status: "Show graphics cards and the current selection",
                help_enable: "Load a driver for a graphics card without one",
                help_switch: "Switch to the other display graphics card",
                help_use: "Switch to a specific graphics card",
                help_use_args: "(card1, 0000:06:00.0, /dev/dri/by-path/pci-..., /dev/dri/card1)",
                help_options: "Options:",
                help_yes: "Skip the initial switch prompt. Final safety confirmation is required.",
                help_dry: "Test mode: show the planned steps, change nothing",
                help_help: "Show this help",
                help_example: "Example: gpu-switcher switch --dry-run   (only shows what would happen)",
            },
        }
    }

}

#[cfg(test)]
mod tests {
    use super::{detect_with, Lang};

    fn detect(vars: &[(&str, &str)]) -> Lang {
        detect_with(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        })
    }

    #[test]
    fn detects_german_locales() {
        assert_eq!(detect(&[("LANG", "de_DE.UTF-8")]), Lang::De);
        assert_eq!(detect(&[("LANGUAGE", "de_DE:en_US")]), Lang::De);
        assert_eq!(detect(&[("LC_ALL", "C.UTF-8"), ("LANG", "de_DE")]), Lang::De);
    }

    #[test]
    fn defaults_to_english_for_non_german_locales() {
        assert_eq!(detect(&[("LANG", "en_US.UTF-8")]), Lang::En);
        assert_eq!(detect(&[("LANG", "C.UTF-8")]), Lang::En);
        assert_eq!(detect(&[]), Lang::En);
    }
}
