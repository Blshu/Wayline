<div align="center">
  <img src="data/icons/hicolor/scalable/apps/com.blshu.wayline.svg" width="128" height="128" alt="Wayline Icon" />
  <h1>Wayline</h1>
  <p>A lightweight, GNOME-style map application built with Rust, GTK4, Libadwaita, and Libshumate.</p>
</div>

## Features
- Interactive map view powered by Libshumate
- Location search & custom pins
- Clean Adwaita UI with Preferences and About dialog
- Multi-language support (English, Korean, Japanese)

## Build & Run

### Dependencies
- Rust (Cargo)
- GTK4 & Libadwaita
- Libshumate

### Running locally
```bash
cargo run
```
## Packaging (Flatpak)
A draft Flatpak manifest (com.blshu.wayline.yml) and AppStream metadata (data/) are included for Flathub packaging.

## License
MIT