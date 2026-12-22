# TelokaPrintBridge (Rust + Tauri 2)

Port dari versi Lazarus 0.9.3. API HTTP (default `http://127.0.0.1:8085`) dan `config.ini` tetap sama.

## Build di GitHub
1. Ekstrak ZIP, unggah **seluruh isinya** ke root repositori (termasuk folder `.github`).
2. Buka tab **Actions** > **Build Windows** (jalan otomatis saat push).
3. Unduh artifact `TelokaPrintBridge-windows-x64`: berisi exe portable dan installer NSIS.

## Build lokal
Perlu Rust, Visual Studio C++ Build Tools, dan Node.js: `npx @tauri-apps/cli@2 build`

## Windows 10
Perlu WebView2 Runtime. Installer mengunduhnya bila belum ada (perlu internet).
Exe portable membutuhkan WebView2 sudah terpasang.

## Uji
Buka `test_web_pos.html`. Tutup dulu versi Lazarus agar port 8085 tidak bentrok.

Copyright © Tatoki, Des 2026, Gorontalo, Indonesia
