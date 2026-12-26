use std::io::{IsTerminal, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::detect;
use crate::i18n::T;
use crate::state;
use crate::ui::{self, Style};

fn confirm(t: &T, prompt: &str) -> bool {
    if !std::io::stdin().is_terminal() {
        return false;
    }
    print!("{} {}", prompt, t.prompt_suffix);
    if std::io::stdout().flush().is_err() {
        return false;
    }
    let mut line = String::new();
    if std::io::stdin().read_line(&mut line).unwrap_or(0) == 0 {
        return false;
    }
    matches!(line.trim().to_lowercase().as_str(), "y" | "yes" | "j" | "ja")
}

fn confirm_switch(t: &T, yes: bool, mut ask: impl FnMut(&str) -> bool) -> bool {
    (yes || ask(t.confirm_restart)) && ask(t.confirm_ready)
}

fn run_cmd(t: &T, program: &str, args: &[String]) -> Result<(), String> {
    let status = Command::new(program)
        .args(args)
        .status()
        .map_err(|e| tf!(t.err_cmd_start, program, e))?;
    if status.success() {
        Ok(())
    } else {
        let arg_text = args.join(" ");
        Err(tf!(t.err_cmd_exit, program, arg_text, status))
    }
}

fn pkexec_cmd(t: &T, program: &str, args: &[String]) -> Result<(), String> {
    let mut full = vec![program.to_string()];
    full.extend_from_slice(args);
    run_cmd(t, "pkexec", &full)
}

fn pkexec_write_file(t: &T, path: &Path, content: &str) -> Result<(), String> {
    let mut child = Command::new("pkexec")
        .arg("/usr/bin/tee")
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| tf!(t.err_pkexec_tee_start, e))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(content.as_bytes())
            .map_err(|e| tf!(t.err_tee_write, e))?;
    }
    let status = child
        .wait()
        .map_err(|e| tf!(t.err_tee_wait, e))?;
    if status.success() {
        Ok(())
    } else {
        Err(tf!(t.err_tee_exit, status))
    }
}

fn session_id() -> Option<String> {
    std::env::var("XDG_SESSION_ID")
        .ok()
        .filter(|id| id.parse::<u32>().is_ok())
}

fn terminate_session(t: &T) -> Result<(), String> {
    let id = session_id().ok_or(t.err_session.to_string())?;
    run_cmd(t, "loginctl", &["terminate-session".into(), id])
}

fn print_steps(t: &T, style: &Style, value: &str) {
    println!();
    println!("{}", style.bold(&t.steps_heading));
    println!("  1. {}", t.step_env);
    println!("       KWIN_DRM_DEVICES={value}");
    println!("     {}", style.dim(&t.step_env_hint));

    let command = session_id()
        .map(|id| format!("loginctl terminate-session {id}"))
        .unwrap_or_else(|| t.err_session.into());
    println!("  2. {}: {}", t.step_session, command);
}

fn print_after(t: &T, style: &Style, current: Option<&detect::Card>, target: &detect::Card) {
    println!();
    println!("{}", style.bold(&t.after_heading));
    println!("  {}", t.after_screen);
    println!("  {}", style.yellow(&t.after_monitor));
    if let Some(card) = current {
        let outputs = card.connected_outputs();
        if !outputs.is_empty() {
            println!("     {}: {}", t.after_monitor_old, outputs.join(", "));
        }
    }
    let outputs = target.connected_outputs();
    if !outputs.is_empty() {
        println!("     {}: {}", t.after_monitor_new, outputs.join(", "));
    }
    println!("  {}", t.after_monitor_fallback);
    println!("  {}", t.after_unsaved);
    println!("  {}: {} status", t.after_verify, invocation(t));
}

fn do_switch(
    t: &T,
    style: &Style,
    card: &detect::Card,
    dry_run: bool,
    yes: bool,
) -> Result<(), String> {
    let active = detect::kwin_drm_devices();
    let current = match active {
        Some(a) => detect::detect_cards()
            .iter()
            .find(|c| c.matches_path(&a))
            .cloned(),
        None => None,
    };

    if !card.display_capable() {
        return Err(tf!(t.use_warn_no_monitor, card.name));
    }
    let value = card.node.as_deref().ok_or(t.err_node.to_string())?;
    use std::os::unix::fs::FileTypeExt;
    if !Path::new(value).metadata().is_ok_and(|m| m.file_type().is_char_device()) {
        return Err(t.err_node.to_string());
    }

    if state::configured_default().is_none() {
        return Err(t.err_setup.into());
    }
    ui::panel(t, style, current.as_ref(), card);
    print_steps(t, style, value);
    print_after(t, style, current.as_ref(), card);

    if dry_run {
        let command = invocation(t);
        println!("  {command} use {}", card.pci_addr);
        return Ok(());
    }

    if session_id().is_none() {
        return Err(t.err_session.into());
    }
    if !confirm_switch(t, yes, |prompt| confirm(t, prompt)) {
        return Err(t.aborted.into());
    }

    state::write_active(&card.pci_addr).map_err(|e| tf!(t.err_save_selection, e))?;
    if let Err(e) = terminate_session(t) {
        println!("{}", style.yellow(&tf!(t.terminate_failed, e)));
        return Err(t.saved_manual.into());
    }
    println!("{}", style.green(&t.switch_started));
    println!("{}", t.switch_not_returned);
    Ok(())
}

