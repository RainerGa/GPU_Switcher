use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::{detect::{self, Card}, drm, i18n::T, state};

fn query(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new("timeout").args(["4s", program]).args(args)
        .stderr(Stdio::null()).output().ok()?;
    output.status.success().then(|| String::from_utf8(output.stdout).ok())?
}

fn active_session() -> Option<String> {
    let id = std::env::var("XDG_SESSION_ID").ok()?;
    id.parse::<u32>().ok()?;
    let info = query("loginctl", &["show-session", &id, "-p", "Active", "-p", "Type",
        "-p", "Class", "-p", "Remote", "-p", "State"])?;
    ["Active=yes", "Type=wayland", "Class=user", "Remote=no", "State=active"]
        .iter().all(|field| info.lines().any(|line| line == *field)).then_some(id)
}

fn plasma_outputs() -> Option<Vec<String>> {
    let json = query("kscreen-doctor", &["-j"])?;
    let mut jq = Command::new("jq")
        .args(["-er", r#".outputs[] | select(.enabled == true) |
            if .connected == true and (.name | type == "string") then .name else error("output") end"#])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let written = jq.stdin.take()?.write_all(json.as_bytes());
    let result = jq.wait_with_output().ok()?;
    written.ok()?;
    if !result.status.success() {
        return None;
    }
    Some(String::from_utf8(result.stdout).ok()?.lines().map(str::to_owned).collect())
}

// A connector name alone isn't globally unique across DRM devices.
fn owns_desktop(cards: &[Card], target: &Card, names: &[String]) -> bool {
    !names.is_empty() && names.iter().all(|name| {
        let mut owners = cards.iter().filter(|card| card.connectors.iter().any(|c| {
            c.name == *name && c.status == "connected" && c.enabled == Some(true)
        }));
        owners.next().is_some_and(|c| c.pci_addr == target.pci_addr) && owners.next().is_none()
    })
}

pub fn desktop_node() -> Option<String> {
    detect::kwin_drm_devices().or_else(|| {
        // KWin may protect /proc/<pid>/environ. Confirm the inherited value
        // independently against Plasma and active hardware outputs.
        let node = std::env::var("KWIN_DRM_DEVICES").ok()?;
        let cards = detect::detect_cards();
        let card = cards.iter().find(|c| c.matches_path(&node))?;
        active_session()?;
        owns_desktop(&cards, card, &plasma_outputs()?).then_some(node)
    })
}

fn previous<'a>(
    cards: &'a [Card], target: &str, source: &str, node: &str, screens: &[String],
) -> Option<&'a Card> {
    let unique = |pci: &str| {
        let mut found = cards.iter().filter(|c| c.pci_addr == pci && c.node.is_some());
        let first = found.next()?;
        found.next().is_none().then_some(first)
    };
    let desktop = unique(target)?;
    let old = unique(source)?;
    if desktop.node == old.node || !desktop.matches_path(node)
        || !owns_desktop(cards, desktop, screens)
        || old.connectors.is_empty()
        || old.connectors.iter().any(|c| c.enabled.is_none()
            || (c.enabled == Some(true) && c.status != "connected"))
    {
        return None;
    }
    Some(old)
}

fn checked_card(session: &str, pair: &(String, String)) -> Option<Card> {
    let node = std::env::var("KWIN_DRM_DEVICES").ok()?;
    if detect::kwin_drm_devices().is_some_and(|path| path != node) {
        return None;
    }
    let names = plasma_outputs()?;
    if active_session()? != session || state::output_pair().as_ref() != Some(pair) {
        return None;
    }
    previous(&detect::detect_cards(), &pair.0, &pair.1, &node, &names).cloned()
}

fn off(card: &Card) -> bool {
    card.connectors.iter().all(|c| c.enabled == Some(false))
}

