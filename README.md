# GPU Switcher

[![Linux build](https://github.com/RainerGa/GPU_Switcher/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/RainerGa/GPU_Switcher/actions/workflows/build.yml)
[![GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg)](https://www.rust-lang.org/)

**English** · [Deutsch](README.de.md)

GPU Switcher selects the graphics card for your next **KDE Plasma 6 session on Wayland**. You can switch between two cards and return to your default GPU automatically after a reboot.

## Why GPU Switcher exists

I wanted to keep my most powerful GPU available exclusively for AI workloads whenever I run a large language model locally. The desktop normally shares that GPU's video memory. Moving Plasma to a second card leaves more room for model weights and the context cache while I keep using the desktop.

To use the faster GPU exclusively for AI, select it in your AI application and check that no other processes are using it. GPU Switcher controls the desktop GPU only.

**Example:** You set the RTX 4060 as your default, switch to a GTX 650 Ti and sign in again. Subsequent logins during the same boot keep the GTX. After a reboot, Plasma selects the RTX again if available.

## Requirements

- Linux with KDE Plasma 6, Wayland and systemd-logind
- A connected display and a DRM device node for the target card
- Stable Rust and Cargo to build the program
- Polkit and `/usr/sbin/modprobe` for optional driver activation

## Installation

Run these commands from the project directory as your regular user. The Plasma startup script expects the executable at `~/.local/bin/gpu-switcher`.

```sh
cargo test --locked
cargo build --release --locked
install -Dm755 target/release/gpu-switcher ~/.local/bin/gpu-switcher
```

## Set the default GPU

Use `status` to find your GPU's PCI address and replace the example address below. `--dry-run` previews the script location. The second `setup` command writes the script.

```sh
~/.local/bin/gpu-switcher status
~/.local/bin/gpu-switcher setup 0000:09:00.0 --dry-run
~/.local/bin/gpu-switcher setup 0000:09:00.0
```

## Switch GPUs

> **Save your work.** Confirming a switch ends the current session. Keep a text console available for recovery.

Check the target with `status`. In this example, `card1` is the second GPU. Preview the switch first.

```sh
~/.local/bin/gpu-switcher use card1 --dry-run
~/.local/bin/gpu-switcher use card1
```

Sign in again and change the monitor input if needed. `use` also accepts PCI addresses, DRM device nodes and detected `by-path` aliases. `switch` selects the other card when exactly two cards have connected displays and KWin reports a single matching device. Both commands require a numeric `XDG_SESSION_ID`. Pass `--yes` to skip confirmation.

## Activate a driver

If a card has no driver, preview the operation with `~/.local/bin/gpu-switcher enable 0000:04:00.0 --dry-run`. Substitute your card's PCI address. Without an address, `enable` requires exactly one unbound GPU. After checking the plan, run the command without `--dry-run` and check `status` again.

The tool tries `amdgpu` for AMD, `i915` for Intel and `nouveau` for NVIDIA. Check compatibility first. Loading a module can affect other devices. **Running nouveau alongside the proprietary NVIDIA driver can destabilize the system** and requires explicit confirmation.

## How it works and limitations

- The startup script at `${XDG_CONFIG_HOME:-$HOME/.config}/plasma-workspace/env/gpu-switcher.sh` resolves the current DRM path and sets `KWIN_DRM_DEVICES` for your account. Firmware and the bootloader control the initial boot display.
- The temporary selection and Linux boot ID are stored in `~/.local/state/gpu-switcher/selection`. A new boot ID restores the default. If the target is unavailable, the tool tries the default card and then the boot GPU.
- `status` shows the planned selection and detected KWin setting. Check the physical output and renderer separately. Drivers stay loaded. Other processes and driver reservations can occupy VRAM. Check usage with a tool such as `nvidia-smi` on supported cards.
- Automated tests cover GPU selection and boot ID changes. A full hardware switch with VRAM measurements in both directions remains unverified.

## Recovery

If session termination fails, the selection may already be saved. Sign in again or reboot. If graphical login fails, use a text console to move the startup script out of the `env` directory. Restore any earlier system-wide settings in `/etc/environment` separately.

## License

[GNU General Public License v3.0](LICENSE)