fn pick_target<'a>(
    t: &T,
    cards: &'a [detect::Card],
    active: Option<&str>,
) -> Result<&'a detect::Card, String> {
    let active = active.ok_or(t.err_ambiguous)?;
    let [first, second] = cards else {
        return Err(t.err_ambiguous.into());
    };
    match (first.matches_path(active), second.matches_path(active)) {
        (true, false) => Ok(second),
        (false, true) => Ok(first),
        _ => Err(t.err_ambiguous.into()),
    }
}

pub fn invocation(t: &T) -> String {
    let program = std::env::args().next().unwrap_or_else(|| t.app_name.into());
    if !program.is_empty() && program.bytes().all(|b| b.is_ascii_alphanumeric() || b"/._-".contains(&b)) {
        program
    } else {
        format!("'{}'", program.replace('\'', "'\\''"))
    }
}

pub fn status(t: &T, style: &Style) -> Result<(), String> {
    let cards = detect::detect_cards();
    let pci = detect::detect_pci_displays();
    let default = state::configured_default();
    let active_state = default.as_deref().and_then(|pci| state::login_device(&cards, pci));
    let kwin_env = detect::kwin_drm_devices();

    println!("{}", style.bold(&t.status_title));
    println!("=======================");
    println!();
    println!("{}", style.bold(&t.sel_heading));
    if let Some(pci) = &default {
        println!("  {}: {}", t.boot_default, pci);
    } else {
        println!("  {}", t.err_setup);
    }
    match (&active_state, &kwin_env) {
        (Some(s), Some(k)) => {
            println!("  {}: {}", t.sel_saved, s);
            println!("  {}: {}", t.sel_kwin, k);
            if s == k {
                println!("  {}", style.green(&t.sel_ok));
            } else {
                println!("  {}", style.yellow(&t.sel_mismatch));
            }
        }
        (Some(s), None) => {
            println!("  {}: {}", t.sel_saved, s);
            println!("  {}: {}", t.sel_kwin, t.sel_kwin_missing);
        }
        (None, Some(k)) => {
            println!("  {}: {}", t.sel_saved, t.sel_not_set);
            println!("  {}: {}", t.sel_kwin, k);
        }
        (None, None) => {
            println!("  {}", t.sel_none);
        }
    }
    println!();

    println!("{}", style.bold(&t.cards_heading));
    if cards.is_empty() {
        println!("  {}", t.cards_none);
    }
    for card in &cards {
        println!(
            "  {} [{}] {} {}={} {}={}",
            card.name,
            card.pci_addr,
            detect::gpu_label(&card.vendor, &card.device),
            t.lbl_driver,
            card.driver.as_deref().unwrap_or(t.lbl_no_driver),
            t.lbl_boot_vga,
            if card.boot_vga { t.lbl_yes } else { t.lbl_no }
        );
        if let Some(bp) = &card.by_path {
            println!("    {}: {}", t.lbl_path, bp);
        }
        if let Some(node) = &card.node {
            println!("    {}: {}", t.lbl_node, node);
        }
        if card.display_capable() {
            println!(
                "    {} {}",
                t.monitor_connected,
                card.connected_outputs().join(", ")
            );
        } else {
            println!("    {}", t.monitor_none);
            for c in &card.connectors {
                println!("      {}: {}", c.name, c.status);
            }
        }
    }
    println!();

    let unbound: Vec<&detect::PciDisplay> = pci.iter().filter(|d| !d.driver_bound).collect();
    if !unbound.is_empty() {
        println!("{}", style.bold(&t.unbound_heading));
        for d in &unbound {
            println!(
                "  {} [{}] {}={} {}={}",
                d.pci_addr,
                detect::gpu_label(&d.vendor, &d.device),
                t.lbl_driver,
                t.lbl_no_driver,
                t.lbl_boot_vga,
                if d.boot_vga { t.lbl_yes } else { t.lbl_no }
            );
        }
        println!();
    }

    println!("{}", t.vram_unknown);
    println!();
    println!("{}", style.bold(t.next_steps));
    let command = invocation(t);

    for dev in unbound {
        let Some(driver) = driver_for(&dev.vendor) else {
            println!("  {} — {}", dev.pci_addr, t.enable_load_manually);
            continue;
        };
        println!("  {} — {} ({})", t.help_enable, dev.pci_addr, driver);
        println!("    {command} enable {} --dry-run", dev.pci_addr);
        if driver == "nouveau" && detect::nvidia_proprietary_loaded() {
            println!("    {}", style.yellow(t.enable_warn));
        }
        println!("    {command} enable {}", dev.pci_addr);
        println!("    {command} status");
        if default.is_some() {
            println!("    {}", t.after_activation);
            println!("    {command} use {} --dry-run", dev.pci_addr);
            println!("    {command} use {}", dev.pci_addr);
        }
    }

    let displays: Vec<_> = cards.into_iter().filter(|card| card.display_capable()).collect();
    for card in &displays {
        if default.as_deref() != Some(&card.pci_addr) {
            println!("  {} — {}", t.help_setup, card.name);
            println!("    {command} setup {} --dry-run", card.pci_addr);
            println!("    {command} setup {}", card.pci_addr);
        }
    }
    if default.is_some() && displays.len() >= 2 {
        let target = pick_target(t, &displays, kwin_env.as_deref()).ok();
        if target.is_some_and(|card| card.node.is_some()) {
            println!("  {}", t.help_switch);
            println!("    {command} switch --dry-run");
            println!("    {command} switch");
        } else if target.is_none() {
            println!("  {}", t.err_ambiguous);
        }
        for card in &displays {
            if card.node.is_none() || kwin_env.as_deref().is_some_and(|path| card.matches_path(path)) {
                continue;
            }
            println!("  {} — {}", t.help_use, card.name);
            println!("    {command} use {} --dry-run", card.name);
            println!("    {command} use {}", card.name);
        }
    }
    if default.is_some() && (displays.len() >= 2 || pci.iter().any(|d| !d.driver_bound)) {
        println!("  {}", t.switch_notice);
    }
    if pci.iter().any(|d| d.vendor == "0x10de" && d.driver_bound) && detect::nvidia_proprietary_loaded() {
        println!("  {}", t.check_vram);
        println!("    nvidia-smi");
    }
    println!("  {command} --help");
    Ok(())
}

