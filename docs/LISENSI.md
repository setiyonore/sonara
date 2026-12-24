# Riset lisensi

Diperiksa 24 Desember 2026. Zenith dibaca pada commit `2597f07` (20 Desember 2026).
Ini hasil membaca berkas lisensi dan kode build secara langsung, bukan nasihat hukum.

## Kesimpulan

- **Zenith boleh dijadikan referensi, bahkan boleh diturunkan kodenya, asalkan hasilnya tetap GPL-3.0.** Sonara tidak memakai kodenya sama sekali: semua ditulis baru. Nama, ikon, dan gambar Zenith juga tidak dipakai.
- **Sonara berlisensi GPL-3.0-only.** Kamu boleh menjualnya atau membagikannya gratis, tetapi siapa pun yang menerima aplikasinya berhak mendapat kode sumbernya dengan lisensi yang sama.
- **Semua dependensi Sonara cocok dengan GPL-3.0.** Aturannya ditulis di `deny.toml`, dan `cargo deny check` lulus untuk Linux, Windows, dan Android.
- **Risiko terbesarnya bukan lisensi kode, melainkan ketentuan layanan YouTube.** Lihat bagian [Risiko di luar lisensi kode](#risiko-di-luar-lisensi-kode).

## Repositori Zenith

| Hal | Temuan |
|---|---|
| Lisensi | GPL-3.0. README dan berkas `LICENSE` sama-sama menyatakannya |
| Asal | Turunan [BitChord](https://github.com/kushagrasinghx/BitChord), juga GPL-3.0 |
| "Atau versi lebih baru" | Tidak ditemukan, jadi dianggap hanya versi 3 |
| Bisa dibangun dari kode publik? | **Tidak** |

### Bagian tertutup di Zenith

`settings.gradle.kts` (baris 27–33) mewajibkan modul `private/applemusicblur`, yang di komentarnya disebut *closed-source*, dan menghentikan build kalau modul itu tidak ada. Repositori modulnya tidak bisa diakses publik.

Modul itu ditautkan ke aplikasi yang memuat kode GPL-3.0 dari BitChord. GPL-3.0 mewajibkan kode sumber lengkap untuk aplikasi yang dibagikan, jadi ini kemungkinan melanggar lisensi BitChord. Kalau suatu saat kamu mau mengambil kode dari Zenith:

- jangan ambil apa pun yang bergantung pada modul itu,
- utamakan mengambil dari BitChord atau proyek asal lainnya langsung.

### Komponen yang dipakai Zenith

| Komponen | Lisensi | Boleh dipakai di proyek GPL-3.0? |
|---|---|---|
| NewPipeExtractor | GPL-3.0 | Ya |
| innertubex (Metrolist) | GPL-3.0 | Ya |
| Mochy-Music | GPL-3.0 | Ya |
| librempeg | GPL-3.0 atau lebih baru | Ya |
| Mornye | LGPL-3.0 | Ya |
| Dekoder DST | LGPL-2.1 atau lebih baru | Ya |
| am-lyrics | MPL-2.0 | Ya |
| Media3 | Apache-2.0 | Ya |
| signalsmith-stretch, open-unmix, beat_this | MIT | Ya |
| Jetpack_SF_Symbols | Kode MIT, **gambar ikonnya milik Apple** | **Tidak.** Ikon SF Symbols tidak boleh dipakai di luar platform Apple |
| artwork.boidu.dev, apple-music-animated-artworks | **Tidak ada lisensi** | **Tidak.** Tanpa lisensi berarti semua hak dipegang pembuatnya |
| Google Cast / Play Services | Proprietary | **Hindari.** Bertentangan dengan syarat kode sumber GPL |

Sonara tidak memakai satu pun komponen di tabel ini.

## Teknologi Sonara

| Bagian | Teknologi | Lisensi | Catatan |
|---|---|---|---|
| Kerangka aplikasi | Tauri 2 | Apache-2.0 atau MIT | Satu kode untuk Linux, Windows, Android |
| Antarmuka | Svelte 5, Vite, TypeScript | MIT, MIT, Apache-2.0 | Vite dan TypeScript hanya alat build |
| Ikon | Lucide | ISC | Pengganti SF Symbols |
| Huruf | Figtree | OFL-1.1 | Boleh dibundel, tidak boleh dijual terpisah |
| Dekoder audio | symphonia | MPL-2.0 | Perubahan pada berkas symphonia harus dibuka; saat ini tidak ada |
| Keluaran audio | cpal | Apache-2.0 | Cocok dengan GPL-3.0, tidak dengan GPL-2.0 |
| Resampling | rubato | MIT atau Apache-2.0 | |
| Tag lagu lokal | lofty | MIT atau Apache-2.0 | |
| Basis data | rusqlite, SQLite | MIT, domain publik | |
| Jaringan | ureq, rustls, ring | MIT/Apache-2.0, Apache-2.0/ISC/MIT, Apache-2.0 dan ISC | |
| Sertifikat akar | webpki-roots | CDLA-Permissive-2.0 | Berlaku untuk data, bukan kode |
| Kontrol media desktop | souvlaki | MIT | MPRIS dan SMTC |
| Kontrol media Android | MediaSession bawaan Android, AndroidX | Apache-2.0 | Tanpa Google Play Services |

Yang berasal dari sistem, tidak dibuat proyek ini:

- **WebKitGTK** (Linux) berlisensi LGPL dan dipasang dari distro.
- **WebView2 Runtime** (Windows) proprietary, tetapi sudah menjadi bagian Windows 11 dan tidak kita bundel. Yang ikut hanya `WebView2Loader`, berlisensi BSD-3-Clause.
- **Android SDK dan NDK** memakai ketentuan Google. Hanya dipakai saat build, dan kamu harus menyetujuinya sendiri.

Parameter klien YouTube diambil dari [yt-dlp](https://github.com/yt-dlp/yt-dlp) (Unlicense).

### Pilihan lain yang dipertimbangkan

| Pilihan | Lisensi | Kenapa tidak dipakai |
|---|---|---|
| Slint | GPL-3.0, bebas royalti bersyarat, atau komersial | Cocok lisensinya, tetapi efek kaca dan lirik animasi jauh lebih mudah di web |
| Dioxus, egui | MIT atau Apache-2.0 | Dukungan Android belum sematang Tauri |
| rustypipe | GPL-3.0 | Rilis terakhir April 2025 |

## Kewajiban saat merilis

1. Sertakan `LICENSE` dan `THIRD-PARTY-LICENSES.html`. Keduanya sudah diatur di `src-tauri/tauri.conf.json`.
2. Sediakan kode sumber yang persis sama dengan versi yang dibagikan, misalnya tag Git per rilis.
3. Jalankan `cargo deny check` dan `npm run licenses` setiap kali dependensi berubah.
4. Pertahankan pemberitahuan hak cipta milik orang lain.
5. Jangan menambah pustaka proprietary seperti Cast SDK atau Firebase.

`THIRD-PARTY-LICENSES.html` dibuat dari paket yang benar-benar dirilis. Beberapa paket tidak menyertakan berkas lisensinya; untuk itu yang dicantumkan adalah nama lisensi dan tautan sumbernya.

## Risiko di luar lisensi kode

- **Ketentuan layanan YouTube.** Seperti Zenith, Sonara mengakses YouTube Music lewat antarmuka yang tidak resmi. Ketentuan YouTube membatasi akses semacam ini. Akibatnya bisa berupa fitur yang tiba-tiba berhenti atau permintaan penghapusan, dan Play Store kemungkinan menolaknya. Sonara tidak memecahkan DRM, tidak mengunduh lagu, dan tidak memakai akun.
- **Kalau mau aman untuk toko aplikasi,** bangun versi yang hanya memutar berkas lokal: `npx tauri build -- --no-default-features`.
- **Merek dagang.** GPL tidak memberi hak atas nama. Jangan memakai nama atau logo Zenith, YouTube, atau Apple Music. Nama "Sonara" belum dicek di basis data merek.
- **Nama Sonara tidak unik.** Beberapa pemutar musik lain di GitHub memakai nama yang sama, antara lain `mdimasa04/sonara` (YouTube Music untuk Android, Windows, macOS, Linux), `sannnproject/Sonara-Music`, `akshit552/Sonara`, `kaungset03/sonara`, dan `Adil-Ijaz7/SonaraMusicPlayer`. ID aplikasi `dev.sonara.player` belum terpakai di Play Store saat dicek 24 Desember 2026. Pertimbangkan nama pembeda sebelum merilis ke publik.
- **Lirik** diambil dari LRCLIB, layanan pihak ketiga. Hak cipta lirik tetap milik penciptanya.
