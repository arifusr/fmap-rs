# fmap-rs: Freeplane CLI & Graph Engine (Rust + LadybugDB)

Reimplementasi utilitas CLI `fmap` dari Node.js ke **Rust murni (Native)** dengan mesin database graf **LadybugDB (`lbug`)**.

## 🚀 Keunggulan Versi Rust

1. **Ukuran Binary Sangat Ramping**:
   - Versi Node.js SEA sebelumnya: **~150 MB**
   - Versi Rust Release: **~25 MB** (turun >80%, termasuk font canvas grafis)
2. **Startup Time Instan**: Eksekusi sub-milidetik (<10ms) tanpa overhead inisialisasi V8 / runtime Node.js.
3. **Database Graf Native**: Murni menggunakan **LadybugDB** dengan Cypher query engine untuk traversal pohon, pathfinding, dan manipulasi node.
4. **Full Parity dengan Format FreeMind / Freeplane**:
   - Mendukung format standar `.mm` (FreeMind XML) untuk ekspor, impor, dan migrasi data.
   - Outliner Tree View dengan box-drawing Unicode.
   - Mindmap 2D Canvas Terminal (gaya DOS) dan **canvas grafis high-resolution**.
   - Interactive Terminal UI (TUI) berbasis `ratatui` + `crossterm`, dengan
     dukungan gambar **sixel / kitty / iTerm2** lewat `ratatui-image`.

---

## 📂 Struktur Proyek

```text
fmap-rs/
├── Cargo.toml
├── install.sh               # Installer Linux (unduh binary dari GitHub Releases)
├── README.md
├── assets/
│   ├── DejaVuSansMono.ttf   # Font monospace yang di-embed untuk canvas grafis
│   └── DejaVu-LICENSE.txt
├── scripts/
│   └── build-release.sh     # Build, strip, dan paketkan aset rilis
└── src/
    ├── main.rs              # Main entry point & CLI command dispatcher
    ├── cli/
    │   └── mod.rs           # Definisi argumen & subcommands (Clap v4)
    ├── model.rs             # Model data (MindMap, MapNode, TreeNode)
    ├── parser/
    │   ├── mod.rs
    │   └── freemind.rs      # Parser & Serializer XML FreeMind (.mm)
    ├── formatter/
    │   ├── mod.rs
    │   ├── tree_view.rs     # Visualisasi Outliner Tree terminal
    │   ├── map_canvas.rs    # Layout + visualisasi 2D DOS-style (ASCII)
    │   └── map_image.rs     # Renderer RGBA high-resolution untuk canvas grafis
    ├── storage/
    │   ├── mod.rs
    │   └── ladybug.rs       # Adapter LadybugDB & Cypher graph queries
    └── tui/
        ├── mod.rs
        └── interactive.rs   # Interactive TUI (Ratatui multi-panel + scroll)
```

---

## 📦 Instalasi

### Cara cepat (Linux x86_64 / aarch64)

```bash
curl -fsSL https://raw.githubusercontent.com/arifusr/fmap-rs/main/install.sh | bash
```

Installer akan mengunduh `fmap-linux-<arsitektur>.tar.gz` beserta checksum
SHA-256 dari GitHub Releases, memverifikasi integritasnya, lalu memasang binary
ke `~/.local/bin/fmap`.

Pasang secara global ke `/usr/local/bin` (memakai `sudo` bila perlu):

```bash
curl -fsSL https://raw.githubusercontent.com/arifusr/fmap-rs/main/install.sh | bash -s -- --system
```

Pasang versi rilis tertentu:

```bash
curl -fsSL https://raw.githubusercontent.com/arifusr/fmap-rs/main/install.sh | bash -s -- --version v1.9.2
```

Hapus instalasi:

```bash
curl -fsSL https://raw.githubusercontent.com/arifusr/fmap-rs/main/install.sh | bash -s -- --uninstall
```

Atau jalankan langsung dari repo:

```bash
./install.sh --help
```

> **Catatan**: installer membutuhkan aset rilis yang sudah dipublikasikan di
> repo ini. Workflow `.github/workflows/release.yml` membuat
> `fmap-linux-x86_64.tar.gz` + `.sha256` secara otomatis saat tag `v*` di-push.
> Saat ini workflow hanya membangun x86_64; arsitektur aarch64 memerlukan aset
> rilis terpisah.

