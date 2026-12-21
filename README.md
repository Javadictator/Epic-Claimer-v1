# Epic Claimer v1.1.1 - Windows Edition

[![Release](https://img.shields.io/badge/release-v1.1.1-3b82f6?style=flat-square&logo=github)](https://github.com/Javadictator/Epic-Claimer-v1/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%20%2F%2011-0078d4?style=flat-square&logo=windows)](https://github.com/Javadictator/Epic-Claimer-v1/releases)
[![Framework](https://img.shields.io/badge/framework-Tauri%20v2-24c8db?style=flat-square&logo=tauri)](https://tauri.app/)
[![Language](https://img.shields.io/badge/language-Rust%20%2B%20React%2019-orange?style=flat-square&logo=rust)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-MIT-22c55e?style=flat-square)](LICENSE)
[![Release Windows Installer](https://github.com/Javadictator/Epic-Claimer-v1/actions/workflows/release.yml/badge.svg?event=workflow_dispatch)](https://github.com/Javadictator/Epic-Claimer-v1/actions/workflows/release.yml)

Aplikasi desktop Windows ringan berbasis **Tauri v2 + Rust + React 19** untuk memantau jadwal dan mengklaim game gratis **Epic Games Store** secara otomatis pada banyak akun dengan isolasi profil terpisah.

Dikembangkan oleh **Willy Asyraf** — **Terusan Network** · Tag: `v1.1.1`

---

## Demo Interaktif

![Demo Alur Epic Claimer v1.1.1](docs/demo.gif)

## Tangkapan Layar

| Tampilan Utama | Mode Grid Multi-Akun | Pengaturan & Cadangan `.epbak` |
| :---: | :---: | :---: |
| ![Tampilan Utama](docs/screenshot-main.png) | ![Mode Grid Multi-Akun](docs/screenshot-grid.png) | ![Pengaturan](docs/screenshot-settings.png) |

## Fitur Utama
- **Multi-Akun & Isolasi Profil:** Setiap akun memiliki direktori sesi WebView2 terpisah di `./data/profiles/<account_id>` sehingga tidak saling menimpa sesi login.
- **Alur Periksa Status & Klaim Terpisah:** Tekan **Periksa Status** → jika belum dimiliki berganti menjadi tombol **Klaim** → jika sudah dimiliki terkunci menjadi **Sudah Diklaim** untuk katalog aktif.
- **Reset Otomatis Saat Katalog Berubah:** Menekan **Perbarui Jadwal** mereset status klaim akun ke `Siap` apabila daftar game gratis berbeda dari katalog sebelumnya.
- **Background Process & Verifikasi Sesi Otomatis:** Memeriksa sesi saat aplikasi dibuka dengan paralelisme terbatas (masih tegolong ringan untuk 50+ akun) serta mendeteksi tantangan PIN/2FA agar antrean tidak macet.
- **Alarm Windows 11 Terintegrasi:** *Estimate Next Schedule* opsional (default kosong). Saat **Ingatkan perangkat** diaktifkan, aplikasi mendaftarkan alarm resmi `EpicClaimerAlarm` di *Windows Task Scheduler* dengan suara bawaan Windows (`Alarm01.wav`).
- **Cadangan Profil Ringan (`.epbak`):** Ekspor dan impor daftar akun, pengaturan, serta sesi penting tanpa *cache* berat WebView2.
- **Build & Rilis Otomatis GitHub Actions:** Setiap tag `v*` otomatis membangun *installer* NSIS (`.exe`) dan menghitung **SHA-256** pada halaman Releases.

## Verifikasi Integritas (SHA-256)
Setiap rilis di GitHub menyertakan berkas `SHA256SUMS.txt` dan tabel checksum SHA-256 pada catatan rilis. Untuk memverifikasi keaslian *installer* di Windows PowerShell:

```powershell
Get-FileHash "Epic Claimer v1 - Windows Edition_1.1.1_x64-setup.exe" -Algorithm SHA256
```

Cocokkan nilai hash yang muncul dengan yang tertera pada halaman [GitHub Releases](https://github.com/Javadictator/Epic-Claimer-v1/releases).

## Cara Build Lokal (Perhatikan struktur penulisan)
Arahkan terminal ke PATH folder Project, Example:
```powershell
cd C:\Users\Public\Project
npm install
npm run tauri dev
npm run tauri build
```

## Cara Clone dari github
```powershell
git clone https://github.com/Javadictator/Epic-Claimer-v1.git
cd Epic-Claimer-v1
npm install
npm run tauri dev
npm run tauri build
```

## Berkontribusi & Kontak
- Baca [CONTRIBUTING.md](CONTRIBUTING.md) untuk panduan kontribusi **Terusan Network** (tag: `v1.1.1`).
- **Pengembang:** Willy Asyraf (`willyasyraf@protonmail.com`)
- **Perusahaan:** Terusan Network
- **Facebook:** https://www.facebook.com/profile.php?id=61569349890314
- **GitHub:** https://github.com/Javadictator/Epic-Claimer-v1
