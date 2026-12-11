[Versão em Português](README.md)

# Okami HD — 60 FPS & Visual Clean-Up (`dinput8.dll`)

[![Platform](https://img.shields.io/badge/platform-Windows%20x64%20(Steam)-blue)](#quick-installation)
[![Language](https://img.shields.io/badge/rust-pure%20std%20%2B%20Win32%20FFI-orange)](#building-from-source)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

A **pure Rust** proxy DLL (`dinput8.dll`, zero external crates — raw Win32 FFI only) for **Ōkami HD (PC / Steam, x64)**.

Unlocks **native 60 FPS** in `main.dll`, fixes 60 Hz speed/physics/VFX/pot regressions, and removes the heavy **Motion Blur** and **Bloom** post-processing passes — **without modifying any original game files on disk**.

---

## Features

### Native 60 FPS Unlock
- Forces the engine's built-in VBlank divisor in `main.dll` (`vblank_div = 1`, `fps_byte = 60`, `delta_scale = 0.5f`).
- Optional window-title readout showing active mode and measured FPS.
- Instant live switching between **60 FPS** and **30 FPS** at any time (`F9` toggle, `F8` hold-to-30).

### Movement, Physics & VFX Fixes (1.00× Authentic Speed at 60 FPS)
Ōkami's engine was originally built around 30 Hz fixed ticks. Although Capcom left partial 60 FPS support inside `main.dll`, multiple subsystems run at 2× speed or break at 60 Hz. The mod patches them dynamically via AOB scanning and in-memory detours:
- **Amaterasu Walk & Run (All 3 Dash Tiers):** fixes XZ velocity integration, walk animation playback rate (`anim_speed`), dash tier progression timers, a vanilla **Tier 3 Full Dash** bug that halved speed by `delta_scale = 0.5`, and 60 FPS turn-rate scaling.
- **Jump & Wall-Jump:** throttles jump charge timers to 30 Hz and fixes double-halved wall-jump launch velocity.
- **Global Particle & VFX Pools:** activates `VFX Pool 2`'s dormant built-in 30 Hz update divisor (`0x978F50 = 2` at 60 FPS / `0` at 30 FPS), phase-locks `VFX Pool 1`, and prevents double-halving (15 Hz) on `esp03`, `esp05`, and `esp17` emitters — while keeping rendering at smooth 60 FPS.
- **Breakable Pots & Dropped Items (`cCarryObj` / `cItemObj`):** locks thrown pot flight physics, water bobbing, and dropped yen/item arcs, bounce, spin, and blink timers to 30 Hz, while keeping pots carried in Amaterasu's mouth at full 60 FPS.

### Visual Clean-Up (Works at Both 60 FPS and 30 FPS)
- **`disable_motion_blur = true` (default):** skips the full-screen frame-accumulation pass (`0x3DA440` / `PIXEL_SHADER_TEXABLEND`), eliminating camera ghosting and double-image smearing without touching the Celestial Brush, UI, or cutscenes.
- **`disable_bloom = true` (default):** skips the Bloom pass (`0x3D6D80` / `PS_BeforeBloom` + `PS_Bloom` + `PS_Decal`) for crisp ink lines and vibrant colors.
- **`disable_dof_blur = false` (optional):** toggleable removal of background Depth-of-Field blur (`Bokashi`, `0x3D5BE0`).
- **Tip:** you can also lower or disable the **Filter (Rice Paper Filter)** in the game's own graphics options if you want to remove the parchment grain overlay.

---

## Quick Installation

1. Download `okami-hd-60fps-v0.1.0.zip` from [**Releases**](https://github.com/alexdzindzik/okami-hd-60fps/releases).
2. Extract **`dinput8.dll`** into your game root folder (next to `okami.exe`, e.g. `C:\Program Files (x86)\Steam\steamapps\common\Okami`).
3. Launch the game via Steam as usual.
4. On first launch, the mod generates `okami_60fps.ini` and `okami_60fps.log` automatically in the game folder (or extract the included `okami_60fps.ini` alongside `dinput8.dll`).

### Uninstallation
Delete `dinput8.dll` (and optionally `okami_60fps.ini` and `okami_60fps.log`) from the game folder. No original game files are ever modified.

---

## Default Hotkeys

| Key | Action |
|---|---|
| `F9` | Instantly toggle between **60 FPS** and **30 FPS** |
| `F8` *(hold)* | Temporarily hold **30 FPS** while pressed |
| `F10` | Live-reload `okami_60fps.ini` without restarting the game |

---

## Configuration (`okami_60fps.ini`)

Edit `okami_60fps.ini` while the game is running and press **`F10`** to apply changes immediately:

```ini
[General]
enabled = true
fix_movement_physics = true
disable_motion_blur = true
disable_dof_blur = false
disable_bloom = true
toggle_key = F9
hold_30fps_key = F8
reload_key = F10
beep_on_toggle = true
show_fps_in_title = true
enable_log = true
debug_telemetry = false
```

> **Want only the visual clean-up at locked 30 FPS (or for external Frame Generation like Lossless Scaling)?** Set `enabled = false` while keeping `disable_motion_blur = true` and `disable_bloom = true`.

---

## Known Limitations

Because Ōkami HD contains hundreds of legacy 30 Hz-bound object classes (specific minigames like fishing/digging, certain bosses/enemies, and scripted cutscene events), core global systems (player movement, global VFX pools, pots, and dropped items) are patched, while **`F9` / `F8`** give you an instant 30 FPS safety toggle whenever an unpatched 30 Hz edge case appears.

---

## Building from Source

Requirements:
- Windows x64 with Rust (`x86_64-pc-windows-msvc`) + Visual Studio Build Tools (MSVC linker for `/DEF`).

```powershell
# Optional: point to your Okami install to run binary AOB verification tests against main.dll
$env:OKAMI_GAME_DIR = "C:\Program Files (x86)\Steam\steamapps\common\Okami"
cargo test

# Release build (outputs target\release\dinput8.dll)
cargo build --release

# Deploy directly to the game folder (auto-detects Steam path or accepts -GameDir)
powershell -NoProfile -ExecutionPolicy Bypass -File ".\deploy.ps1"
```

---

## License

Licensed under the [MIT License](LICENSE).
