# Panduan Kontribusi — Terusan Network

Terima kasih telah tertarik berkontribusi pada **Epic Claimer v1 - Windows Edition** oleh **Terusan Network**.

- **Organisasi / Pengembang:** Terusan Network (Willy Asyraf)
- **Tag / Label Utama:** `v1.1.1`
- **Repositori Resmi:** https://github.com/Javadictator/Epic-Claimer-v1

## Cara Berkontribusi
1. **Fork** repositori ini dan buat *branch* baru dari `main` (contoh: `feat/nama-fitur` atau `fix/perbaikan-bug`).
2. Pastikan kode frontend (`src/`) dan backend Rust (`src-tauri/`) berjalan bersih tanpa *error*:
   ```powershell
   npm install
   npm run build
   npm run tauri dev
   ```
3. Gunakan bahasa Indonesia baku (EYD) untuk teks antarmuka pengguna dan keterangan *tooltip*.
4. Jangan menyertakan data pribadi, kredensial, isi folder `data/`, atau berkas `.epbak` ke dalam *commit*.
5. Ajukan **Pull Request** dengan deskripsi jelas dan cantumkan tag **`v1.1.1`** pada *Issue* terkait.

## Pelaporan Bug & Saran Fitur
Gunakan template yang tersedia pada tab **Issues** dan pastikan label **`v1.1.1`** terpasang agar tim **Terusan Network** dapat menindaklanjuti lebih cepat. Penyesuaian versi tag harap diperhatikan dengan seksama, seiring perubahan commit sebelumnya membuat tag 'aplikasi' tidak digunakan lagi.

## Kode Etik
Saling menghormati, sampaikan kritik secara konstruktif, dan utamakan keamanan serta privasi data pengguna.