pub fn start(t: &T, dry_run: bool, login: Option<&str>) -> Result<(), String> {
    let Some(pair) = state::output_pair() else {
        return if login.is_some() { Ok(()) } else { Err(t.outputs_skip.into()) };
    };
    if let Some(node) = login {
        if !detect::detect_cards().iter().any(|c| c.pci_addr == pair.0 && c.matches_path(node)) {
            return Err(t.outputs_unsafe.into());
        }
        if dry_run {
            return Ok(());
        }
        // The Plasma environment hook runs before the Wayland socket exists.
        // Let the user manager supply the new desktop environment to the worker.
        for _ in 0..30 {
            if query("systemctl", &["--user", "is-active", "graphical-session.target"]).is_some() {
                break;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
    let session = active_session().ok_or(t.outputs_unsafe)?;
    if login.is_none() {
        let old = checked_card(&session, &pair).ok_or(t.outputs_unsafe)?;
        if off(&old) {
            println!("{} [{}]", t.outputs_off, old.pci_addr);
            return Ok(());
        }
        let enabled: Vec<_> = old.connectors.iter().filter(|c| c.enabled == Some(true))
            .map(|c| c.name.as_str()).collect();
        println!("{} [{}] {}", t.help_outputs, old.pci_addr, enabled.join(", "));
    }
    if dry_run {
        return Ok(());
    }
    if query("systemctl", &["--user", "is-active", "graphical-session.target"]).is_none() {
        return Err(t.outputs_unsafe.into());
    }
    let status = Command::new("systemd-run").args([
        "--user", "--collect", "--unit=gpu-switcher-outputs", "--service-type=notify",
        "--property=NotifyAccess=all", "--property=PartOf=graphical-session.target",
        "--property=TimeoutStartSec=45s",
        &format!("--setenv=GPU_SWITCHER_REQUEST={session} {} {}", pair.0, pair.1),
    ]).arg(std::env::current_exe().map_err(|e| e.to_string())?)
        .arg("hold-outputs").status().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(t.outputs_failed.into());
    }
    println!("{} [{}]", t.outputs_off, pair.1);
    Ok(())
}

pub fn hold(t: &T, dry_run: bool) -> Result<(), String> {
    let pair = state::output_pair().ok_or(t.outputs_skip)?;
    let session = active_session().ok_or(t.outputs_unsafe)?;
    let request = format!("{session} {} {}", pair.0, pair.1);
    if std::env::var("GPU_SWITCHER_REQUEST").as_deref() != Ok(&request)
        || std::env::var_os("NOTIFY_SOCKET").is_none()
    {
        return Err(t.outputs_unsafe.into());
    }
    let mut card = None;
    for _ in 0..10 {
        card = checked_card(&session, &pair);
        if card.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    let old = card.ok_or(t.outputs_unsafe)?;
    if dry_run {
        return Ok(());
    }
    let guard = if off(&old) {
        None
    } else {
        let file = drm::disable(&old).map_err(|e| format!("{}: {e}", t.outputs_failed))?;
        std::thread::sleep(Duration::from_millis(300));
        if !checked_card(&session, &pair).is_some_and(|c| off(&c)) {
            return Err(t.outputs_failed.into());
        }
        Some(file)
    };
    println!("{} [{}]", t.outputs_off, old.pci_addr);
    if !Command::new("systemd-notify").arg("--ready").status().is_ok_and(|s| s.success()) {
        return Err(t.outputs_failed.into());
    }
    if guard.is_some() {
        // systemd closes the non-master FD when graphical-session.target stops.
        loop {
            std::thread::park();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::tests::card;

    fn cards() -> [Card; 2] {
        let mut gtx = card(1);
        gtx.connectors[0].name = "HDMI-A-3".into();
        [card(0), gtx]
    }

    fn source<'a>(cards: &'a [Card], target: usize, screens: &[&str]) -> Option<&'a Card> {
        previous(cards, &cards[target].pci_addr, &cards[1-target].pci_addr,
            cards[target].node.as_ref()?, &screens.iter().map(|s| s.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn both_directions_only_select_the_previous_gpu() {
        let cards = cards();
        assert_eq!(source(&cards, 0, &["DP-1"]).unwrap().name, "card1");
        assert_eq!(source(&cards, 1, &["HDMI-A-3"]).unwrap().name, "card0");
    }

    #[test]
    fn both_directions_work_across_vendors_and_identical_models() {
        let drivers = [
            ("0x1002", "amdgpu"),
            ("0x8086", "i915"),
            ("0x8086", "xe"),
            ("0x10de", "nvidia"),
            ("0x10de", "nouveau"),
            ("0xffff", "other"),
        ];
        for first in drivers {
            for second in drivers {
                let mut cards = [card(7), card(2)];
                for (gpu, (vendor, driver)) in cards.iter_mut().zip([first, second]) {
                    gpu.vendor = vendor.into();
                    gpu.driver = Some(driver.into());
                    gpu.device = "0x1234".into();
                }
                cards[0].connectors[0].name = "eDP-1".into();
                cards[1].connectors[0].name = "DVI-D-2".into();
                assert_eq!(source(&cards, 0, &["eDP-1"]).unwrap().name, "card2");
                assert_eq!(source(&cards, 1, &["DVI-D-2"]).unwrap().name, "card7");
            }
        }
    }

    #[test]
    fn multiple_monitors_and_an_unrelated_third_gpu() {
        let [mut desktop, old] = cards();
        let mut extra = desktop.connectors[0].clone();
        extra.name = "DP-4".into();
        desktop.connectors.push(extra);
        let mut third = card(5);
        third.connectors[0].name = "HDMI-A-2".into();
        let cards = [third, old, desktop];
        let select = |names: &[String]| previous(
            &cards, &cards[2].pci_addr, &cards[1].pci_addr,
            cards[2].by_path.as_deref().unwrap(), names,
        );
        assert_eq!(select(&["DP-4".into(), "DP-1".into()]).unwrap().name, "card1");
        assert!(select(&["DP-4".into(), "HDMI-A-2".into()]).is_none());
    }

    #[test]
    fn disabled_connector_remains_a_target_for_kwin() {
        let mut cards = cards();
        cards[1].connectors[0].enabled = Some(false);
        assert!(off(source(&cards, 0, &["DP-1"]).unwrap()));
        assert!(cards[1].display_capable());
        assert!(source(&cards, 1, &["HDMI-A-3"]).is_none());
        cards[1].connectors[0].enabled = Some(true);
        assert!(source(&cards, 1, &["HDMI-A-3"]).is_some());
    }

    #[test]
    fn refuses_ambiguous_mixed_or_missing_plasma_screens() {
        let mut cards = cards();
        for screens in [&[][..], &["HDMI-A-3"], &["DP-1", "HDMI-A-3"], &["unknown"]] {
            assert!(source(&cards, 0, screens).is_none());
        }
        cards[1].connectors[0].name = "DP-1".into();
        assert!(source(&cards, 0, &["DP-1"]).is_none());
    }

    #[test]
    fn refuses_fallback_same_card_or_incomplete_state() {
        let mut cards = cards();
        let pci = &cards[0].pci_addr;
        let old = &cards[1].pci_addr;
        let names = ["DP-1".into()];
        assert!(previous(&cards, pci, pci, "/dev/dri/card0", &names).is_none());
        assert!(previous(&cards, pci, old, "/dev/dri/card1", &names).is_none());
        assert!(previous(&cards[..1], pci, old, "/dev/dri/card0", &names).is_none());
        cards[1].connectors[0].enabled = None;
        assert!(source(&cards, 0, &["DP-1"]).is_none());
    }
}