---

## ⚡ Panduan Menjalankan

### 1. Kompilasi
```bash
cargo build --release
```
Binary executable akan berada di `./target/release/fmap`.

### 2. Perintah CLI Utama

```bash
# Bantuan
./target/release/fmap --help

# Daftar mindmap tersimpan
./target/release/fmap map list

# Buat mindmap baru
./target/release/fmap map create "Rencana Sistem" --root "Arsitektur Inti"

# Tambah cabang baru
./target/release/fmap node add <map_id> <parent_id> "Nama Cabang"

# Geser urutan node di antara saudaranya
./target/release/fmap node up <map_id> <node_id>
./target/release/fmap node down <map_id> <node_id>

# Tampilkan struktur pohon outliner
./target/release/fmap view <map_id>

# Tampilkan kanvas 2D DOS terminal
./target/release/fmap canvas <map_id>

# Simpan canvas sebagai PNG high-resolution
./target/release/fmap canvas <map_id> --image peta.png

# Buka TUI Interaktif (tekan v untuk beralih Canvas/Tree, q untuk keluar)
./target/release/fmap ui <map_id>

# Buka langsung di canvas grafis sixel (paksa protokol bila auto-deteksi salah)
./target/release/fmap ui <map_id> --canvas --graphics sixel
./target/release/fmap ui <map_id> --canvas --graphics kitty --cell-size 8x16

# Ekspor ke FreeMind XML (.mm)
./target/release/fmap map export <map_id> -o peta.mm

# Impor dari file .mm
./target/release/fmap map import peta.mm -t "Peta Impor"

# Pencarian teks node
./target/release/fmap search "kata_kunci"

# Buat arrow link terarah dari satu node ke node lain
./target/release/fmap link add <map_id> <source_node_id> <target_node_id>

# Hapus arrow link terarah
./target/release/fmap link rm <map_id> <source_node_id> <target_node_id>
```

Arrow link dari format FreeMind/Freeplane `.mm` ikut diimpor dan diekspor. Di mode
2D Canvas ASCII, arrow link digambar sebagai garis ortogonal bermata panah
(`▶`/`◀`) dan diwarnai magenta; di mode grafis, arrow link menjadi kurva halus
berwarna pink dengan arrowhead. Garis yang melewati kotak node akan
"tersembunyi" di belakang label agar teks tetap utuh. Di TUI, panel info juga
menampilkan arrow link keluar dan masuk untuk node terpilih. Tekan `r` untuk
membuat link dari node terpilih (masukkan ID target), atau `x` untuk menghapus
link keluar ke ID target tersebut.

### Canvas Grafis (Sixel / Kitty / iTerm2)

Mode Canvas 2D punya dua renderer:

- **Grafis high-resolution** — node digambar sebagai kartu rounded dengan border
  berwarna per level, konektor pohon berupa kurva bezier, arrow link berwarna
  pink, selection glow, dan teks anti-aliased memakai font DejaVu Sans Mono yang
  di-embed (tidak butuh font sistem). Ditampilkan lewat `ratatui-image` dengan
  protokol **sixel**, **kitty**, atau **iTerm2**.
- **ASCII** — renderer karakter lama, selalu tersedia sebagai fallback.

Deteksi protokol dilakukan dari environment (`TERM`, `TERM_PROGRAM`,
`KITTY_WINDOW_ID`, `LC_TERMINAL`) tanpa melakukan query stdin, sehingga tidak ada
risiko keypress pertama "tertelan". Jika auto-deteksi keliru, paksa dengan
`--graphics` (opsi ini otomatis membuka mode canvas, jadi `--canvas` opsional):

```bash
fmap ui <map_id> --graphics sixel
fmap ui <map_id> --graphics kitty
fmap ui <map_id> --graphics iterm2
fmap ui <map_id> --graphics halfblocks   # fallback blok setengah
fmap ui <map_id> --graphics ascii        # mulai dari ASCII
fmap ui <map_id> --graphics kitty --zoom 1.5   # mulai zoom 150%
```

