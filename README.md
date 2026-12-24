# Sonara

Pemutar musik untuk Linux, Windows, dan Android. Mesin audionya ditulis dengan Rust, antarmukanya dengan Svelte, dan keduanya disatukan oleh Tauri 2.

Sonara terinspirasi dari [Zenith](https://github.com/rezapranata089-bit/Zenith), tetapi ditulis dari nol: tidak ada kode, nama, atau ikon Zenith di dalamnya. Proyek ini tidak berafiliasi dengan Zenith, YouTube, atau Google.

## Yang sudah ada

- Beranda, jelajah, pencarian, album, playlist, dan halaman penyanyi dari YouTube Music, tanpa akun
- Lagu dari folder sendiri, lengkap dengan tag dan sampulnya
- Sambungan antarlagu tanpa jeda, crossfade, ekualiser 10 pita, dan penyamaan kekerasan suara
- Lirik yang mengikuti lagu (LRCLIB)
- Antrean yang bisa diatur, acak, ulang, radio lagu serupa, dan pengatur waktu tidur
- Pustaka lokal: lagu disukai, playlist, riwayat
- Kontrol media sistem: MPRIS di Linux, SMTC di Windows, notifikasi di Android
- Tema gelap dan terang, 8 warna aksen, bahasa Indonesia dan Inggris

## Yang belum ada dibanding Zenith

Masuk akun Google, unduhan, Automix, Listen Together, Spotify Canvas, Discord, Cast, pengubah tempo, dan sumber lossless. Beberapa di antaranya sengaja ditunda karena alasan lisensi; lihat [docs/LISENSI.md](docs/LISENSI.md).

## Menjalankan saat mengembangkan

Perlu Rust 1.95+, Node 22.12+, dan di Linux juga WebKitGTK 4.1 serta ALSA.

```bash
npm install
npx tauri dev
```

Untuk melihat antarmukanya saja di browser, dengan data contoh: `npm run dev`.

## Membangun

| Target | Perintah | Hasil |
|---|---|---|
| Linux | `npx tauri build --bundles deb,rpm` | `target/release/bundle/` |
| Windows, dari Windows | `npx tauri build` | Pemasang NSIS di `target/release/bundle/` |
| Windows, dari Linux | `scripts/build-windows.sh` (perlu Docker) | `dist-windows/` |
| Android | `scripts/build-android.sh` (perlu Docker) | `dist-android/` |

GitHub Actions di `.github/workflows/build.yml` membangun ketiganya.

**Android.** Buat dulu image-nya sesuai petunjuk di `docker/android.Dockerfile`; di situ kamu diminta menyetujui lisensi Android SDK. APK ditandatangani kunci debug sampai kamu membuat `src-tauri/gen/android/keystore.properties`:

```properties
storeFile=/lokasi/rilis.jks
storePassword=...
keyAlias=...
keyPassword=...
```

**Tanpa YouTube.** Tambahkan `-- --no-default-features` pada perintah build untuk versi yang hanya memutar berkas lokal.

## Memeriksa

```bash
cargo test --workspace
cargo clippy --workspace --all-targets
npm run check
cargo deny check
```

Tes yang memakai jaringan dijalankan terpisah:

```bash
cargo test -p sonara-core --test jaringan -- --ignored
```

## Susunan kode

| Folder | Isi |
|---|---|
| `crates/audio` | Dekode, resampling, ekualiser, crossfade, dan keluaran suara |
| `crates/core` | YouTube Music, lirik, pemindai lagu lokal, basis data, antrean |
| `crates/media-session` | Plugin Tauri untuk layanan dan notifikasi media Android |
| `src-tauri` | Aplikasi Tauri yang menghubungkan semuanya |
| `ui` | Antarmuka Svelte |

## Lisensi

[GPL-3.0-only](LICENSE). Lisensi pihak ketiga ada di [THIRD-PARTY-LICENSES.html](THIRD-PARTY-LICENSES.html), dan hasil riset lengkapnya di [docs/LISENSI.md](docs/LISENSI.md).

YouTube Music diakses lewat antarmuka tidak resmi yang bisa berubah atau berhenti kapan saja. Baca bagian risikonya di riset lisensi sebelum membagikan aplikasi ini.