fn driver_for(vendor: &str) -> Option<&'static str> {
    match vendor {
        "0x1002" => Some("amdgpu"),
        "0x10de" => Some("nouveau"),
        "0x8086" => Some("i915"),
        _ => None,
    }
}

pub fn enable(t: &T, style: &Style, target: Option<&str>, dry_run: bool) -> Result<(), String> {
    let pci = detect::detect_pci_displays();
    let unbound: Vec<&detect::PciDisplay> = pci.iter().filter(|d| !d.driver_bound).collect();

    if unbound.is_empty() && target.is_none() {
        println!("{}", t.enable_no_unbound);
        return Ok(());
    }

    let dev: &detect::PciDisplay = match target {
        Some(tgt) => unbound
            .iter()
            .find(|d| d.pci_addr == tgt)
            .copied()
            .ok_or_else(|| tf!(t.err_no_device_match, tgt))?,
        None => {
            if unbound.len() > 1 {
                println!("{}", t.enable_multiple);
                for d in &unbound {
                    println!(
                        "  {} [{}]",
                        d.pci_addr,
                        detect::gpu_label(&d.vendor, &d.device)
                    );
                }
                return Err(t.enable_pick.to_string());
            }
            unbound[0]
        }
    };

    println!(
        "{} {} [{}]",
        style.bold(&t.enable_start),
        dev.pci_addr,
        detect::gpu_label(&dev.vendor, &dev.device)
    );

    let driver = match driver_for(&dev.vendor) {
        Some(driver) => driver,
        None => {
            println!("{}", style.red(&tf!(t.enable_unknown_vendor, dev.vendor, dev.pci_addr)));
            return Err(t.enable_load_manually.into());
        }
    };

    if driver == "nouveau" && detect::nvidia_proprietary_loaded() {
        println!("{}", style.yellow(&t.enable_warn));
        if !dry_run && !confirm(t, t.confirm_nouveau) {
            return Err(t.aborted.into());
        }
    }

    if dry_run {
        println!();
        println!("{}", style.bold(&t.steps_heading));
        println!("  1. pkexec /usr/sbin/modprobe {}", driver);
        println!(
            "  2. {} -> /sys/bus/pci/drivers/{}/bind",
            dev.pci_addr, driver
        );
        println!("  3. /sys/class/drm");
        println!("  {} enable {}", invocation(t), dev.pci_addr);
        return Ok(());
    }

    let modprobe_args = vec![driver.to_string()];
    if pkexec_cmd(t, "/usr/sbin/modprobe", &modprobe_args).is_err() {
        return Err(tf!(t.enable_failed, driver, driver));
    }

    let dev_dir = Path::new("/sys/bus/pci/devices").join(&dev.pci_addr);
    if dev_dir.join("driver").symlink_metadata().is_err() {
        let bind_path = Path::new("/sys/bus/pci/drivers")
            .join(driver)
            .join("bind");
        if bind_path.exists() {
            if pkexec_write_file(t, &bind_path, &format!("{}\n", dev.pci_addr)).is_err() {
                return Err(t.enable_bind_failed.into());
            }
        } else {
            return Err(tf!(t.enable_no_bind, driver));
        }
    }

    let cards = detect::detect_cards();
    match cards.iter().find(|c| c.pci_addr == dev.pci_addr) {
        Some(c) if c.node.is_some() => {
            let drv = c.driver.as_deref().unwrap_or("?").to_string();
            println!(
                "{}",
                style.green(&tf!(t.enable_success, c.pci_addr, c.name, drv))
            );
            if c.display_capable() {
                println!("{}", t.enable_has_outputs);
                if state::configured_default().is_some() {
                    println!("  {} use {} --dry-run", invocation(t), c.pci_addr);
                } else {
                    println!("  {} setup {} --dry-run", invocation(t), c.pci_addr);
                }
            } else {
                println!("{}", t.enable_no_outputs);
            }
        }
        _ => {
            println!("{}", tf!(t.enable_no_card, dev.pci_addr));
            return Err(t.enable_no_card_later.into());
        }
    }

    Ok(())
}

