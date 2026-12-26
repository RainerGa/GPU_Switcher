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

fn pkexec_with_input(t: &T, args: &[&str], content: &str) -> Result<(), String> {
    let mut child = Command::new("/usr/bin/pkexec")
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| tf!(t.err_cmd_start, "pkexec", e))?;
    let written = child.stdin.take().unwrap().write_all(content.as_bytes());
    let status = child.wait().map_err(|e| e.to_string())?;
    if !status.success() {
        let command = args.join(" ");
        return Err(tf!(t.err_cmd_exit, "pkexec", command, status));
    }
    written.map_err(|e| e.to_string())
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

fn print_after(t: &T, style: &Style, current: Option<&detect::Card>, target: &detect::Card, login: Option<&str>) {
    println!();
    println!("{}", style.bold(&t.after_heading));
    println!("  {}", t.after_screen);
    println!("  {}", style.yellow(&t.after_monitor));
    if let Some(node) = login {
        println!("     {}: {node}", t.login_setting);
    }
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

fn display_node<'a>(t: &T, card: &'a detect::Card) -> Result<&'a str, String> {
    use std::os::unix::fs::FileTypeExt;
    if !card.display_capable() {
        return Err(tf!(t.use_warn_no_monitor, card.name));
    }
    card.node.as_deref()
        .filter(|node| Path::new(node).metadata().is_ok_and(|m| m.file_type().is_char_device()))
        .ok_or_else(|| t.err_node.to_owned())
}

pub fn login_audio(t: &T, style: &Style, node: &str) -> Result<(), String> {
    let card = find_card(t, node)?;
    // Plasma can source the environment hook before PipeWire exposes the HDMI sink.
    for attempt in 0..30 {
        match switch_audio_output(t, style, &card.pci_addr) {
            Ok(()) => return Ok(()),
            Err(error) if attempt == 29 => return Err(tf!(t.audio_switch_failed, error)),
            Err(_) => std::thread::sleep(std::time::Duration::from_secs(1)),
        }
    }
    unreachable!()
}

fn switch_audio_output(t: &T, style: &Style, target_pci: &str) -> Result<(), String> {
    let sink = detect::find_audio_sink_for_card(target_pci)
        .ok_or_else(|| format!("{target_pci} (pactl)"))?;
    if !sink.is_default {
        run_cmd(t, "pactl", &["set-default-sink".into(), sink.name.clone()])?;
        if !detect::default_audio_sink().is_some_and(|current| current.name == sink.name) {
            return Err(sink.name);
        }
    }
    println!("{}", style.green(&t.audio_switched));
    Ok(())
}

fn do_switch(
    t: &T,
    style: &Style,
    card: &detect::Card,
    dry_run: bool,
    yes: bool,
    pair: Option<(&str, &str)>,
) -> Result<(), String> {
    let active = crate::outputs::desktop_node();
    let current = match active {
        Some(a) => detect::detect_cards()
            .iter()
            .find(|c| c.matches_path(&a))
            .cloned(),
        None => None,
    };

    let value = display_node(t, card)?;

    if state::configured_default().is_none() {
        return Err(t.err_setup.into());
    }
    let login = if plasma_login_available() { login_override(t)? } else { None };
    if let Some(node) = &login {
        let greeter = find_card(t, node)?;
        display_node(t, &greeter)?;
    }
    ui::panel(t, style, current.as_ref(), card);
    print_steps(t, style, value);
    let previous = current.as_ref().filter(|old| old.pci_addr != card.pci_addr);
    if let Some(old) = previous {
        println!("  3. {} [{}]", t.step_outputs, old.pci_addr);
    } else {
        println!("  3. {}", t.outputs_skip);
    }
    print_after(t, style, current.as_ref(), card, login.as_deref());

    if dry_run {
        let command = invocation(t);
        let action = if pair.is_some() { "auto" } else { "use" };
        println!("  {command} {action} {}", card.pci_addr);
        return Ok(());
    }

    if session_id().is_none() {
        return Err(t.err_session.into());
    }
    if !confirm_switch(t, yes, |prompt| confirm(t, prompt)) {
        return Err(t.aborted.into());
    }

    if let Some((default, partner)) = pair {
        let target = find_card(t, &card.pci_addr)?;
        if state::configured_default().as_deref() != Some(default)
            || display_node(t, &target)? != value
        {
            return Err(t.auto_setup_changed.into());
        }
        state::save_pair(default, partner)
            .map_err(|e| format!("{} {e}", t.auto_config_error))?;
    }
    state::write_active(&card.pci_addr, previous.map(|old| old.pci_addr.as_str()))
        .map_err(|e| tf!(t.err_save_selection, e))?;
    if let Err(e) = switch_audio_output(t, style, &card.pci_addr) {
        println!("{}", style.yellow(&tf!(t.audio_switch_failed, e)));
    }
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
    show_status(t, style, true)
}

