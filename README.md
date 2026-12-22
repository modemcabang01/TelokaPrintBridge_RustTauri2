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

## Printer LAN berganda (Teloka Resto)
1. Beri tiap printer IP tetap (cetak halaman self-test untuk melihat IP).
2. Di halaman Struk klik **Tambah IP**, isi nama (`bar`, `dapur`), IP, port 9100, lalu klik **Test**.
3. Kirim `{"printer":"dapur","store":"PESANAN DAPUR","text":"2 x Nasi Goreng"}` ke `POST /print`.
4. Tanpa `printer` (atau `kasir`): struk kasir lewat USB, atau LAN bernama kosong/`kasir`.
5. Nama yang sama pada beberapa baris = cadangan berurutan bila printer tidak tersambung.

Nama yang belum terdaftar ditolak (400). Laci tidak dibuka untuk bar/dapur. `GET /printers` mengembalikan daftar nama di `lan`.
Contoh lengkap: `contoh_webpos_resto.html`. Bila WebPos dibuka dari internet, izinkan akses jaringan lokal saat browser memintanya.

## Uji
Buka `test_web_pos.html`. Tutup dulu versi Lazarus agar port 8085 tidak bentrok.

Copyright © Tatoki, Des 2026, Gorontalo, Indonesia
