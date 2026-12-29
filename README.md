<img src="src-tauri/icons/128x128.png" alt="Ikon Muse-All-In-One" width="96">

# Muse-All-In-One

Aplikasi Linux dan Android untuk membuka banyak akun muse.ai dalam satu jendela ringan, dengan login tiap akun terpisah.

**[Unduh versi terbaru](https://github.com/comekon/Muse-All-In-One/releases/latest)**

Proyek tidak resmi, tidak berafiliasi dengan Muse. Baca aturan layanan Muse sebelum memakai banyak akun, VPN, atau izin otomatis.

## Fitur

| Fitur | Linux | Android |
| --- | :---: | :---: |
| Akun tidak terbatas, login masing-masing terpisah | ✓ | ✓ |
| Token mingguan dan status agen | ✓ | ✓ |
| Kotak keputusan dan izin otomatis per akun | ✓ | ✓ |
| Unduhan | ✓ | ✓ |
| Buka backup profil | ✓ | ✓ |
| Buat backup profil | ✓ | — |
| Beberapa akun berjalan bersamaan | ✓ | — |
| Cari, sematkan, folder, dan proyek | ✓ | — |
| VPN WireGuard | ✓ | — |
| Kunci aplikasi | ✓ | — |

- **Izin otomatis** mati secara bawaan. Pembayaran selalu ditanyakan. Di Android, fitur ini hanya bekerja selagi aplikasi dan akunnya terbuka.
- **VPN** memblokir halaman akun selama belum tersambung, jadi alamat internet asli tidak terpakai diam-diam.
- **Password dan kode OTP Muse** tidak diminta atau disimpan aplikasi ini. Login dilakukan langsung di halaman Muse.

## Pasang

### Linux

Dibuat dan dicoba di Ubuntu 24.04 (64-bit). Unduh berkas `.deb` dari [halaman rilis](https://github.com/comekon/Muse-All-In-One/releases/latest), lalu jalankan dari folder unduhannya:

```bash
sudo apt install ./Muse-All-In-One_*_amd64.deb
```

### Android

Butuh Android 10 ke atas. Unduh berkas `.apk` dari [halaman rilis](https://github.com/comekon/Muse-All-In-One/releases/latest), buka di HP, lalu izinkan pemasangan saat ditanya.

Versi baru dipasang di atas versi lama. Akun yang sudah ada tetap tersimpan.

## Pindahkan akun ke HP

1. Di laptop, buka **Pengaturan > Backup profil**, centang akunnya, lalu simpan dengan password baru.
2. Kirim berkas backup itu ke HP.
3. Di HP, pilih **Buka backup dari laptop**, lalu masukkan password tadi.

Backup hanya menambah akun, tidak menimpa yang sudah ada. Muse tetap bisa meminta kode OTP lagi.

**Jaga berkas backup.** Isinya termasuk login Muse, jadi siapa pun yang punya berkas dan password-nya bisa masuk ke akunmu. Password yang lupa tidak bisa dipulihkan.

## Batasan

- Mikrofon dan kamera belum didukung di Android.
- Sambungkan Gmail lewat versi Linux.
- Belum ada pemberitahuan versi baru di dalam aplikasi. Cek halaman rilis.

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
