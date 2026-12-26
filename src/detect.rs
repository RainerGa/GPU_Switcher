use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Connector {
    pub name: String,
    pub status: String,
    pub enabled: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct Card {
    pub name: String,
    pub pci_addr: String,
    pub driver: Option<String>,
    pub vendor: String,
    pub device: String,
    pub by_path: Option<String>,
    pub node: Option<String>,
    pub boot_vga: bool,
    pub connectors: Vec<Connector>,
}

impl Card {
    pub fn display_capable(&self) -> bool {
        self.connectors.iter().any(|c| c.status == "connected")
    }

    pub fn connected_outputs(&self) -> Vec<String> {
        self.connectors
            .iter()
            .filter(|c| c.status == "connected")
            .map(|c| c.name.clone())
            .collect()
    }

    pub fn matches_path(&self, path: &str) -> bool {
        self.node.as_deref() == Some(path) || self.by_path.as_deref() == Some(path)
    }
}

#[derive(Debug, Clone)]
pub struct PciDisplay {
    pub pci_addr: String,
    pub vendor: String,
    pub device: String,
    pub driver_bound: bool,
    pub boot_vga: bool,
}

#[derive(Debug, Clone)]
pub struct AudioSink {
    pub name: String,
    pub pci_addr: Option<String>,
    pub is_default: bool,
}

pub fn vendor_name(v: &str) -> &'static str {
    match v {
        "0x10de" => "NVIDIA",
        "0x1002" => "AMD",
        "0x8086" => "Intel",
        _ => "Unknown",
    }
}

fn gpu_model_name_from(content: &str, vendor: &str, device: &str) -> Option<String> {
    let vendor = vendor
        .strip_prefix("0x")
        .unwrap_or(vendor)
        .to_ascii_lowercase();
    let device = device
        .strip_prefix("0x")
        .unwrap_or(device)
        .to_ascii_lowercase();
    let mut in_vendor = false;

    for line in content.lines() {
        if line.starts_with('\t') {
            if !in_vendor {
                continue;
            }
            let entry = line.trim_start();
            let Some((id, name)) = entry.split_once("  ") else {
                continue;
            };
            if id.eq_ignore_ascii_case(&device) {
                let name = name.trim();
                if let Some(start) = name.find('[') {
                    if let Some(end) = name[start + 1..].find(']') {
                        return Some(name[start + 1..start + 1 + end].to_string());
                    }
                }
                return Some(name.to_string());
            }
        } else if !line.is_empty() && !line.starts_with('#') {
            let Some((id, _)) = line.split_once("  ") else {
                continue;
            };
            in_vendor = id.eq_ignore_ascii_case(&vendor);
        }
    }
    None
}

pub fn gpu_model_name(vendor: &str, device: &str) -> Option<String> {
    let paths = [
        "/usr/share/hwdata/pci.ids",
        "/usr/share/misc/pci.ids",
        "/usr/share/pci.ids",
    ];
    for path in paths {
        if let Ok(content) = fs::read_to_string(path) {
            if let Some(name) = gpu_model_name_from(&content, vendor, device) {
                return Some(name);
            }
        }
    }
    None
}

pub fn gpu_label(vendor: &str, device: &str) -> String {
    match gpu_model_name(vendor, device) {
        Some(model) => format!("{} {}", vendor_name(vendor), model),
        None => format!("{}:{}", vendor_name(vendor), device),
    }
}

