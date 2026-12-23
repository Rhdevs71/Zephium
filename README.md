<div align="center">
  <img src="assets/brand/basunanda-icon.png" width="128" height="128" alt="Basunanda" />
  <h1>Basunanda</h1>

  <p><strong>Browser dan ruang kerja mandiri — penjaga di atas kepala<br />saat kamu menjelajah dan agent-mu bekerja.</strong></p>

  <p>
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MPL--2.0-blue" alt="License: MPL-2.0" /></a>
    <img src="https://img.shields.io/badge/platform-Windows%20%7C%20macOS-lightgrey" alt="Platforms: Windows and macOS" />
    <img src="https://img.shields.io/badge/bahasa-Indonesia%20%2B%2013%20lainnya-gold" alt="Bahasa Indonesia dan 13 bahasa lain" />
  </p>
</div>

<p align="center">
  <img src="assets/brand/basunanda-wallpaper.png" alt="Wallpaper Basunanda: caping emas di atas malam indigo" width="960" />
</p>

## Filosofi nama

**Basunanda** diambil dari **Caping Basunanda**, pusaka Gatotkaca dalam pewayangan:
caping sakti yang melindunginya dari panas terik dan hujan tanpa menghalangi
pandangannya. Itulah janji aplikasi ini — perlindungan yang selalu di atas
kepalamu saat menjelajah web, mengerjakan tugas, dan membiarkan agent bekerja,
sementara kamu tetap memegang kendali dan kunci izinnya.

Identitas visualnya lahir dari filosofi yang sama. Ikon Basunanda bukan
caping petani harfiah, melainkan tiga unsur yang menyatu:

- **Lengkung payung pelindung** — Caping Basunanda yang tak tampak wujudnya,
  membungkus dari atas dan menyapu jadi orbit: perlindungan dari panas dan
  hujan (pelacak, iklan, ancaman) tanpa menghalangi pandangan.
- **Globe** — dunia web yang dijelajahi, dibungkus lengkung pelindung itu
  sehingga langsung terbaca sebagai logo browser.
- **Bintang segi delapan** di pusat globe, berinti merah delima — bintang
  Kotang Antakusuma: pendirian teguh ke segala penjuru mata angin, dengan
  kamu sebagai pusatnya.

Emas di atas malam indigo, gading untuk bintang. Tema bawaan UI —
permukaan, sidebar, aksen, dan tab baru — mengikuti palet itu di mode terang
maupun gelap, dan wallpaper bawaan tab baru menampilkan lengkung payung dan
bintang yang sama di atas gunungan dan kawung yang halus.

## Apa itu Basunanda

