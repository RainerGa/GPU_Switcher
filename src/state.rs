use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use crate::detect::Card;
use crate::i18n::T;

fn home() -> io::Result<PathBuf> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME"))
}

fn hook_path() -> io::Result<PathBuf> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or(home()?.join(".config"));
    Ok(config.join("plasma-workspace/env/gpu-switcher.sh"))
}

fn state_path() -> io::Result<PathBuf> {
    Ok(home()?.join(".local/state/gpu-switcher/selection"))
}

fn boot_id() -> io::Result<String> {
    let id = fs::read_to_string("/proc/sys/kernel/random/boot_id")?;
    let id = id.trim();
    if id.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "boot_id"));
    }
    Ok(id.into())
}

fn selected_for_boot<'a>(content: &'a str, boot: &str) -> Option<&'a str> {
    let (saved_boot, pci) = content.trim().split_once(' ')?;
    (saved_boot == boot).then_some(pci)
}

fn override_pci() -> Option<String> {
    let content = fs::read_to_string(state_path().ok()?).ok()?;
    selected_for_boot(&content, &boot_id().ok()?).map(str::to_owned)
}

fn write_atomic(path: PathBuf, data: &str) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&temp)?;
    let result = file.write_all(data.as_bytes()).and_then(|_| fs::rename(&temp, &path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

pub fn write_active(pci: &str) -> io::Result<()> {
    write_atomic(state_path()?, &format!("{} {pci}\n", boot_id()?))
}

fn choose<'a>(cards: &'a [Card], requested: Option<&str>, default: &str) -> Option<&'a Card> {
    let available = |card: &&Card| card.display_capable() && card.node.is_some();
    let find = |pci: &str| cards.iter().filter(available).find(|card| card.pci_addr == pci);
    requested.and_then(find)
        .or_else(|| find(default))
        .or_else(|| cards.iter().filter(available).find(|card| card.boot_vga))
}

pub fn login_device(cards: &[Card], default: &str) -> Option<String> {
    choose(cards, override_pci().as_deref(), default)?.node.clone()
}

fn script(default: &str) -> String {
    format!(r#"# GPU Switcher
if gpu_switcher_node=$("$HOME/.local/bin/gpu-switcher" login-device {default}); then
    export KWIN_DRM_DEVICES="$gpu_switcher_node"
else
    unset KWIN_DRM_DEVICES
fi
unset gpu_switcher_node
"#)
}

pub fn configured_default() -> Option<String> {
    let content = fs::read_to_string(hook_path().ok()?).ok()?;
    let pci = content.split_once(" login-device ")?.1.split_once(')')?.0;
    (script(pci) == content).then(|| pci.to_owned())
}

pub fn setup(t: &T, pci: &str, dry_run: bool) -> Result<(), String> {
    let cards = crate::detect::detect_cards();
    let card = cards.iter().find(|c| c.pci_addr == pci && c.display_capable())
        .ok_or_else(|| tf!(t.use_no_match, pci))?;
    if !pci.bytes().all(|b| b.is_ascii_hexdigit() || matches!(b, b':' | b'.')) {
        return Err(tf!(t.use_no_match, pci));
    }
    let path = hook_path().map_err(|e| e.to_string())?;
    println!("{}: {} [{}]", t.boot_default, card.name, pci);
    println!("{}", path.display());
    if dry_run {
        println!("  {} setup {pci}", crate::ops::invocation(t));
        return Ok(());
    }
    let binary = home().map_err(|e| e.to_string())?.join(".local/bin/gpu-switcher");
    if !binary.is_file() {
        return Err(format!("{}: {}", t.err_install, binary.display()));
    }
    if path.exists() && configured_default().is_none() {
        return Err(format!("{}: {}", t.err_install, path.display()));
    }
    write_atomic(path, &script(pci)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_expires_on_reboot() {
        let saved = "boot-a 0000:04:00.0\n";
        assert_eq!(selected_for_boot(saved, "boot-a"), Some("0000:04:00.0"));
        assert_eq!(selected_for_boot(saved, "boot-b"), None);
        assert_eq!(selected_for_boot("invalid", "boot-a"), None);
    }

    #[test]
    fn resolves_new_card_numbers_and_missing_target() {
        let mut rtx = crate::ops::tests::card(2);
        rtx.pci_addr = "0000:09:00.0".into();
        let mut gtx = crate::ops::tests::card(1);
        gtx.pci_addr = "0000:04:00.0".into();
        let cards = [gtx, rtx];
        let default = "0000:09:00.0";
        let saved = "a 0000:04:00.0";
        assert_eq!(choose(&cards, selected_for_boot(saved, "a"), default).unwrap().name, "card1");
        assert_eq!(choose(&cards, selected_for_boot(saved, "b"), default).unwrap().name, "card2");
        assert_eq!(choose(&cards[1..], selected_for_boot(saved, "a"), default).unwrap().name, "card2");
    }
}
