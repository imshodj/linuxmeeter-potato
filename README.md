# linuxmeeter-potato

> A fork of [linuxmeeter](https://github.com/dslapelis/linuxmeeter) by Daniel
> Slapelis, who built the original mixer and audio engine. This version grows it
> to a VoiceMeeter Potato-sized layout. Not affiliated with VB-Audio or
> VoiceMeeter.

A VoiceMeeter-style virtual audio mixer for Linux, built natively on
**PipeWire**. Route any app or microphone through gated, compressed, EQ'd
channel strips into hardware outputs and virtual microphones that Discord,
OBS, or any recorder can use.

![linuxmeeter](docs/screenshot.png)

## What this fork adds

- 5 hardware + 3 virtual inputs, and 8 buses (A1–A5, B1–B3)
- A short top bar: SETUPS switches between saved setups, and SETTINGS holds
  size, FIT, TOUCH, autostart, colors and backups
- A window you can resize from any edge, UI zoom from 50–200%, and FIT
- Multi-touch: move several faders, knobs and buttons at once, plus a TOUCH
  layout with finger-sized controls
- Inputs and outputs that collapse to a slim bar, one at a time or all the
  unused ones at once. Unused ones start collapsed
- A strip whose device was unplugged says so, and FIX AUDIO lights up when the
  device comes back
- A MONO button on every input that mixes left and right together, saved with
  the rest of your settings
- EQ on every output (A1–A5, B1–B3), ahead of its limiter
- DEEP BASS in every EQ window: boosts about 25–55 Hz and leaves 80 Hz and up
  nearly alone. KEEP CLEAN makes room for the boost, so it never pushes the
  limiter into ducking the rest
- Smooth or LED meters, shaded faders and knobs, and a color per strip (click a
  strip's name), each switchable in SETTINGS back to the plain flat look
- Input enhancements in the DYN panel: **AI DENOISE** (RNNoise neural noise
  removal on hardware inputs, with AMOUNT, an optional VOICE GATE and GRACE),
  a **DE-ESSER** for harsh "s" sounds, and one-click **PRESETS** (Clean Voice,
  Broadcast, Podcast, Music, Flat) that set gate, compressor, de-esser,
  denoise and EQ together
- A BACKUP panel: save all your settings under a name and restore them live,
  without dropping calls or recordings. Each backup is one file in
  `~/.config/linuxmeeter/backups/`, so it can be copied to another computer.
  Every backup in the list has its own RESTORE button, and RESTORE FROM FILE…
  picks a backup file from anywhere (a USB stick, another machine) and restores
  it, keeping a copy in the list. Each restore first saves “Before last
  restore”, so restoring that one undoes it
- The voice color pad tucks away behind each input's XY button
- A COLORS panel: six presets, or pick your own accent, background, text, meter,
  mute and solo colors, previewed live and remembered
- Opening the app again shows the running mixer instead of starting a second one
- A FIX AUDIO button that restarts the mixer and reconnects everything, keeping
  your settings

The app, package and settings folder are still named `linuxmeeter`, so this
replaces the original rather than installing beside it.

Known gap: dragging the window by its title bar doesn't work with a finger.

## Features

- **Input strips** — hardware strips capture real devices (mic, line in);
  virtual strips appear as output devices apps can play into
  (System / Music / Chat out of the box)
- **Per-strip DSP** — gate, compressor (with transfer-curve editor),
  4-band parametric EQ with an interactive response curve, and a
  VoiceMeeter-style **voice color** XY pad — all powered by the
  [LSP](https://lsp-plug.in) LV2 plugins inside PipeWire filter-chains

  ![EQ panel](docs/screenshot-eq.png)

  ![Dynamics panel](docs/screenshot-dyn.png)

- **Plugins (FX)** — the FX button on any strip or bus inserts a plugin
  rack: VST3, VST2, LV2, LADSPA or CLAP plugins, with their own windows,
  hosted by [Carla](https://kx.studio/Applications:Carla). On a strip the
  rack runs after the built-in effects; on a bus, before its EQ and limiter.
  The rack starts hidden with the mixer, OPEN RACK shows it, and it saves
  itself. Windows-only plugins work through yabridge.
- **Potato-sized** — 5 hardware + 3 virtual input strips, 8 output buses
- **Output buses** — A1–A5 to hardware devices, B1–B3 as **virtual
  microphones** selectable in any app, each with its own EQ and limiter
- **Resizable window + UI scale** — drag any edge or maximize; zoom 50–200%
  (Ctrl+scroll) or FIT to scale the whole mixer to the window
- **Routing matrix** — A1–A5 / B1–B3 toggles per strip, applied as live
  PipeWire links; mute/solo; peak/RMS metering with clip latch at 30 fps
- **Default-output takeover** — one click makes the System strip your
  default sink so *all* desktop audio flows through the mixer
- **Profiles** — everything persists to `~/.config/linuxmeeter/` (TOML,
  hand-editable) and restores on launch; tray icon + close-to-tray +
  optional autostart keep your devices alive from login
- **Clean by design** — all virtual devices live in-process and vanish
  completely when the app exits; WirePlumber is never left managing our
  volumes

## Requirements

- PipeWire ≥ 1.0 with WirePlumber (the pulse compatibility layer is used by
  most apps, but linuxmeeter itself talks native PipeWire)
- `lsp-plugins-lv2` (gate/compressor/de-esser/EQ/limiter DSP)
- optional: `noise-suppression-for-voice` (RNNoise LADSPA, for AI DENOISE)
- optional: `carla` and `pipewire-jack` (FX plugin racks: VST3 and friends)
- `webkit2gtk-4.1`, `gtk3`, `libayatana-appindicator` (UI shell + tray)

## Building

Needs Rust, Node.js, pnpm and pkgconf.

```sh
git clone https://github.com/imshodj/linuxmeeter-potato.git
cd linuxmeeter-potato
pnpm install
pnpm tauri dev          # development (mixer runs against your live graph)
pnpm tauri build --no-bundle   # release binary at target/release/linuxmeeter
```

On Arch-based distros, build and install a package instead:

```sh
cd packaging
makepkg -si
```

## Development notes

- `pnpm dev` in a plain browser runs the full UI against a **mock backend**
  with simulated meters — the design-iteration environment.
- The workspace splits into `lm-protocol` (shared types), `lm-engine`
  (all PipeWire code, testable headless — see `examples/`), and `src-tauri`
  (shell + IPC).
- `cargo run --example graph -p lm-engine` drives the full audio topology
  from a REPL without the UI.

## License

GPL-3.0-or-later. Bundled fonts (Inter, JetBrains Mono) are under the SIL
Open Font License.
