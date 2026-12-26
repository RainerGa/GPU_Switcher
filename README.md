# GPU Switcher

Experimental Linux CLI for selecting the display GPU for the next KDE Plasma 6
Wayland session. It sets KWin's `KWIN_DRM_DEVICES` and requests termination of
the current session. Sign in again and select the new monitor input if needed.

**Save your work first.** A wrong device or driver can leave you without a
graphical login. Keep a working text console. The selection applies to your
Plasma account. Firmware and the bootloader control the initial boot display.

## Build

Use stable Rust and Cargo on Linux. The program uses only the Rust standard
library. The default Linux build may link dynamically.

```sh
cargo test --locked
cargo build --release --locked
install -Dm755 target/release/gpu-switcher ~/.local/bin/gpu-switcher
```

Run as the logged-in user. Switching requires systemd-logind, a numeric
`XDG_SESSION_ID` and Plasma's environment scripts. The CLI selects German or
English according to the locale.

## Set the default for each boot

```sh
gpu-switcher status
gpu-switcher setup 0000:09:00.0 --dry-run
gpu-switcher setup 0000:09:00.0
```

Replace the example with the PCI address of your preferred GPU from `status`.
Setup installs a per-user script at
`${XDG_CONFIG_HOME:-$HOME/.config}/plasma-workspace/env/gpu-switcher.sh`.
Keep the executable at `~/.local/bin/gpu-switcher`. The script resolves the
PCI address to the current DRM node at each login. The GPU needs a connected
display and a usable DRM device. If the requested device is unavailable,
the script tries the default, then the firmware's boot GPU. If none can be
selected it unsets the KWin setting.

An override is stored with Linux's boot ID in
`~/.local/state/gpu-switcher/selection`. Signing out and back in retains the
override. A reboot expires it. To recover from a failed login, remove the
script from a text console. If upgrading from a version that wrote
`/etc/environment`, restore any previous system-wide setting separately.

## Select a GPU

```sh
gpu-switcher status
gpu-switcher use card1 --dry-run
gpu-switcher use card1
```

Replace `card1` with the target from `status`. You can also use its PCI address,
DRM node or detected by-path alias. The target needs a connected display and
a DRM character device. The setting uses `/dev/dri/cardN` because PCI addresses
contain colons. Card numbers can change after reboot or driver changes.

`switch` toggles between exactly two cards with connected displays when the
current session exposes one matching KWin device. If the selection is unclear,
use `use <card>`. Both commands accept `--dry-run` and `--yes`. The latter skips
the session confirmation.

If session termination fails, the selection may already be saved. Log out
and back in to apply it, or reboot to return to the default.

## Driver activation

`enable` is a separate operation. Preview it with
`gpu-switcher enable <pci-address> --dry-run`. Without an address it requires
exactly one unbound display device. Driver activation requires Polkit (`pkexec`). The tool tries `amdgpu` for AMD, `i915`
for Intel and `nouveau` for NVIDIA using `/usr/sbin/modprobe` and, if needed,
the driver's sysfs bind interface. Check compatibility first. Loading a module
can affect other devices. Running nouveau alongside the proprietary NVIDIA
driver can destabilize the system and requires explicit confirmation.
Run `status` again after activation.

## Verification and limitations

After login, compare the next login selection with the KWin setting reported by
`status`. Check the physical output and the renderer independently. A matching
setting alone cannot establish which GPU is rendering.

The tool leaves drivers loaded. It does not measure VRAM or guarantee that a
GPU is available for compute. Other processes and driver reservations can
occupy memory. Check both directions with the appropriate driver tools, such
as `nvidia-smi` for supported NVIDIA devices.

Automated tests cover boot ID changes, device selection, model lookup and locale detection.
A full hardware switch and VRAM release in both directions remain unverified.
