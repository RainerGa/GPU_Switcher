# GPU Switcher

[![Linux build](https://github.com/RainerGa/GPU_Switcher/actions/workflows/build.yml/badge.svg?branch=main)](https://github.com/RainerGa/GPU_Switcher/actions/workflows/build.yml)
[![GPL-3.0](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg)](https://www.rust-lang.org/)

**English** · [Deutsch](README.de.md)

GPU Switcher lets you choose which graphics card **KDE Plasma 6 on Wayland** should use the next time you sign in. Switching requires a new session. After a reboot, Plasma uses the default card you chose with `setup` if it is available.

I built GPU Switcher so I could dedicate my most powerful GPU to local AI workloads whenever I needed it. While a large language model (LLM) runs on that card, a second card can handle the desktop. That leaves more video memory for model weights and context. You select the GPU for the model in your AI application.

[Test status](#test-status) · [Installation](#installation) · [Check status](#check-status) · [Set the default GPU](#set-the-default-gpu) · [Guided switch](#guided-switch) · [Switch GPUs](#switch-gpus) · [Load a driver](#load-a-driver) · [Recovery](#recovery)

> [!IMPORTANT]
> If you downloaded version 0.1.0 before the update, check the output of `~/.local/bin/gpu-switcher --help`. The original build skips the safety prompt when you use `--yes`. The updated build always requires final confirmation.

## Test status

December 2026 checks

- `cargo test --locked` — all 13 unit tests pass.
- `cargo build --release --locked` — the release build compiles without errors.
- CLI smoke test — `--help` and `status` run as documented.
- Hardware test on the reference system (NVIDIA RTX 4060 and NVIDIA GTX 650 Ti, KDE Plasma 6 on Wayland) — GPU detection, default selection and switching work correctly.
- Audio switching tested in both directions with a simulated `pactl`, including delayed audio startup. The hardware test above covers GPU switching.

## Installation

You need Linux with KDE Plasma 6 on Wayland and systemd-logind. Switching requires a numeric `XDG_SESSION_ID`.

> [!IMPORTANT]
> **Run all commands as your regular user in your Plasma session without `sudo`.** This includes installation and `enable`. `auto`, `enable` and the optional `plasma-login` command request administrator privileges through `pkexec` when needed. With `--dry-run`, there is no privilege prompt.

For Linux on x86-64, download the [archive](https://github.com/RainerGa/GPU_Switcher/releases/download/v1.0.0/gpu-switcher-1.0.0-linux-x86_64.tar.gz) and [checksum file](https://github.com/RainerGa/GPU_Switcher/releases/download/v1.0.0/SHA256SUMS) into the same directory. Open a terminal there. The commands below install the program only if the checksum matches.

```sh
sha256sum -c SHA256SUMS &&
  tar -xzf gpu-switcher-1.0.0-linux-x86_64.tar.gz &&
  install -Dm755 gpu-switcher-1.0.0/gpu-switcher ~/.local/bin/gpu-switcher
```

To build from source, install a recent stable Rust toolchain with Cargo. Run these commands from the project directory containing `Cargo.toml`.

```sh
cargo test --locked
cargo build --release --locked
install -Dm755 target/release/gpu-switcher ~/.local/bin/gpu-switcher
```

The last command installs the executable at `~/.local/bin/gpu-switcher` and replaces any previous copy there. The Plasma startup script uses this exact path. Use it in your terminal too so you test the same version that runs at login.

## Check status

```sh
~/.local/bin/gpu-switcher status
```

`status` reads the configuration, lists the detected graphics cards and reports their display connections. It ends with suggested commands using your hardware addresses. Start by checking which card you can switch to. In every example below, replace the PCI address with the one from your own system.

| Output | What it means and what to do next |
| --- | --- |
| `card0 [0000:09:00.0]` | `card0` is the current device name. Its number can change after a reboot. Use the PCI address in brackets for `setup`. |
| `Node: /dev/dri/card0` and `Display: yes` | Linux provides a DRM device node and detects at least one connected output. You can select this card for the desktop. |
| `Display: no` | Check the cable, adapter and monitor, then run `status` again. |
| `Graphics cards without a bound driver` | Linux detects the PCI device. Read [Load a driver](#load-a-driver) before enabling it. |
| `Run setup <PCI address> first` | Set the default card before switching. |

**Example with an RTX 4060 and a GTX 650 Ti.** The RTX 4060 at `0000:09:00.0` has the device node `/dev/dri/card0` and a connected output, `DP-2`. The GTX 650 Ti at `0000:04:00.0` appears under cards without a bound driver. You can set the RTX as the default now. To switch to the GTX, you first need a driver, a device node and a detected display connection.

### Which GPU is selected?

| Output | What it tells you |
| --- | --- |
| `Default GPU at boot` | The PCI address saved by `setup` for your user account. The separate `Boot graphics=yes` flag identifies the card the system marks as its boot GPU. |
| `Next login` | The DRM path GPU Switcher resolves for the next Plasma session using the hardware it detects now. A valid temporary selection takes priority. |
| `KDE (running)` | The value of `KWIN_DRM_DEVICES` in the current session's `kwin_wayland` environment, when GPU Switcher can identify a single value. |

If **Next login** is unset, run `setup` first. If you have already done so, check whether the default card or the boot GPU has a device node and a connected output.

If the KWin setting is missing, `switch` cannot determine which card to select. Specify the target card directly with `use <PCI address>`. Matching paths confirm the setting passed to KWin. Check actual GPU usage [after signing in](#3-after-signing-in).

### Check audio output

Automatic selection requires `pactl` and a PulseAudio-compatible service such as PipeWire with pipewire-pulse. After confirmation, `auto`, `switch` and `use` set the target GPU's output as the default. At Plasma login, GPU Switcher checks the selection again and waits up to 30 seconds for the output if needed. After an update, the first confirmed switch upgrades the existing startup script. You can also update it immediately with `setup`.

After login, compare **Default audio output** in `gpu-switcher status` with `pactl list short sinks`. For example, GPU `0000:04:00.0` matches `alsa_output.pci-0000_04_00.1.hdmi-stereo`. The GPU and its audio device share the same PCI address except for the function number. If the output is missing, check the HDMI or DisplayPort profile in Plasma's audio settings. The GPU switch proceeds even if audio selection fails.

## Set the default GPU

Choose the GPU you want Plasma to use after a reboot. The card must have a connected output in `status`.

1. Check the selected card and the path to the startup script.

   ```sh
   ~/.local/bin/gpu-switcher setup 0000:09:00.0 --dry-run
   ```

2. If the selection is correct, write the startup script for your account.

   ```sh
   ~/.local/bin/gpu-switcher setup 0000:09:00.0
   ```

3. Run `status` and check **Default GPU at boot**. Your current session stays open. Plasma uses the new default the next time it starts unless a temporary selection is in effect for this boot.

The default script path is `~/.config/plasma-workspace/env/gpu-switcher.sh`. If you set `XDG_CONFIG_HOME`, GPU Switcher uses that directory in place of `~/.config`. If the file contains a custom or modified script, `setup` refuses to overwrite it.

## Guided switch

Use `auto` to check the status, enable the target GPU if needed and switch in one invocation. Set your default GPU with `setup` first. The current source includes `auto`. Check `--help` to see if your build supports it.

Preview the operation with your target card's PCI address.

```sh
~/.local/bin/gpu-switcher auto 0000:04:00.0 --dry-run
```

If the target has no driver, the preview shows the proposed module. Checking the device node and display requires loading the driver first. If you have had trouble signing in, read the [login screen section](#limit-the-login-screen-to-one-gpu) before switching.

To switch, run the same command without `--dry-run`. GPU Switcher reuses an existing driver. After activation it waits up to three seconds for a device node and a connected display. If either is missing, your session stays open. A driver already loaded can remain active after cancellation.

After your final confirmation, GPU Switcher saves both PCI addresses in `~/.config/gpu-switcher/pair` or `$XDG_CONFIG_HOME/gpu-switcher/pair`. Rebooting expires the desktop selection and keeps the saved pair.

**Next time, run the program without arguments.**

```sh
~/.local/bin/gpu-switcher
```

Press `y` to start the guided switch or `n` or Enter to view help. Without a configured default or an interactive terminal, the program displays help immediately.

With exactly two detected PCI graphics cards, you can use this shortcut as soon as you complete `setup`. With more cards, first select a pair with `auto <PCI address>`. The program selects the other GPU in the pair. If it cannot identify the current GPU, choose a target with `1` or `2`. The final safety prompt before logout remains mandatory even with `--yes`.

## Limit the login screen to one GPU

Plasma Login starts its own KWin instance before your personal GPU selection takes effect. With two connected cards the login screen and desktop may appear on different outputs. During a test with an RTX 4060 and GTX 650 Ti, the graphical login became unusable with automatic GPU selection.

The current source includes the experimental `plasma-login` command. Check `--help` to see if your build supports it. It requires Plasma Login with `plasma-login-kwin_wayland.service` and a version of `systemctl` supporting `edit --stdin --drop-in`. To keep the login screen on the familiar RTX, preview the setting using its PCI address.

```sh
~/.local/bin/gpu-switcher plasma-login 0000:09:00.0 --dry-run
```

After checking the preview, run the same command without `--dry-run`. After confirmation it uses Polkit to write a setting for **all users until reboot** to `/run/systemd/user/plasma-login-kwin_wayland.service.d/90-gpu-switcher.conf`. Your session stays open. `status` shows the saved setting. It takes effect the next time the login KWin service starts with the updated configuration.

If you then select the GTX for your desktop with `use`, keep the monitor on the RTX for login. Switch to the GTX after signing in. Rebooting clears both temporary selections. This workflow has been tested successfully.

## Switch GPUs

> [!WARNING]
> **Save your work before switching.** After the final confirmation, GPU Switcher asks the system to end your session. Check which monitor input the target card is connected to and how to select it using the monitor's **Source** or **Input** control.

### 1. Check the target card

Copy the target card's PCI address from `status`. In this example, the GTX 650 Ti becomes eligible once Linux reports both a device node and a connected output.

```sh
~/.local/bin/gpu-switcher use 0000:04:00.0 --dry-run
```

Compare the model, address and output in the preview with your physical setup. For example, `DP-2` identifies an output on the graphics card. Follow the cable to find the corresponding monitor input.

### 2. Confirm the switch

Run this command when you are ready to end the session.

```sh
~/.local/bin/gpu-switcher use 0000:04:00.0
```

GPU Switcher first asks whether you want to switch GPUs. It then asks whether you have saved your work, checked the cable and identified the correct monitor input. Once you have done all three, confirm with `y` or `yes`.

In the updated 0.1.0 release, `--yes` or `-y` skips only the first question. The final confirmation requires an interactive terminal. A negative answer, an empty reply or a missing terminal cancels the switch before GPU Switcher saves your selection.

After confirmation, GPU Switcher saves the PCI address for the current boot and calls `loginctl terminate-session` for your session. Select the appropriate monitor input if necessary and sign in again.

### 3. After signing in

```sh
~/.local/bin/gpu-switcher status
```

Compare **Next login** and **KDE (running)** with the target card's device node. Check that you can see the desktop through the expected connection. On supported NVIDIA cards, `nvidia-smi` reports memory usage and the GPU processes it detects.

Select the more powerful card for your LLM in your AI application. GPU Switcher neither reserves VRAM nor blocks other processes from using the GPU. Drivers can also occupy video memory. The hardware test covering both switch directions and VRAM measurements completed successfully.

### Return to the default GPU

To switch back immediately, run `use` with the default card's PCI address. Preview the switch with `--dry-run` first. You can also reboot the computer. Signing out and back in during the same boot keeps the temporary selection.

## Commands and dry runs

`--dry-run` or `-n` previews the action using the current hardware and configuration. GPU Switcher writes no files, loads no drivers, requests no administrator privileges and leaves your session open. The preview cannot guarantee successful driver binding or a working display after login.

| Command | Action | Preview with `--dry-run` |
| --- | --- | --- |
| `auto [PCI address]` | Shows status, enables the target if needed and switches after confirmation. | Shows the switch plan or required driver activation. |
| `status` | Lists devices, settings and suggested commands. | Already read-only. |
| `setup <PCI address>` | Sets the default GPU for Plasma. | Shows the card and the startup script path. |
| `use <card>` | Selects a specific GPU and ends the session after confirmation. | Shows the target, detected outputs, DRM path and planned session termination. |
| `switch` | Selects the other card when exactly two cards have connected outputs and the KWin setting uniquely identifies one of them. | Identifies the other card and shows the same preview as `use`. |
| `enable [PCI address]` | Attempts to activate a card without a bound driver. | Shows the proposed driver module and possible PCI binding. |
| `--help` or `-h` | Displays the command overview. | No further action. |

`use` also accepts the current card name (`card1`), its DRM device node (`/dev/dri/card1`) or the path under `/dev/dri/by-path/` shown by `status`. For repeated use, prefer the PCI address.

## Load a driver

`enable` is for PCI graphics cards without a bound driver. Run it without `sudo`. GPU Switcher uses Polkit and `pkexec` to run `/usr/sbin/modprobe` with administrator privileges. You may see a second prompt if GPU Switcher still needs to bind the card to the driver. You can omit the PCI address only when exactly one card has no bound driver.

> [!WARNING]
> **Take extra care with an RTX 4060 using the NVIDIA kernel module and an unbound GTX 650 Ti.** GPU Switcher proposes `nouveau` for the GTX. Loading both drivers at the same time can destabilize the system. Check the driver combination before enabling the card. If you are unsure about compatibility, stop after the dry run.

```sh
~/.local/bin/gpu-switcher enable 0000:04:00.0 --dry-run
```

GPU Switcher selects a module by vendor. It proposes `amdgpu` for AMD, `i915` for Intel and `nouveau` for NVIDIA. This selection ignores the specific model and its driver support. Loading a module can affect other devices.

Once you have checked compatibility, you can run the command without `--dry-run`. If GPU Switcher detects the loaded NVIDIA module, it asks for explicit confirmation before loading `nouveau`. After loading the module, it attempts to bind the PCI device through the driver's `bind` interface if needed. Run `status` again to check for a device node and a connected output.

## Recovery

- **The session stays open.** If `loginctl` fails, GPU Switcher may already have saved the selection. Check `status` and sign out and back in manually if needed.
- **The screen stays blank.** Check the monitor input first. Rebooting lets the temporary selection expire. Select the monitor input connected to the default card.
- **Graphical login still fails.** Switch to a text console, for example with `Ctrl+Alt+F3`, and sign in as the same user. Move the startup script out of the Plasma directory. The command below asks before overwriting an existing backup.

  ```sh
  config_dir="${XDG_CONFIG_HOME:-$HOME/.config}"
  mv -i "$config_dir/plasma-workspace/env/gpu-switcher.sh" "$config_dir/gpu-switcher.sh.disabled"
  ```

  Try signing in to Plasma again. If an earlier version set `KWIN_DRM_DEVICES` in `/etc/environment`, check that system-wide setting separately.

## How Plasma selects the card

At each login, the startup script resolves the current DRM path and sets `KWIN_DRM_DEVICES` for KWin. GPU Switcher stores the temporary selection alongside the Linux boot ID in `~/.local/state/gpu-switcher/selection`. Each reboot generates a new boot ID.

GPU Switcher checks the selection for the current boot ID first, then the default card and finally the card marked as the boot GPU. Each candidate needs a detected device node and a connected output. If none qualifies, the script unsets the variable in its environment. The firmware and bootloader control which card displays the initial boot screen.

## License

[GNU General Public License v3.0](LICENSE)