fn read_trim(path: &Path) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{extract_pci_from_sink_name, gpu_label, gpu_model_name_from};

    #[test]
    fn matches_gpu_to_its_hdmi_output_in_both_directions() {
        let sinks = ["0000_09_00.1", "0000_04_00.1", "0000_0b_00.4"].map(|slot| {
            let name = format!("alsa_output.pci-{slot}.hdmi-stereo");
            super::AudioSink {
                pci_addr: extract_pci_from_sink_name(&name),
                name,
                is_default: slot == "0000_09_00.1",
            }
        });
        for (index, pci) in ["0000:09:00.0", "0000:04:00.0"].iter().enumerate() {
            let selected = super::select_audio_sink(pci, sinks.to_vec()).unwrap();
            assert_eq!(selected.name, sinks[index].name);
        }
        assert!(super::select_audio_sink("0000:06:00.0", sinks.to_vec()).is_none());
    }

    #[test]
    fn extracts_pci_from_sink_name() {
        assert_eq!(
            extract_pci_from_sink_name("alsa_output.pci-0000_09_00.1.hdmi-stereo"),
            Some("0000:09:00".to_string())
        );
        assert_eq!(
            extract_pci_from_sink_name("alsa_output.pci-0000_04_00.0.hdmi-stereo-extra1"),
            Some("0000:04:00".to_string())
        );
        assert_eq!(
            extract_pci_from_sink_name("alsa_output.pci-0000_06_00.1.hdmi-stereo"),
            Some("0000:06:00".to_string())
        );
        assert_eq!(extract_pci_from_sink_name("alsa_output.analog-stereo"), None);
        assert_eq!(extract_pci_from_sink_name(""), None);
    }

    #[test]
    fn extracts_readable_gpu_model() {
        let pci_ids = "\
10de  NVIDIA Corporation
\t11c6  GK106 [GeForce GTX 650 Ti]
\t2805  AD104 [GeForce RTX 4060]
1002  Advanced Micro Devices, Inc.
\t73bf  Navi 21 [Radeon RX 6800 XT]
";
        assert_eq!(
            gpu_model_name_from(pci_ids, "0x10de", "0x11c6").as_deref(),
            Some("GeForce GTX 650 Ti")
        );
        assert_eq!(
            gpu_model_name_from(pci_ids, "0x10de", "0x2805").as_deref(),
            Some("GeForce RTX 4060")
        );
        assert_eq!(gpu_model_name_from(pci_ids, "0x10de", "0xffff"), None);
    }

    #[test]
    fn falls_back_to_pci_id() {
        assert_eq!(gpu_label("0xdead", "0xbeef"), "Unknown:0xbeef");
    }
}

fn canonical_basename(path: &Path) -> Option<String> {
    fs::canonicalize(path)
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
}

pub fn detect_cards() -> Vec<Card> {
    let mut cards = Vec::new();
    let drm_root = Path::new("/sys/class/drm");
    let entries = match fs::read_dir(drm_root) {
        Ok(e) => e,
        Err(_) => return cards,
    };

    let mut card_names: Vec<String> = Vec::new();
    let mut conn_map: Vec<(String, String)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("card") {
            continue;
        }
        if name.contains('-') {
            let card = name.split('-').next().unwrap_or("").to_string();
            conn_map.push((card, name));
        } else {
            card_names.push(name);
        }
    }
    card_names.sort();

    for name in card_names {
        let card_dir = drm_root.join(&name);
        let pci_addr =
            canonical_basename(&card_dir.join("device")).unwrap_or_else(|| "unknown".to_string());
        let driver = canonical_basename(&card_dir.join("device").join("driver"));
        let vendor =
            read_trim(&card_dir.join("device").join("vendor")).unwrap_or_else(|| "0x0000".to_string());
        let device =
            read_trim(&card_dir.join("device").join("device")).unwrap_or_else(|| "0x0000".to_string());
        let boot_vga = read_trim(&card_dir.join("device").join("boot_vga"))
            .map(|v| v == "1")
            .unwrap_or(false);

        let by_path = {
            let bp_name = format!("pci-{}-card", pci_addr);
            let bp_path = Path::new("/dev/dri/by-path").join(&bp_name);
            if bp_path.exists() {
                Some(format!("/dev/dri/by-path/{}", bp_name))
            } else {
                None
            }
        };
        let node = {
            let n = Path::new("/dev/dri").join(&name);
            if n.exists() {
                Some(format!("/dev/dri/{}", name))
            } else {
                None
            }
        };

        let mut connectors = Vec::new();
        let prefix = format!("{}-", name);
        for (card, conn_dir) in &conn_map {
            if card == &name {
                let conn_name = conn_dir[prefix.len()..].to_string();
                let status = read_trim(&drm_root.join(conn_dir).join("status"))
                    .unwrap_or_else(|| "unknown".to_string());
                let enabled = match read_trim(&drm_root.join(conn_dir).join("enabled")).as_deref() {
                    Some("enabled") => Some(true),
                    Some("disabled") => Some(false),
                    _ => None,
                };
                connectors.push(Connector { name: conn_name, status, enabled });
            }
        }
        connectors.sort_by(|a, b| a.name.cmp(&b.name));

        cards.push(Card {
            name,
            pci_addr,
            driver,
            vendor,
            device,
            by_path,
            node,
            boot_vga,
            connectors,
        });
    }

    cards
}