Basunanda adalah **adaptasi mandiri** dari browser
[Zephium](https://github.com/zephium-browser/Zephium), dikembangkan sebagai
sistem tersendiri: bukan sekadar ganti nama. Ia dibangun dengan Rust di atas
engine web bawaan sistem operasi (WebView2 di Windows, WebKit di macOS),
bukan fork Chromium atau Firefox, sehingga ringan — unduhan sekitar 30 MB.

Tidak ada akun Basunanda dan tidak ada AI hosted bawaan. Fitur agent berjalan
dengan API key milikmu sendiri (BYOK) atau model lokal.

## Fitur

### Menjelajah

- **Shields ala Brave** — pemblokir iklan dan pelacak berbasis `adblock-rust`
  dengan daftar EasyList, EasyPrivacy, dan uBlock Origin; blokir elemen dengan
  picker, keybind `Ctrl+Shift+X`, dan menu klik kanan.
- **Tab samaran** — tombol tab privat langsung di area tab; sesi anonim
  terpisah, tidak masuk riwayat, sesi, atau daftar baru ditutup.
- **Terjemahan otomatis** — halaman berbahasa lain dari bahasa browser
  menawarkan terjemahan lewat popup; teks hanya dikirim ke layanan setelah
  kamu menyetujui, dan tampilan asli bisa dikembalikan.
- **Audio-only** — matikan video, dengarkan suaranya saja; segmen video
  dibuang sebelum decode untuk menghemat memori dan bandwidth.
- **Picture-in-Picture** — termasuk kembali ke tab dan auto-PiP saat pindah
  aplikasi.
- **Unduhan yang sopan** — pilihan *Allow once* vs *Always allow* per situs,
  bisa dicabut; dukungan extension download manager seperti IDM dan MDM lewat
  native messaging.
- **Extension Chrome** — instalasi dari Chrome Web Store dengan peninjauan
  izin; izin opsional diberikan eksplisit lewat manajer extension.
- **File lokal** — dokumen HTML lokal dibuka lewat handoff OS atau diketik di
  address bar, dengan grant satu file satu view.

### Ruang kerja

- **Work** — kanvas tempat agent mengerjakan tugas di depan mata: membaca
  situs, membandingkan, menyusun jawaban, dengan langkah yang terlihat.
- **Spaces, profil, pinned tab, folder tab, split view** — sidebar vertikal
  yang bisa disembunyikan dan muncul dari tepi kiri, termasuk saat fullscreen.
- **Tasks, notes, time tracking** — satu klik dari tab yang sedang dibuka.
- **Install situs sebagai app** — jadikan situs seperti YouTube shortcut di
  Desktop dan Start Menu; klik langsung membuka situs itu.
- **Tab tidur hemat memori** — tab latar yang lama tidak aktif benar-benar
  dibuang view-nya dan bangun saat dipilih.

### Kostumisasi khas Basunanda

- **Tema Basunanda** bawaan: emas caping dan merah delima di atas indigo
  malam; kertas gading hangat di mode terang. Preset lain tetap tersedia.
- **Wallpaper tab baru** Basunanda (lengkung payung dan bintang segi delapan
  di atas malam indigo) sebagai bawaan,
  gradien lain, langit, atau gambar pilihanmu sendiri.
- Aksen cepat satu ketuk, density termasuk spacious, tombol extension terpin
  yang bisa disembunyikan, samaran label tab privat, dan **Bahasa Indonesia**
  sebagai bahasa antarmuka.

### Keamanan dan privasi

- Tab web tidak pernah menerima bridge IPC privileged; UI privileged terpisah
  dari konten yang tidak dipercaya.
- Profil terisolasi; sesi privat memakai partisi ephemeral sendiri.
- Izin situs, unduhan, dan extension selalu eksplisit dan bisa dicabut.
- Tidak ada telemetry first-party; tidak ada akun dan tidak ada sign-in —
  sesi yang ditinggalkan build lama dihapus saat startup; secret disimpan
  di vault OS.
- Update hanya dari channel fork ini, tidak lagi dari upstream.

## Arah berikutnya

Basunanda sedang menuju sistem agent mandiri: Agent Host pendamping dengan
tingkatan mode izin (dari apa-apa minta izin sampai full akses lepas),
konektivitas Tailscale, MCP browser dan MCP memory, serta editor coding di tab
Workspace.

## Lisensi dan atribusi

Basunanda adalah adaptasi dari **Zephium** dan **bukan rilis resmi Zephium**.
Kode upstream berlisensi **Mozilla Public License 2.0**; teks lisensi lengkap
ada di [LICENSE](LICENSE), file MPL yang dimodifikasi tetap MPL, dan kode
sumber tersedia di repositori ini. Atribusi upstream, vendor fork, daftar
filter (CC BY-SA 3.0 / GPL-3.0), dan lisensi dependency dipertahankan apa
adanya — lihat halaman About → Lisensi di dalam aplikasi.

## Membangun dari sumber

Toolchain dipin: Rust 1.95.0, Node 24.18.0, pnpm 11.17.0.

```sh
pnpm install --frozen-lockfile
pnpm --dir frame run check
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Windows dan macOS didukung setara; Linux belum didukung sebagai platform
rilis. Aturan kontribusi ada di [CONTRIBUTING.md](CONTRIBUTING.md) dan
[AGENTS.md](AGENTS.md).
