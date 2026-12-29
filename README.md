# Muse-All-In-One

Aplikasi Linux dan Android untuk membuka banyak akun muse.ai dalam satu jendela ringan, dengan login tiap akun terpisah.

Proyek tidak resmi, tidak berafiliasi dengan Muse. Baca aturan layanan Muse sebelum memakai banyak akun, VPN, atau izin otomatis.

## Fitur

- Akun tidak terbatas, masing-masing dengan data login sendiri.
- Cari, sematkan, folder, dan proyek.
- Token mingguan, status agen, dan kotak keputusan.
- Izin otomatis per akun. Mati secara bawaan, dan pembayaran selalu ditanyakan.
- VPN WireGuard. Halaman akun diblokir selama VPN diminta tetapi belum tersambung.
- Unduhan, cadangan terenkripsi, dan kunci aplikasi.
- Backup profil: akun beserta loginnya dalam satu berkas berpassword, untuk dibuka di laptop lain atau di HP.

Versi Android (10 ke atas) berisi: banyak akun, unduhan, izin otomatis, token dan status, serta buka backup dari laptop. Hanya akun yang sedang dibuka yang berjalan. Tanpa VPN dan kunci aplikasi.

Aplikasi ini tidak meminta atau menyimpan password maupun kode OTP Muse.

## Merakit dari kode

Dicoba di Ubuntu 24.04 (Wayland). Butuh Node.js 22, Rust stable, dan paket sistem berikut:

```bash
sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev patchelf
npm ci
npm run fetch:wireproxy
npx tauri build --bundles deb
```

Hasilnya ada di `src-tauri/target/release/bundle/deb/`.

Android butuh Java 21, Android SDK 35, NDK 28.2.13676358, dan target Rust `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android`:

```bash
bash scripts/android-native.sh
cd android && bash gradlew assembleDebug
```

## Asal dan lisensi

Fork dari [Muse Deck](https://github.com/moccalatte/muse-deck) v0.5.0. Lisensi [MIT](LICENSE), hak cipta Muse Deck contributors. Dokumen aslinya ada di repo tersebut. Aplikasi di folder `android/` dibuat baru; sebagian kode Rust-nya dipakai bersama versi desktop (`src-tauri/core/`).