pub fn detect_pci_displays() -> Vec<PciDisplay> {
    let mut out = Vec::new();
    let pci_root = Path::new("/sys/bus/pci/devices");
    let entries = match fs::read_dir(pci_root) {
        Ok(e) => e,
        Err(_) => return out,
    };

    for entry in entries.flatten() {
        let addr = entry.file_name().to_string_lossy().to_string();
        let dev_dir = pci_root.join(&addr);
        let class = match read_trim(&dev_dir.join("class")) {
            Some(c) => c,
            None => continue,
        };
        if !class.starts_with("0x03") {
            continue;
        }
        let vendor = read_trim(&dev_dir.join("vendor")).unwrap_or_default();
        let device = read_trim(&dev_dir.join("device")).unwrap_or_default();
        let driver_bound = dev_dir.join("driver").symlink_metadata().is_ok();
        let boot_vga = read_trim(&dev_dir.join("boot_vga"))
            .map(|v| v == "1")
            .unwrap_or(false);
        out.push(PciDisplay {
            pci_addr: addr,
            vendor,
            device,
            driver_bound,
            boot_vga,
        });
    }

    out.sort_by(|a, b| a.pci_addr.cmp(&b.pci_addr));
    out
}

pub fn nvidia_module_loaded() -> bool {
    if let Ok(content) = fs::read_to_string("/proc/modules") {
        for line in content.lines() {
            if line.starts_with("nvidia ") {
                return true;
            }
        }
    }
    false
}

fn extract_pci_from_sink_name(name: &str) -> Option<String> {
    let marker = "pci-";
    let start = name.find(marker)? + marker.len();
    let rest = &name[start..];
    let end = rest.find('.')?;
    let addr = &rest[..end];
    // "0000_09_00.1" → "0000:09:00.1"
    let normalized = addr.replace('_', ":");
    // Only the domain:bus:device part (without the function suffix after the dot)
    let parts: Vec<&str> = normalized.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    Some(format!("{}:{}:{}", parts[0], parts[1], parts[2]))
}

pub fn audio_sinks() -> Vec<AudioSink> {
    let output = match std::process::Command::new("pactl")
        .args(["list", "short", "sinks"])
        .output()
    {
        Ok(o) => o,
        Err(_) => return Vec::new(),
    };
    if !output.status.success() {
        return Vec::new();
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let default_sink = default_audio_sink();
    let mut sinks = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(5, '\t');
        let _index = parts.next().unwrap_or("");
        let name = parts.next().unwrap_or("").to_string();
        if name.is_empty() {
            continue;
        }
        let pci_addr = extract_pci_from_sink_name(&name);
        let is_default = default_sink.as_ref().is_some_and(|sink| sink.name == name);
        sinks.push(AudioSink {
            name,
            pci_addr,
            is_default,
        });
    }
    sinks
}

pub fn default_audio_sink() -> Option<AudioSink> {
    let output = std::process::Command::new("pactl")
        .args(["get-default-sink"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let name = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if name.is_empty() {
        return None;
    }
    let pci_addr = extract_pci_from_sink_name(&name);
    Some(AudioSink {
        name,
        pci_addr,
        is_default: true,
    })
}

pub fn find_audio_sink_for_card(pci: &str) -> Option<AudioSink> {
    select_audio_sink(pci, audio_sinks())
}

fn select_audio_sink(pci: &str, sinks: Vec<AudioSink>) -> Option<AudioSink> {
    let (device, _) = pci.split_once('.')?;
    sinks.into_iter()
        .filter(|sink| sink.pci_addr.as_deref() == Some(device))
        .max_by_key(|sink| sink.is_default)
}

pub fn kwin_drm_devices() -> Option<String> {
    let proc_root = Path::new("/proc");
    let entries = match fs::read_dir(proc_root) {
        Ok(e) => e,
        Err(_) => return None,
    };

    let session = std::env::var("XDG_SESSION_ID").ok()?;
    let mut selected = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.chars().all(|c| c.is_ascii_digit()) || name.is_empty() {
            continue;
        }
        let pid_dir = proc_root.join(&name);
        let comm = match read_trim(&pid_dir.join("comm")) {
            Some(c) => c,
            None => continue,
        };
        if comm != "kwin_wayland" {
            continue;
        }
        if let Ok(env) = fs::read(pid_dir.join("environ")) {
            let mut vars = env.split(|b| *b == 0);
            if !vars.any(|var| var.strip_prefix(b"XDG_SESSION_ID=") == Some(session.as_bytes())) {
                continue;
            }
            for var in env.split(|b| *b == 0) {
                if let Some(val) = var.strip_prefix(b"KWIN_DRM_DEVICES=") {
                    if selected.is_some() {
                        return None;
                    }
                    selected = Some(String::from_utf8_lossy(val).to_string());
                }
            }
        }
    }
    selected
}
