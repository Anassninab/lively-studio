<div align="center">
  <h1>Lively Studio</h1>
  <p><b>Fast, modern native Rust control center + high-quality GPU live wallpaper engine for Windows 10/11.</b></p>

  <p>
    <a href="https://github.com/Anassninab/lively-studio/releases/latest">
      <img src="https://img.shields.io/github/v/release/Anassninab/lively-studio?color=34d399&label=release" alt="Release" />
    </a>
    <a href="https://github.com/Anassninab/lively-studio/releases">
      <img src="https://img.shields.io/github/downloads/Anassninab/lively-studio/total?color=38bdf8&label=downloads" alt="Downloads" />
    </a>
    <a href="https://github.com/Anassninab/lively-studio/stargazers">
      <img src="https://img.shields.io/github/stars/Anassninab/lively-studio?color=a78bfa" alt="Stars" />
    </a>
    <a href="https://github.com/Anassninab/lively-studio/issues">
      <img src="https://img.shields.io/github/issues/Anassninab/lively-studio?color=fbbf24" alt="Issues" />
    </a>
    <img src="https://img.shields.io/badge/license-GPL--3.0-emerald" alt="License" />
  </p>

  <p>
    <a href="https://github.com/Anassninab/lively-studio/releases/latest/download/LivelyStudio-Setup.exe">
      <b>Download LivelyStudio-Setup.exe</b>
    </a>
  </p>
</div>

---

## Features

- **Native Rust Control Center (`eframe` / `egui`)**: Lightweight ~4.6 MB UI with custom borderless Fluent top bar, crisp vector icons, parallel async thumbnail decoding, and smooth animations.
- **12 Click-to-Apply Themes**: Midnight Cyan, Obsidian Violet, Emerald Matrix, Crimson Carbon, Nordic Frost, Tokyo Night, Catppuccin Mocha, Dracula Pro, Sunset Amber, Rose Quartz, OLED Pitch Black, Light Minimal + custom accent color picker.
- **Instant Wallpaper Switching**: Zero-spawn local named-pipe bridge (`LivelyStudioFastCmd`) between the Rust UI and the wallpaper engine (`< 1 ms` dispatch).
- **High-Quality Video Playback**: Configured `mpv` with D3D11 flip-model `gpu-next` rendering, `spline36`/`mitchell` scaling, hardware decode, and max-quality stream selection.
- **Web, Audio, YouTube & URL Support**: Integrated WebView2 player + direct `http://` / `https://` URL applying.
- **Compact Property Customizer**: Searchable multi-column editor for `LivelyProperties.json` with live updates, animated toggle switches, sliders, dropdowns, and color pickers.
- **Full Settings & Search**: Global search across all settings (`UI Themes`, `General`, `Performance`, `Wallpaper & Quality`, `Audio & Input`, `System`).
- **Auto-Update & Simple Installer**: Built-in GitHub Releases checker and a 3.4 MB Rust installer (`LivelyStudio-Setup.exe`) that handles `.NET 9 Desktop Runtime`, shortcuts, and silent updates.

## Quick Install

1. Download [**LivelyStudio-Setup.exe**](https://github.com/Anassninab/lively-studio/releases/latest/download/LivelyStudio-Setup.exe) from the latest release.
2. Run it, choose your install folder, and click **Install Now**.
3. Open **Lively Studio** from the Desktop shortcut or system tray icon.

## Building from Source

- **Rust UI (`Lively.UI.Rust`)**: `cargo build --release --target x86_64-pc-windows-msvc`
- **Rust Installer (`Lively.Setup`)**: `cargo build --release --target x86_64-pc-windows-msvc`
- **Wallpaper Engine (`Lively.csproj`)**: `dotnet build src/Lively/Lively/Lively.csproj -c Release -p:Platform=x64`

## License

Licensed under **GPL-3.0**. Built on top of the open-source Lively Wallpaper engine.
