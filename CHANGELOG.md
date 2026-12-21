# Changelog

Seluruh perubahan penting pada **Epic Claimer - Windows Edition** didokumentasikan di berkas ini.

## [1.1.1] - 2026-12-21

### Ditambahkan
- **Pembaruan Otomatis (NSIS & Portable):** Tombol notifikasi pembaruan di *header* akan muncul otomatis saat versi baru tersedia di GitHub Releases. Aplikasi mengunduh dan mengganti berkas `.exe` secara langsung tanpa perlu memasang ulang NSIS manual dan tanpa menghapus folder `data\`.
- **Hapus Data Portabel saat Uninstall:** Menambahkan *hook* NSIS (`src-tauri/nsis/hooks.nsh`) agar opsi centang hapus data aplikasi ikut membersihkan folder `data\` secara tuntas. Pembaruan sudah ada di versi sebelumnya, pendokumentasian hanya memperjelas.

### Diperbaiki
- **Scroll Daftar Kartu Akun:** Memisahkan wadah *scroll* (`.account-list`) dari *grid* kartu akun (`.account-grid` / `.account-stack`), sehingga seluruh kartu tetap berukuran penuh dan dapat di-*scroll* ke bawah saat jumlah akun banyak atau saat panel *Log Aktivitas* dibuka.
- **Kompilasi & Otomasi Rilis:** Menambahkan deklarasi tipe Vite (`src/vite-env.d.ts`), memperbaiki impor `std::time::Duration` di `src-tauri/src/lib.rs`, dan memperbaiki indentasi YAML pada `.github/workflows/release.yml`.

### Dokumentasi & Repositori
- Merapikan template laporan *issue* (`.github/ISSUE_TEMPLATE/`) serta memperbarui badge status *workflow* dan panduan *build* lokal di `README.md`.

## [1.1.0] - 2026-12-20
### Ditambahkan
- Logo aplikasi transparan baru berbasis aset grafis resmi beserta ikon aplikasi dan *System Tray* beresolusi tinggi.
- Pemisahan tombol per akun: **Periksa Status** dan **Klaim** (tombol *Klaim* menggantikan *Periksa Status* setelah terkonfirmasi belum dimiliki; otomatis terkunci menjadi *Sudah Diklaim* setelah dimiliki).
- Tautan repositori GitHub resmi (`https://github.com/Javadictator/Epic-Claimer-v1`) pada jendela **Tentang Aplikasi**.
- Efek suara interaksi halus (*Web Audio API*) serta animasi klik dan transisi UI yang lebih responsif.
- Berkas dokumentasi lengkap: `README.md`, `CHANGELOG.md`, dan `RELEASE_NOTES_v1.1.0.md`.
- Penyimpanan `lastCatalogKey` untuk mendeteksi perubahan katalog game gratis secara akurat.

### Diperbaiki
- **Perbarui Jadwal** kini mereset status klaim akun menjadi `Siap` ketika katalog game gratis berubah sehingga antrean tidak lagi langsung dianggap selesai.
- Penyempurnaan ekstraksi nama akun saat login/verifikasi agar tidak pernah menangkap label pemilih bahasa (`INDONESIA`) atau teks terpotong (`...`).
- **Estimate Next Schedule** kini kosong secara default dan **Ingatkan perangkat** nonaktif secara default; saat diaktifkan akan mendaftarkan tugas *Windows Task Scheduler* (`EpicClaimerAlarm`) dengan suara alarm bawaan Windows 11 (`Alarm01.wav`) dan otomatis dihapus saat dinonaktifkan.
- Pembatasan ukuran serta posisi jendela terhadap area kerja monitor (*work area*) agar tidak terpotong *taskbar* maupun tepi layar, termasuk saat jumlah akun atau daftar game bertambah.
- Optimasi pemuatan awal aplikasi untuk pengguna dengan puluhan akun (36+ akun) serta pengurangan penulisan disk saat menggeser jendela (*debounce*).
- Sinkronisasi thumbnail game pada daftar kepemilikan agar menampilkan gambar yang sesuai dengan katalog Epic Games.

### Diubah
- Judul besar aplikasi di dalam header dihapus agar antarmuka lebih ringkas dan bersih (tetap tampil di bilah judul jendela).
- Versi aplikasi diperbarui ke `v1.1.0`.

## [1.0.0] - 2026-12-15
### Rilis Awal
- Implementasi Tauri v2 + Rust + React 19 + TypeScript + Vite.
- Multi-akun dengan isolasi profil WebView2 portabel (`./data/profiles/<account_id>`).
- Klaim otomatis di balik layar (*Background Process*), penanganan *Age Gate*, *EULA*, *Welcome back*, dan *Checkout iframe*.
- Pengaturan jeda acak 3–60 detik, proxy HTTP/SOCKS5 opsional, *System Tray*, *Start on Boot*, dan cadangan profil `.epbak`.
- *Installer* NSIS resmi atas nama **Terusan Network**.