fn show_status(t: &T, style: &Style, next_steps: bool) -> Result<(), String> {
    let cards = detect::detect_cards();
    let pci = detect::detect_pci_displays();
    let default = state::configured_default();
    let active_state = default.as_deref().and_then(|pci| state::login_device(&cards, pci));
    let kwin_env = crate::outputs::desktop_node();

    println!("{}", style.bold(&t.status_title));
    println!("=======================");
    println!();
    println!("{}", style.bold(&t.sel_heading));
    if plasma_login_available() {
        match login_override(t) {
            Ok(node) => println!("  {}: {}", t.login_setting, node.as_deref().unwrap_or(t.sel_not_set)),
            Err(error) => println!("  {}", style.yellow(&error)),
        }
    }
    if let Some(pci) = &default {
        println!("  {}: {}", t.boot_default, pci);
        match state::saved_partner(pci) {
            Ok(Some(other)) => println!("  {}: {}", t.auto_partner, other),
            Err(error) => println!("  {} {}", t.auto_config_error, error),
            Ok(None) => {}
        }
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
    if let Some(sink) = detect::default_audio_sink() {
        println!("  {}: {}", t.audio_default, sink.name);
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
            for output in card.connectors.iter().filter(|c| c.status == "connected") {
                let enabled = match output.enabled {
                    Some(true) => t.lbl_yes,
                    Some(false) => t.lbl_no,
                    None => "?",
                };
                println!("      {} — {}: {enabled}", output.name, t.output_enabled);
            }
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
    if !next_steps {
        return Ok(());
    }
    println!("{}", style.bold(t.next_steps));
    let command = invocation(t);

    if default.is_some() && pci.len() >= 2 {
        println!("  {}", t.help_auto);
        println!("    {command} auto --dry-run");
        println!("    {command}");
    }

    if plasma_login_available() && cards.iter().any(|c| c.display_capable() && c.node.is_some()) {
        println!("  {}", t.login_hint);
        for card in cards.iter().filter(|c| c.display_capable() && c.node.is_some()) {
            println!("    {command} plasma-login {} --dry-run", card.pci_addr);
        }
    }

    for dev in unbound {
        let Some(driver) = driver_for(&dev.vendor) else {
            println!("  {} — {}", dev.pci_addr, t.enable_load_manually);
            continue;
        };
        println!("  {} — {} ({})", t.help_enable, dev.pci_addr, driver);
        println!("    {command} enable {} --dry-run", dev.pci_addr);
        if driver == "nouveau" && detect::nvidia_module_loaded() {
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
    if pci.iter().any(|d| d.vendor == "0x10de" && d.driver_bound) && detect::nvidia_module_loaded() {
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

    activate(t, style, dev, dry_run)?;
    if dry_run {
        println!("  {} enable {}", invocation(t), dev.pci_addr);
    } else if let Ok(card) = find_card(t, &dev.pci_addr) {
        if card.display_capable() {
            let action = if state::configured_default().is_some() { "use" } else { "setup" };
            println!("  {} {action} {} --dry-run", invocation(t), dev.pci_addr);
        }
    }
    Ok(())
}

fn activate(t: &T, style: &Style, dev: &detect::PciDisplay, dry_run: bool) -> Result<(), String> {
    println!(
        "{} {} [{}]",
        style.bold(if dry_run { t.enable_preview } else { t.enable_start }),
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

    if driver == "nouveau" && detect::nvidia_module_loaded() {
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
        return Ok(());
    }

    let modprobe_args = vec![driver.to_string()];
    if pkexec_cmd(t, "/usr/sbin/modprobe", &modprobe_args).is_err() {
        return Err(tf!(t.enable_failed, driver));
    }

    let dev_dir = Path::new("/sys/bus/pci/devices").join(&dev.pci_addr);
    if dev_dir.join("driver").symlink_metadata().is_err() {
        let bind_path = Path::new("/sys/bus/pci/drivers")
            .join(driver)
            .join("bind");
        if bind_path.exists() {
            let args = ["/usr/bin/tee", bind_path.to_str().ok_or(t.enable_bind_failed)?];
            if pkexec_with_input(t, &args, &format!("{}\n", dev.pci_addr)).is_err() {
                return Err(t.enable_bind_failed.into());
            }
        } else {
            return Err(tf!(t.enable_no_bind, driver));
        }
    }

    // DRM nodes and connectors can appear after modprobe returns.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    let card = loop {
        let detected = find_card(t, &dev.pci_addr).ok().filter(|c| c.node.is_some());
        if detected.as_ref().is_some_and(detect::Card::display_capable)
            || std::time::Instant::now() >= deadline
        {
            break detected;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    let Some(card) = card else {
        println!("{}", tf!(t.enable_no_card, dev.pci_addr));
        return Err(t.enable_no_card_later.into());
    };
    let driver = card.driver.as_deref().unwrap_or("?");
    println!("{}", style.green(&tf!(t.enable_success, card.pci_addr, card.name, driver)));
    println!("{}", if card.display_capable() { t.enable_has_outputs } else { t.enable_no_outputs });
    Ok(())
}

pub fn offer_auto(t: &T) -> bool {
    let Some(default) = state::configured_default() else { return false };
    if !std::io::stdin().is_terminal() {
        return false;
    }
    println!("{}: {default}", t.boot_default);
    match state::saved_partner(&default) {
        Ok(Some(partner)) => println!("{}: {partner}", t.auto_partner),
        Ok(None) => {
            let devices = detect::detect_pci_displays();
            if devices.len() == 2 {
                if let Some(other) = devices.iter().find(|d| d.pci_addr != default) {
                    println!("{}: {} [{}]", t.auto_partner, other.pci_addr,
                        detect::gpu_label(&other.vendor, &other.device));
                }
            }
        }
        Err(e) => {
            eprintln!("{} {e}", t.auto_config_error);
            return false;
        }
    }
    confirm(t, t.auto_prompt)
}

fn auto_target<'a>(
    t: &T,
    default: &'a str,
    partner: &'a str,
    current: Option<&str>,
    requested: Option<&'a str>,
) -> Result<&'a str, String> {
    if let Some(target) = requested {
        if current == Some(target) {
            return Err(t.auto_current.into());
        }
        return Ok(target);
    }
    match current {
        Some(active) if active == default => Ok(partner),
        Some(active) if active == partner => Ok(default),
        _ => Err(t.auto_ambiguous.into()),
    }
}

fn choose_target<'a>(
    t: &T,
    primary: &'a detect::PciDisplay,
    partner: &'a detect::PciDisplay,
    dry_run: bool,
) -> Result<&'a str, String> {
    println!("{}", t.auto_choose);
    for (index, dev) in [primary, partner].iter().enumerate() {
        let model = detect::gpu_label(&dev.vendor, &dev.device);
        println!("  {}. {model} [{}]", index + 1, dev.pci_addr);
        println!("     {} auto {} --dry-run", invocation(t), dev.pci_addr);
    }
    if dry_run || !std::io::stdin().is_terminal() {
        return Err(t.auto_ambiguous.into());
    }
    print!("{} [1/2] ", t.auto_target);
    std::io::stdout().flush().map_err(|e| e.to_string())?;
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).map_err(|e| e.to_string())?;
    match answer.trim() {
        "1" => Ok(&primary.pci_addr),
        "2" => Ok(&partner.pci_addr),
        _ => Err(t.aborted.into()),
    }
}

pub fn auto(
    t: &T,
    style: &Style,
    requested: Option<&str>,
    yes: bool,
    dry_run: bool,
) -> Result<(), String> {
    show_status(t, style, false)?;
    let default = state::configured_default().ok_or(t.err_setup)?;
    let devices = detect::detect_pci_displays();
    let device = |pci: &str| {
        devices.iter().find(|d| d.pci_addr == pci)
            .ok_or_else(|| tf!(t.use_no_match, pci))
    };
    let primary = device(&default)?;
    let partner = match requested {
        Some(pci) if pci != default => device(pci)?,
        _ => match state::saved_partner(&default)
            .map_err(|e| format!("{} {e}", t.auto_config_error))?
        {
            Some(pci) => device(&pci)?,
            None if devices.len() == 2 => devices.iter()
                .find(|d| d.pci_addr != default).ok_or(t.auto_ambiguous)?,
            None => return Err(t.auto_ambiguous.into()),
        },
    };
    let cards = detect::detect_cards();
    let active = crate::outputs::desktop_node();
    let current = match active {
        Some(path) => cards.iter().find(|c| c.matches_path(&path)),
        // Before the second driver loads, only one GPU may have a DRM node.
        None if cards.len() == 1 && (!primary.driver_bound || !partner.driver_bound) => {
            cards.first().filter(|c| c.display_capable() && c.node.is_some())
        }
        None => None,
    };
    let active_pci = current.map(|c| c.pci_addr.as_str());
    let target = match auto_target(t, &default, &partner.pci_addr, active_pci, requested) {
        Ok(target) => target,
        Err(_) if requested.is_none() => {
            choose_target(t, primary, partner, dry_run)?
        }
        Err(error) => return Err(error),
    };
    let dev = device(target)?;
    println!("{}: {} [{}]", t.auto_target, detect::gpu_label(&dev.vendor, &dev.device), target);
    if !dry_run {
        if session_id().is_none() {
            return Err(t.err_session.into());
        }
        if !std::io::stdin().is_terminal() || (!yes && !confirm(t, t.auto_confirm)) {
            return Err(t.aborted.into());
        }
    }
    if !dev.driver_bound {
        activate(t, style, dev, dry_run)?;
        if dry_run {
            println!("{}", t.auto_plan);
            println!("  {} auto {target}", invocation(t));
            return Ok(());
        }
    }
    let card = find_card(t, target)?;
    do_switch(t, style, &card, dry_run, true, Some((&default, &partner.pci_addr)))
}

pub fn switch(t: &T, style: &Style, yes: bool, dry_run: bool) -> Result<(), String> {
    let cards = detect::detect_cards();
    let display_capable: Vec<_> = cards.into_iter().filter(|c| c.display_capable()).collect();
    let count = display_capable.len();
    if count != 2 {
        return Err(tf!(t.switch_need_two, count));
    }

    let active = crate::outputs::desktop_node();
    let target = pick_target(t, &display_capable, active.as_deref())?;

    do_switch(t, style, target, dry_run, yes, None)
}

fn find_card(t: &T, card_arg: &str) -> Result<detect::Card, String> {
    detect::detect_cards().into_iter().find(|c| {
        c.name == card_arg
            || c.pci_addr == card_arg
            || c.by_path.as_deref() == Some(card_arg)
            || c.node.as_deref() == Some(card_arg)
    }).ok_or_else(|| tf!(t.use_no_match, card_arg))
}

pub fn use_card(t: &T, style: &Style, card_arg: &str, yes: bool, dry_run: bool) -> Result<(), String> {
    let card = find_card(t, card_arg)?;
    do_switch(t, style, &card, dry_run, yes, None)
}

const LOGIN_FILE: &str =
    "/run/systemd/user/plasma-login-kwin_wayland.service.d/90-gpu-switcher.conf";
const LOGIN_PREFIX: &str = "[Service]\nEnvironment=KWIN_DRM_DEVICES=";

fn plasma_login_available() -> bool {
    Path::new("/etc/systemd/system/display-manager.service")
        .canonicalize()
        .is_ok_and(|path| path.ends_with("plasmalogin.service"))
        && Path::new("/usr/lib/systemd/user/plasma-login-kwin_wayland.service").is_file()
}

fn valid_node(node: &str) -> bool {
    node.strip_prefix("/dev/dri/card")
        .is_some_and(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit()))
}

fn login_override(t: &T) -> Result<Option<String>, String> {
    let path = Path::new(LOGIN_FILE);
    if path.is_symlink() {
        return Err(t.login_conflict.into());
    }
    let contents = match std::fs::read_to_string(path) {
        Ok(contents) => contents,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(t.login_conflict.into()),
    };
    let node = contents.strip_prefix(LOGIN_PREFIX)
        .and_then(|line| line.strip_suffix('\n'))
        .filter(|node| valid_node(node))
        .ok_or(t.login_conflict)?;
    Ok(Some(node.to_owned()))
}

// Plasma Login starts its own KWin before the user's Plasma environment hook runs.
pub fn plasma_login(t: &T, card_arg: &str, dry_run: bool) -> Result<(), String> {
    if !plasma_login_available() {
        return Err(t.login_unsupported.into());
    }
    let card = find_card(t, card_arg)?;
    let node = display_node(t, &card)?;
    if !valid_node(node) {
        return Err(t.err_node.into());
    }
    let previous = login_override(t)?;
    println!("{}: {} [{}] {}", t.login_setting, node, card.pci_addr, card.connected_outputs().join(", "));
    println!("{}", t.login_scope);
    println!("  {LOGIN_FILE}");
    println!("  KWIN_DRM_DEVICES={node}");
    if previous.as_deref() == Some(node) {
        println!("{}", t.login_saved);
        return Ok(());
    }
    if dry_run {
        println!("  {} plasma-login {}", invocation(t), card.pci_addr);
        return Ok(());
    }
    if !confirm(t, t.login_confirm) {
        return Err(t.aborted.into());
    }
    let current = find_card(t, &card.pci_addr)?;
    if display_node(t, &current)? != node || login_override(t)? != previous {
        return Err(t.login_conflict.into());
    }
    let args = [
        "/usr/bin/systemctl", "--global", "--runtime", "--no-reload", "edit", "--stdin",
        "--drop-in=90-gpu-switcher.conf", "plasma-login-kwin_wayland.service",
    ];
    pkexec_with_input(t, &args, &format!("{LOGIN_PREFIX}{node}\n"))?;
    if login_override(t)?.as_deref() != Some(node) {
        return Err(t.login_conflict.into());
    }
    println!("{}", t.login_saved);
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::i18n::Lang;

    #[test]
    fn auto_switches_in_both_directions_and_rejects_unclear_targets() {
        let t = T::new(Lang::De);
        let primary = "0000:09:00.0";
        let other = "0000:04:00.0";
        let target = |active, requested| auto_target(&t, primary, other, active, requested);
        assert_eq!(target(Some(primary), None).unwrap(), other);
        assert_eq!(target(Some(other), None).unwrap(), primary);
        assert_eq!(target(None, Some(other)).unwrap(), other);
        assert!(target(None, None).is_err());
        assert!(target(Some("0000:02:00.0"), None).is_err());
        assert!(target(Some(other), Some(other)).is_err());
    }

    #[test]
    fn login_override_accepts_only_one_numbered_drm_card() {
        assert!(valid_node("/dev/dri/card12"));
        for value in ["/dev/dri/card", "/dev/dri/renderD128", "/dev/dri/card1:/dev/dri/card0",
                      "/dev/dri/card1\nEnvironment=OTHER=1"] {
            assert!(!valid_node(value));
        }
    }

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
                enabled: Some(true),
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
