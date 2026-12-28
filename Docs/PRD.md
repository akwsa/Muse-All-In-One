PRD aplikasi multi-akun Muse

26 Des 2026 · @subri

Aplikasi desktop Linux untuk membuka banyak akun muse.ai dalam satu jendela, dengan login tiap akun terpisah. Acuannya Muse Deck v0.5.0. Bedanya ada pada seluruh tampilan, dan nanti pada beberapa fitur.

Bagian bertanda (tebakan) belum dikonfirmasi subri dan boleh dikoreksi langsung.
Tujuan dan pengguna

    Masalah: memakai beberapa akun Muse berarti bolak-balik login atau mengurus banyak profil browser.
    Hasil yang dicari: pindah akun cukup satu klik, tanpa login ulang.
    Pengguna: subri sendiri dulu, bukan untuk umum (tebakan).
    Jumlah akun: sampai 10 akun terdaftar, 3 aktif bersamaan (tebakan).

Ruang lingkup versi pertama

Platform pertama adalah Linux. Windows, macOS, dan Android tidak dikerjakan di versi ini.

Tanpa tiga hal ini aplikasinya belum berfungsi sebagai aplikasi multi-akun, jadi ketiganya dianggap dasar (tebakan):

    Tambah, ganti nama, dan hapus akun.
    Login tiap akun terpisah dan tetap tersimpan setelah aplikasi ditutup.
    Pindah akun dari satu jendela.

Kandidat fitur dari Muse Deck

Semua fitur di bawah sudah ada di Muse Deck. Kolom keputusan sengaja kosong sampai subri memilih.
Fitur	Gunanya	Keputusan
Tidurkan akun	Menghemat RAM, login tetap tersimpan	
Cari, filter, sematkan akun	Berguna kalau akunnya banyak	
Pemakaian token mingguan	Sisa kuota tampil di bawah nama akun	
Status agen dan kotak keputusan	Menandai akun yang bekerja, selesai, atau menunggu izin	
Izin otomatis	Menekan Allow untuk situs, kategori, atau chat yang dipercaya	
VPN WireGuard bawaan	Hanya lalu lintas aplikasi ini yang lewat VPN	
Rute lain	Proxy, VLESS/VMess, atau SSH	
Isolasi privasi	Zona waktu dan bahasa mengikuti lokasi VPN	
Folder dan proyek	Mengelompokkan akun dan chat	
Room dan broadcast	Agen antar akun saling chat lewat Supabase sendiri	
Unduhan rapi, cadangan, kunci aplikasi	Kenyamanan harian	
Arah UI

Seluruh tampilan Muse Deck diganti dengan gaya aplikasi chat: daftar akun di kiri, halaman muse.ai di kanan. Acuan dari subri adalah OpenMausBot dan OpenBot.
Bagian	OpenMausBot	OpenBot	Usulan (tebakan)
Navigasi	Satu sidebar, menu di bawah	Rel ikon di samping daftar	Satu sidebar, pengaturan di bawah
Daftar	Avatar, nama, waktu, cuplikan pesan	Ditambah label, grup, dan angka belum dibaca	Avatar, nama, dan status aktif atau tidur
Atas daftar	Pencarian dan tombol tambah	Ditambah filter	Pencarian dan tombol tambah akun
Header	Nama bot, model, sedikit tombol	Nama chat dan tombol panel samping	Nama akun dan muat ulang
Warna	Hampir hitam, warna hanya di avatar	Abu gelap, avatar berwarna	Gelap dan tenang, satu warna per akun

Usulan itu lebih dekat ke OpenMausBot karena lebih sederhana. Grup, filter, label, dan status tidur hanya dipakai kalau fiturnya dipilih.

Lisensi acuan: ambil gayanya saja, lalu buat ikon dan avatar sendiri. Kode OpenBot berlisensi PolyForm Noncommercial, jadi tidak boleh disalin untuk keperluan komersial. Kode OpenMausBot umumnya Apache 2.0, kecuali folder enterprise.

Batasnya: yang bisa diubah adalah bingkai aplikasi, seperti daftar akun, toolbar, dan pengaturan. Isi halaman muse.ai tetap tampilan milik Meta.
Titik awal teknis

Saran: mulai dari kode Muse Deck, lalu ganti tampilannya. Subri belum memutuskan.

Pemisahan login dan installer Linux (.deb, AppImage) sudah ada di sana. Kerugiannya, kodenya besar dan fitur yang tidak dipakai perlu dilepas. Membuat dari nol menghasilkan kode yang lebih ramping, tetapi pemisahan login harus dibuat dan diuji ulang.

Muse Deck memakai Tauri 2: inti Rust, dengan tampilan TypeScript yang terpisah. Lisensinya MIT, jadi kodenya boleh diubah asalkan teks lisensi dan hak ciptanya tetap disertakan.
Versi pertama selesai jika

Semua syarat ini (tebakan) dan diuji di komputer Linux subri:

    Dua akun Muse bisa login bersamaan dan sesinya tidak tercampur.
    Kedua akun tetap login setelah aplikasi ditutup dan dibuka lagi.
    Pindah ke akun yang sedang aktif terasa langsung, tanpa memuat ulang halaman.
    Menghapus satu akun tidak mengganggu akun lain.
    Tampilan sesuai contoh yang disetujui subri.
    Aplikasi terpasang dari satu file installer di distro yang dipakai subri.

Risiko

    Aturan Muse: ketentuan di muse.ai/terms hanya terbuka setelah login, jadi belum diperiksa. Subri perlu membaca bagian soal banyak akun, otomatisasi, dan VPN sebelum memilih fitur.
    Login ditolak: penyedia login seperti Google bisa menolak login dari dalam aplikasi. Uji ini paling awal, sebelum mengerjakan tampilan.
    Perubahan muse.ai: fitur yang membaca isi halaman, seperti pemakaian token dan izin otomatis, bisa rusak saat Meta mengubah situsnya.

Keputusan yang masih terbuka

    Arah UI: lebih dekat ke OpenMausBot (satu sidebar) atau OpenBot (rel ikon dan daftar).
    Titik awal: ubah kode Muse Deck, atau buat dari nol.
    Fitur yang masuk versi pertama: isi kolom keputusan pada tabel kandidat fitur.
    Distro Linux yang dipakai, misalnya Ubuntu atau Fedora.
    Nama dan ikon aplikasi.
    Jumlah akun, dan apakah aplikasinya nanti dibagikan ke orang lain.

