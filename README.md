# TelokaPrintBridge — Rust + Tauri 2

Porting awal TelokaPrintBridge dari Lazarus/Free Pascal ke Rust + Tauri 2 untuk Windows 10/11.

## Isi
- UI desktop Tauri dengan layout sidebar + kartu mengikuti referensi.
- HTTP local bridge Axum, default `127.0.0.1:8085`.
- Baca/tulis `config.ini` dengan format section yang kompatibel dengan konfigurasi Lazarus.
- API: `GET /ping`, `GET|POST /config`, `GET /printers`, `POST /print`, `POST /drawer`, `POST /invoice`.
- ESC/POS thermal 58/80 mm, Dot Matrix POS, LAN TCP 9100, USB RAW spooler Windows.
- Laci kasir ESC/POS (Pin 2/5, pulse).
- System tray menu dan minimize-to-tray.

## Build di Windows
1. Install Rust stable (rustup), Visual Studio Build Tools (Desktop development with C++).
2. Install Node.js tidak wajib untuk UI statis ini.
3. Install prasyarat Tauri 2: WebView2 Runtime (umumnya sudah ada di Windows 10/11).
4. Buka PowerShell di folder project:
   ```powershell
   cargo install tauri-cli --version "^2"
   cargo tauri dev
   ```
5. Build installer:
   ```powershell
   cargo tauri build
   ```
   Hasil installer ada di `target/release/bundle/`.

## Konfigurasi
`config.ini` dibuat di folder executable. Jika folder tidak dapat ditulis, pindahkan aplikasi ke folder yang dapat ditulis (mis. folder user). Port default 8085.

## API kompatibel Web POS
- `GET /ping`
- `GET /config`
- `POST /config`
- `GET /printers`
- `POST /print`
- `POST /drawer`
- `POST /invoice`

Contoh:
```js
await fetch("http://127.0.0.1:8085/print", {
  method: "POST",
  headers: {"Content-Type":"application/json"},
  body: JSON.stringify({
    store:"TOKO TELoka",
    text:"Barang A  1 x 10.000\nTOTAL       10.000"
  })
});
```

## Catatan porting / batasan build ini
Porting ini sudah menyediakan UI, API HTTP, konfigurasi, spooler RAW Windows, ESC/POS, LAN, dan drawer. Namun belum setara 100% dengan semua fitur Lazarus:
- Mode faktur `PAGE` (printer Windows biasa/GDI A4/F4/Legal/Letter/A5/custom, font dan margin) belum diimplementasikan; endpoint mengembalikan HTTP 501 dengan pesan yang jelas.
- Mode faktur LX/LQ menggunakan RAW ESC/P dasar; pengaturan salinan `copies` dan penomoran halaman belum diimplementasikan penuh.
- Pengelolaan Windows auto-start registry dan pengaturan origin yang ditolak dari UI belum tersedia.
- Tray menu tersedia, tetapi ikon tray kustom belum disertakan.
- Daftar printer memakai PowerShell `Get-Printer`; jika PowerShell policy/komponen printer tidak tersedia, dropdown bisa kosong.

Jadi ini adalah **porting source yang dapat dikembangkan dan dibuild**, bukan klaim pengganti produksi 1:1. Uji printer fisik wajib dilakukan sebelum mengganti executable Lazarus di outlet.

## Troubleshooting
- Jika `cargo tauri dev` gagal karena WebView2, install WebView2 Runtime.
- Jika printer USB tidak ditemukan, pastikan printer sudah terpasang di Windows dan nama di dropdown sama persis dengan nama Windows.
- `127.0.0.1` direkomendasikan untuk bind address.
- Jangan gunakan `0.0.0.0` pada jaringan publik; batasi `AllowedOrigins` bila web POS diakses dari browser.


## Build otomatis melalui GitHub Actions

Workflow sudah disediakan di `.github/workflows/build-windows.yml`.

1. Buat repository GitHub baru, misalnya `TelokaPrintBridge-Tauri`.
2. Ekstrak ZIP ini, lalu upload **seluruh isi folder** ke root repository (termasuk folder tersembunyi `.github`).
3. Commit dan push ke branch `main`.
4. Buka tab **Actions** di GitHub.
5. Pilih workflow **Build TelokaPrintBridge (Windows x64)** lalu klik **Run workflow**.
6. Setelah selesai, unduh `TelokaPrintBridge-Windows-x64` dari bagian Artifacts pada halaman run.

Untuk membuat GitHub Release otomatis:
```bash
git tag v0.9.3
git push origin v0.9.3
```
Workflow akan mengunggah installer NSIS `.exe` dan MSI `.msi` ke release tag tersebut.

**Catatan:** GitHub Actions melakukan proses compile. Status berhasil/gagal tetap ditentukan oleh hasil workflow. Paket source ini belum diklaim sebagai build produksi yang sudah lolos pengujian printer fisik. Jika workflow gagal, buka log step yang merah untuk melihat error compile atau dependency.


## Perbaikan error "no targets specified in the manifest"

Workflow terbaru mencari `Cargo.toml` secara rekursif, lalu memastikan `src/main.rs` berada di folder project yang sama. Ini membantu bila repository memiliki folder pembungkus tambahan.

Struktur project yang benar:
```text
TelokaPrintBridge-Tauri/
├── Cargo.toml
├── build.rs
├── tauri.conf.json
├── src/
│   ├── main.rs
│   ├── bridge.rs
│   ├── config.rs
│   └── printer.rs
├── ui/
└── .github/
    └── workflows/
        └── build-windows.yml
```

Jika GitHub masih menjalankan workflow lama yang berisi `cargo build --verbose`, buka `.github/workflows` dan nonaktifkan/hapus workflow lama tersebut. Jalankan workflow **Build TelokaPrintBridge Windows x64** yang baru.


## Penting: workflow build khusus Windows

Workflow `.github/workflows/build-windows.yml` memakai `runs-on: windows-latest` dan target `x86_64-pc-windows-msvc`.
Workflow ini tidak membangun aplikasi di Ubuntu/Linux sehingga dependency Linux seperti `glib-2.0` tidak dibutuhkan.

### Jika sebelumnya build memakai Linux
Pastikan workflow lama di repository dihapus atau dinonaktifkan. Jangan hanya menambahkan workflow baru sambil membiarkan workflow lama berjalan.

Setelah mengganti seluruh isi repository dengan paket ini:
1. Buka tab **Actions**.
2. Pilih **TelokaPrintBridge - Build Windows x64**.
3. Klik **Run workflow**.
4. Periksa log step **Verify Windows runner**. Harus tertulis `Runner OS: Windows`.
5. Hasil installer diunduh dari bagian **Artifacts** setelah job berhasil.

Jika log masih menampilkan `x86_64-unknown-linux-gnu` atau error `glib-2.0`, berarti workflow Linux lama yang dijalankan, bukan workflow Windows yang disediakan di paket ini.