pub fn switch(t: &T, style: &Style, yes: bool, dry_run: bool) -> Result<(), String> {
    let cards = detect::detect_cards();
    let display_capable: Vec<_> = cards.into_iter().filter(|c| c.display_capable()).collect();
    let count = display_capable.len();
    if count != 2 {
        return Err(tf!(t.switch_need_two, count));
    }

    let active = detect::kwin_drm_devices();
    let target = pick_target(t, &display_capable, active.as_deref())?;

    do_switch(t, style, target, dry_run, yes)
}

pub fn use_card(t: &T, style: &Style, card_arg: &str, yes: bool, dry_run: bool) -> Result<(), String> {
    let cards = detect::detect_cards();
    let card = cards.iter().find(|c| {
        c.name == card_arg
            || c.pci_addr == card_arg
            || c.by_path.as_deref() == Some(card_arg)
            || c.node.as_deref() == Some(card_arg)
    });
    let card = match card {
        Some(c) => c,
        None => return Err(tf!(t.use_no_match, card_arg)),
    };

    do_switch(t, style, card, dry_run, yes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::i18n::Lang;

    pub(crate) fn card(index: u8) -> detect::Card {
        detect::Card {
            name: format!("card{index}"),
            pci_addr: format!("0000:0{index}:00.0"),
            driver: None,
            vendor: String::new(),
            device: String::new(),
            by_path: Some(format!("/dev/dri/by-path/pci-0000:0{index}:00.0-card")),
            node: Some(format!("/dev/dri/card{index}")),
            boot_vga: false,
            connectors: vec![detect::Connector {
                name: "DP-1".into(),
                status: "connected".into(),
            }],
        }
    }

    #[test]
    fn final_confirmation_is_required_even_with_yes() {
        let t = T::new(Lang::De);
        for yes in [false, true] {
            let mut prompts = Vec::new();
            assert!(!confirm_switch(&t, yes, |prompt| {
                prompts.push(prompt.to_owned());
                prompt != t.confirm_ready
            }));
            assert_eq!(prompts.last().unwrap(), t.confirm_ready);
            assert_eq!(prompts.len(), if yes { 1 } else { 2 });
        }
        assert!(!confirm_switch(&t, false, |_| false));
        assert!(confirm_switch(&t, true, |_| true));
    }

    #[test]
    fn selects_opposite_card_by_node_or_alias() {
        let t = T::new(Lang::En);
        let cards = [card(0), card(1)];
        assert_eq!(pick_target(&t, &cards, cards[0].node.as_deref()).unwrap().name, "card1");
        assert_eq!(pick_target(&t, &cards, cards[1].by_path.as_deref()).unwrap().name, "card0");
    }

    #[test]
    fn rejects_uncertain_selection() {
        let t = T::new(Lang::En);
        let cards = [card(0), card(1), card(2)];
        assert!(pick_target(&t, &cards[..2], None).is_err());
        assert!(pick_target(&t, &cards[..2], cards[2].node.as_deref()).is_err());
        assert!(pick_target(&t, &cards, cards[0].node.as_deref()).is_err());
        assert!(pick_target(&t, &cards[..2], Some("/dev/dri/card0:/dev/dri/card1")).is_err());
    }
}
