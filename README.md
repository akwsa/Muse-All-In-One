# Muse-All-In-One

Aplikasi desktop Linux untuk membuka banyak akun muse.ai dalam satu jendela ringan, dengan login tiap akun terpisah. Nama ini masih sementara.

Proyek tidak resmi, tidak berafiliasi dengan Muse. Baca aturan layanan Muse sebelum memakai banyak akun, VPN, atau izin otomatis.

## Fitur

- Akun tidak terbatas, masing-masing dengan data login sendiri. Bawaannya 5 akun berjalan bersamaan, sisanya ditidurkan.
- Cari, sematkan, folder, dan proyek.
- Token mingguan, status agen, dan kotak keputusan.
- Izin otomatis per akun. Mati secara bawaan, dan pembayaran selalu ditanyakan.
- VPN WireGuard. Halaman akun diblokir selama VPN diminta tetapi belum tersambung.
- Unduhan, cadangan terenkripsi, dan kunci aplikasi.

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

## Dokumen

- [Rencana dan hasil uji](Docs/RENCANA.md)
- [Kontrak antara kode inti dan tampilan](Docs/KONTRAK.md)
- [Rancangan tampilan](Docs/ui/DESAIN.md)

## Asal dan lisensi

Fork dari [Muse Deck](https://github.com/moccalatte/muse-deck) v0.5.0. Lisensi [MIT](LICENSE), hak cipta Muse Deck contributors. Dokumen aslinya ada di `Docs/muse-deck/`. Folder `android/` juga berasal dari sana dan belum dipakai.