Ukuran sel font yang dipakai renderer bisa diatur lewat `--cell-size WxH`.
Default-nya dideteksi otomatis dari ukuran window terminal (lewat `TIOCGWINSZ`,
tanpa query stdin) supaya gambar mengisi panel kiri; bila terminal tidak
melaporkan ukuran piksel, fallback ke `9x18`. Deteksi ini penting untuk
sixel/kitty/iTerm2 karena gambar ditempatkan dalam piksel, bukan sel karakter.
Di dalam TUI, tekan `g` untuk beralih antara renderer grafis dan ASCII kapan
saja; judul panel menunjukkan protokol dan level zoom yang aktif. `--graphics
auto` (default) akan memilih grafis bila terminal terdeteksi mendukung, dan
jatuh ke ASCII bila tidak.

Di mode grafis, zoom bisa diubah langsung dengan `+`/`=` (zoom in) dan
`-`/`_` (zoom out) dengan rentang 50%–400%; `0` mereset pan dan zoom. Zoom
dirender ulang dari layout vektor, jadi teks dan garis tetap tajam (bukan
sekadar memperbesar bitmap). Nilai awal bisa diberikan lewat `--zoom 0.5..4.0`.

Catatan terminal:

- **VS Code** (termasuk Codespaces) mendukung sixel/iTerm2 hanya jika
  `"terminal.integrated.enableImages": true` dan renderer terminal memakai
  WebGL. Setelan ini nonaktif secara default, jadi mode `auto` sengaja memakai
  **halfblocks** agar canvas tetap terlihat. Setelah images diaktifkan, pilih
  `--graphics sixel` atau `--graphics iterm2`.
- **tmux** hanya meneruskan sixel/kitty jika passthrough diaktifkan; jika tidak,
  gunakan `--graphics halfblocks` atau biarkan ASCII.
- Terminal yang mendukung sixel tetapi tidak mengiklankannya di `TERM`
  (mis. sebagian `xterm`) perlu `--graphics sixel`.
- `fmap canvas <map_id> --image peta.png` memakai renderer grafis yang sama untuk
  menghasilkan PNG high-resolution, berguna untuk verifikasi atau dokumentasi.

### Editor di TUI

TUI juga bisa dipakai untuk mengubah isi peta tanpa keluar ke CLI:

| Key | Fungsi |
| --- | --- |
| `v` | Beralih Tree View ↔ 2D Canvas |
| `g` | Beralih renderer canvas: grafis ↔ ASCII |
| `+` / `=` | Zoom in canvas grafis |
| `-` / `_` | Zoom out canvas grafis |
| `←` / `↑` / `↓` / `→` | Sorot node tetangga |
| `Space` | Lipat / buka subtree node terpilih |
| `0` | Reset posisi pan dan zoom canvas |
| `PgUp` / `PgDn` | Scroll panel detail node |
| `c` | Tambah child di bawah node terpilih |
| `s` | Tambah sibling (saudara) dari node terpilih |
| `Shift+↑` / `Shift+↓` | Geser node naik / turun di antara saudaranya |
| `e` | Edit teks node terpilih (prefill teks lama) |
| `n` | Edit catatan node terpilih |
| `Del` / `Shift+D` | Hapus node beserta seluruh subtree-nya (dengan konfirmasi) |
| `r` / `x` | Tambah / hapus arrow link |

Navigasi memakai tombol panah (`←↑↓→`); WASD dan hjkl tidak lagi dipakai agar `s`
bisa digunakan untuk sibling. Urutan sibling selalu ditampilkan dari yang paling
lama di atas ke yang paling baru di bawah, baik di Tree View maupun 2D Canvas;
urutan ini bisa diubah manual lewat `Shift+↑`/`Shift+↓` atau perintah CLI
`node up`/`node down`. Dialog input mendukung `←/→`, `Home/End`,
`Backspace`, dan `Delete` untuk mengedit teks. `Enter` menyimpan, `Esc`
membatalkan. Root node tidak bisa dihapus dan tidak punya sibling. Setelah setiap
perubahan, peta dimuat ulang otomatis dan pesan status singkat muncul di bar
bantuan. Catatan yang berisi beberapa baris akan ditampilkan sebagai satu baris
saat diedit dan disimpan kembali sebagai satu baris.

