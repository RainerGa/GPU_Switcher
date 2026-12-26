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

fn config_dir() -> io::Result<PathBuf> {
    Ok(std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or(home()?.join(".config")))
}

fn hook_path() -> io::Result<PathBuf> {
    Ok(config_dir()?.join("plasma-workspace/env/gpu-switcher.sh"))
}

fn pair_path() -> io::Result<PathBuf> {
    Ok(config_dir()?.join("gpu-switcher/pair"))
}

pub fn saved_partner(default: &str) -> io::Result<Option<String>> {
    let data = match fs::read_to_string(pair_path()?) {
        Ok(data) => data,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    parse_partner(&data, default)
}

fn valid_pci(address: &str) -> bool {
    address.len() == 12 && address.bytes().enumerate().all(|(i, b)| match i {
        4 | 7 => b == b':',
        10 => b == b'.',
        11 => matches!(b, b'0'..=b'7'),
        _ => b.is_ascii_hexdigit(),
    })
}

fn parse_partner(data: &str, default: &str) -> io::Result<Option<String>> {
    let mut fields = data.split_whitespace();
    match (fields.next(), fields.next(), fields.next()) {
        (Some(a), Some(b), None) if a != b && valid_pci(a) && valid_pci(b) => {
            if a == default {
                Ok(Some(b.to_owned()))
            } else if b == default {
                Ok(Some(a.to_owned()))
            } else {
                Ok(None)
            }
        }
        _ => Err(io::Error::from(io::ErrorKind::InvalidData)),
    }
}

pub fn save_pair(default: &str, partner: &str) -> io::Result<()> {
    write_atomic(pair_path()?, &format!("{default} {partner}\n"))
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

fn selection<'a>(content: &'a str, boot: &str) -> Option<(&'a str, Option<&'a str>)> {
    let mut fields = content.split_whitespace();
    let saved_boot = fields.next()?;
    let target = fields.next()?;
    let source = fields.next();
    (saved_boot == boot && valid_pci(target) && fields.next().is_none())
        .then_some((target, source))
}

fn selected_for_boot<'a>(content: &'a str, boot: &str) -> Option<&'a str> {
    Some(selection(content, boot)?.0)
}

pub fn output_pair() -> Option<(String, String)> {
    let content = fs::read_to_string(state_path().ok()?).ok()?;
    let (target, source) = selection(&content, &boot_id().ok()?)?;
    let default = configured_default()?;
    let old = match source {
        Some(pci) if valid_pci(pci) && pci != target => pci.to_owned(),
        Some(_) => return None, // Explicitly unknown source. Never guess.
        None => {
            // Older versions only saved the target. Require a matching saved pair.
            let partner = saved_partner(&default).ok()??;
            if target == default { partner } else if target == partner { default } else { return None }
        }
    };
    Some((target.to_owned(), old))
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

pub fn write_active(pci: &str, previous: Option<&str>) -> io::Result<()> {
    let default = configured_default().ok_or(io::ErrorKind::InvalidData)?;
    let hook = hook_path()?;
    let content = fs::read_to_string(&hook)?;
    if content == legacy_script(&default) || content == audio_script(&default) {
        write_atomic(hook, &script(&default))?;
    } else if content != script(&default) {
        return Err(io::ErrorKind::InvalidData.into());
    }
    write_atomic(state_path()?, &format!("{} {pci} {}\n", boot_id()?, previous.unwrap_or("-")))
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
    audio_script(default).replace("else\n", concat!(
        "    \"$HOME/.local/bin/gpu-switcher\" login-outputs \"$gpu_switcher_node\" ",
        "</dev/null >/dev/null 2>&1 &\nelse\n"
    ))
}

fn audio_script(default: &str) -> String {
    legacy_script(default).replace("else\n", concat!(
        "    \"$HOME/.local/bin/gpu-switcher\" login-audio \"$gpu_switcher_node\" ",
        "</dev/null >/dev/null 2>&1 &\nelse\n"
    ))
}

fn legacy_script(default: &str) -> String {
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
    (valid_pci(pci) && (script(pci) == content || audio_script(pci) == content
        || legacy_script(pci) == content)).then(|| pci.to_owned())
}

pub fn setup(t: &T, pci: &str, dry_run: bool) -> Result<(), String> {
    let cards = crate::detect::detect_cards();
    let card = cards.iter().find(|c| c.pci_addr == pci && c.display_capable())
        .ok_or_else(|| tf!(t.use_no_match, pci))?;
    if !valid_pci(pci) {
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
    fn saved_pair_follows_the_configured_default() {
        let pair = "0000:09:00.0 0000:04:00.0\n";
        assert_eq!(parse_partner(pair, "0000:09:00.0").unwrap().as_deref(), Some("0000:04:00.0"));
        assert_eq!(parse_partner(pair, "0000:04:00.0").unwrap().as_deref(), Some("0000:09:00.0"));
        assert_eq!(parse_partner(pair, "0000:03:00.0").unwrap(), None);
    }

    #[test]
    fn rejects_invalid_saved_pairs() {
        for pair in [
            "", "0000:09:00.0", "0000:09:00.0 card1",
            "0000:09:00.0 0000:09:00.0", "0000:09:00.0 0000:04:00.0 extra",
        ] {
            assert!(parse_partner(pair, "0000:09:00.0").is_err());
        }
    }

    #[test]
    fn selection_retains_both_addresses_only_for_this_boot() {
        let saved = "a 0000:09:00.0 0000:04:00.0\n";
        assert_eq!(selection(saved, "a"), Some(("0000:09:00.0", Some("0000:04:00.0"))));
        assert_eq!(selection(saved, "b"), None);
        assert_eq!(selection("a 0000:09:00.0", "a"), Some(("0000:09:00.0", None)));
        assert_eq!(selection("a 0000:09:00.0 -", "a"), Some(("0000:09:00.0", Some("-"))));
        assert_eq!(selection("a 0000:09:00.0 - extra", "a"), None);
    }

    #[test]
    fn hook_runs_audio_and_outputs_in_background_only_on_success() {
        let hook = script("0000:09:00.0");
        let (success, fallback) = hook.split_once("else\n").unwrap();
        for action in ["login-audio", "login-outputs"] {
            assert_eq!(success.lines().filter(|s| s.contains(action) && s.ends_with(" &")).count(), 1);
            assert!(!fallback.contains(action));
        }
        assert!(fallback.contains("unset KWIN_DRM_DEVICES"));
    }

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
