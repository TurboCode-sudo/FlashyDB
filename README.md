<p align="center">
  <img src="assets/flashydb-banner.svg" alt="FlashyDB — Fast, native, zero-Chromium liquid-glass database client in Rust" width="100%" />
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-Edition_2024-0F172A?style=flat-square&logo=rust&logoColor=F8FAFC" alt="Rust Edition 2024" /></a>
  <a href="#features"><img src="https://img.shields.io/badge/UI-eframe_0.38_%2F_WGSL_Water_Shader-0284C7?style=flat-square" alt="UI eframe 0.38 WGSL Water Shader" /></a>
  <a href="#databases"><img src="https://img.shields.io/badge/Databases-Postgres_%7C_MySQL_%7C_SQLite-4F46E5?style=flat-square" alt="Databases" /></a>
  <a href="#security-architecture"><img src="https://img.shields.io/badge/Vault-Argon2id_%2B_XChaCha20--Poly1305-059669?style=flat-square" alt="Encrypted Vault" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-334155?style=flat-square" alt="MIT License" /></a>
</p>

<p align="center">
  A lightweight, native desktop database client built in Rust with a custom pure-WGSL water-drop refraction shader, pure-Rust TLS, encrypted credential storage, and zero browser runtime.
</p>

---

## Why FlashyDB

Most modern database tools bundle an entire Chromium browser just to show tables and run SQL. FlashyDB compiles to a single native binary using `eframe`/`egui` + `wgpu`, renders custom per-pixel optical refraction and liquid waves directly on the GPU in WGSL (`src/water_shader.rs`), and rasterizes crisp vector SVG icons with `resvg` + `tiny-skia`. No Electron, no WebView, no heavy background processes, and no stray console window in release builds on Windows.

## Features

- **WGSL Liquid Glass & Water-Drop Optics** — Custom GPU fragment shader (`src/water_shader.rs`) powered by `eframe::egui_wgpu` with calm domain-warped liquid waves, optical blur, Snell-style refraction, RGB chromatic dispersion, Fresnel rims, and focused caustics. All main non-modal panels render in a single unified `mode 3` SDF pass so adjacent panels fuse seamlessly via a smooth `smin` metaball liquid bridge as your cursor moves between them.
- **Frameless Native Window & Animations** — Decorated-free window with `4x` multisampling and feathered tessellation, native Windows 11/10 rounded corners synced to the active theme border (`DwmSetWindowAttribute` with `CreateRoundRectRgn` fallback), alpha-transparent rounded corners on Linux, right-side window controls (Maximize / Minimize / Close), fluid hover/press animations, and animated modals.
- **Dynamic Theme-Reactive Logo & Vector Icons** — Crisp custom SVG icons rasterized at runtime via `resvg` 0.51.0 and `tiny-skia` 0.12.0 (`src/icons.rs`). The minimalist FlashyDB squircle logo (`show_logo`) dynamically adapts its palette to the active theme in real time.
- **Themes and Styles** — Choose from 48 color palettes in **Themes**. Use **Styles** to switch between the original **Standard** appearance and **Liquid Glass** on Linux and Windows.
- **Connection Manager** — Create, edit, delete, and test PostgreSQL, MySQL/MariaDB, and SQLite connections simultaneously with SSL mode configuration and native CA certificate picking via `rfd`.
- **Database Navigator** — Browsable `Connection -> Database -> Schema -> Tables / Views / Indexes -> Columns` tree with `PK` / `FK` / `NULL` / `NN` badges and manual Refresh.
- **Multi-Tab SQL Editor & Keyboard Autocomplete** — Independent SQL tabs with per-tab active connection/schema binding, syntax highlighting (automatically skipped for very large scripts > 25 KB to keep typing instant), line numbers, `Ctrl+Enter` execution, Run Selection, open/save `.sql`, integrated Console / History pane, and full keyboard autocomplete (**Arrow keys** to navigate, **Tab / Enter** to accept and keep caret focus, **Esc** to close).
- **Virtualized Data Grid & Smart Filter** — Tabbed `Data | DDL | Properties` view with virtualized row rendering (`ScrollArea::show_rows`) and truncated cell previews so large result sets stay smooth and responsive. Pagination (`100` / `500` / `1000` rows), clickable sort headers, inline editing (Primary Key with SQLite `rowid` fallback), and transactional staging with **Preview SQL**, **Commit**, and **Rollback**.
  - **Smart Filter Bar**: type plain text (e.g. `Antos`) to search case-insensitively across every column live, use numeric shorthand (e.g. `>10`, `<=5`, `!=0`) across numeric columns, or enter a full SQL `WHERE` expression (`name LIKE '%Antos%'`). Full pasted `SELECT ... FROM ... WHERE ...` queries have their condition extracted automatically.
- **Export** — Export query results and table data to CSV or JSON.
- **Session Persistence** — Automatically saves and restores connections, open SQL tabs, active connection/schema per tab, query history, selected theme and style, and grid settings via `session.json`.

## Databases

All database drivers run on `tokio` 1.55.0 through `sqlx` 0.9.1 with pure-Rust `rustls` TLS (`tls-rustls`), removing OpenSSL runtime friction for database connections:

| Engine | TLS | Notes |
| --- | --- | --- |
| **PostgreSQL** | Pure-Rust `rustls` | Optional CA certificate picker |
| **MySQL / MariaDB** | Pure-Rust `rustls` | Optional CA certificate picker |
| **SQLite** | Local file | Inline editing with `rowid` fallback |

## Architecture

```mermaid
flowchart LR
    UI["Native UI<br/>eframe 0.38.1 / egui"] --> Shader["WGSL Water-Drop Shader<br/>src/water_shader.rs + src/glass.rs"]
    UI --> Themes["48 Themes & 2 Styles<br/>src/theme.rs + src/style.rs"]
    UI --> Icons["Vector SVG Engine<br/>resvg 0.51 + tiny-skia"]
    UI --> App["App State<br/>src/app.rs"]

    App --> DB["Async DB Layer<br/>sqlx 0.9.1 + tokio"]
    DB --> PG["PostgreSQL"]
    DB --> MY["MySQL / MariaDB"]
    DB --> SL["SQLite"]
    DB -.-> TLS["Pure-Rust TLS<br/>rustls"]

    App --> Vault["Encrypted Vault<br/>flashydb.vault"]
    Vault -.-> Crypto["Argon2id +<br/>XChaCha20-Poly1305"]

    App --> Session["Session Store<br/>session.json"]
```

## Security Architecture

FlashyDB stores database passwords separately from `session.json` inside an encrypted local container (`flashydb.vault`) located in your platform config directory (`directories::ProjectDirs::from("dev", "flashydb", "FlashyDB")`):

- **Container format** — Custom `FDBVLT01` binary header (50 bytes: 8-byte magic, 1-byte version, 1-byte unlock mode flag, 16-byte random salt, 24-byte random nonce).
- **Authenticated encryption** — `XChaCha20-Poly1305` AEAD with the full 50-byte header bound as Additional Authenticated Data (AAD), preventing header tampering and mode downgrades.
- **Key derivation & protection** — Master Password mode derives a 32-byte key with `Argon2id` (`argon2` 0.5). Alternatively, a local keyfile (`flashydb.key`) can be used for automatic unlock.
- **Atomic writes & memory hygiene** — Vault, keyfile, and session updates are written atomically (with `0600` permissions on Unix). Secret key material is wrapped with `zeroize` (`Zeroizing<[u8; 32]>`) so keys are wiped when dropped.

## Choosing a style

**Styles** sits next to **Themes**. Standard keeps the original water-drop rendering. Liquid Glass uses a wider five-sample blur of the animated app backdrop, a palette-derived tint, sharper edge reflections and deeper shadows. Editor and grid surfaces keep a quieter fill for reading text. The shader works inside FlashyDB and does not sample the desktop behind the window.

Both choices are saved independently in `session.json`. Sessions without a style start in Standard. The shared material settings live in `src/style.rs`.

## Built-in Themes (48)

Click **Themes** in the top bar to open the live preview grid. Themes are ordered **Light first (12), then Dark (36)** in `src/theme.rs`, and apply consistently across the WGSL liquid backdrop, glass slabs, SQL syntax highlighting, and data grids:

| Light Themes (12) | Dark Themes (36) |
| --- | --- |
| Light, Catppuccin Latte, Solarized Light, Nord Light, Ocean Breeze, Matcha, Sakura, Lavender Frost, Rose Pine Dawn, Paper, Peach Sorbet, Mint Frost | Dark, Tokyo Night, Catppuccin Mocha, Dracula, Nord, Gruvbox Dark, One Dark, Solarized Dark, Rose Pine, Everforest Dark, Kanagawa, Monokai Pro, GitHub Dark, Night Owl, SynthWave '84, Ayu Mirage, Material Ocean, Cobalt2, Horizon, Vesper, Midnight Aurora, Cyberpunk Neon, Sunset Glow, Palenight, Shades of Purple, Poimandres, Oxocarbon, Obsidian Gold, Emerald Night, Crimson Velvet, Deep Space, Arctic Abyss, Amber Dusk, Moonlight, Carbon Teal, Plum Twilight |

## Build and Run

### Prerequisites

- Rust stable toolchain (supports Edition 2024)
- Platform windowing libraries (Linux only; Windows requires no extra native packages beyond the Rust toolchain and MSVC Build Tools)

### Windows 10 / 11

```powershell
cargo build --release -j 2
.\target\release\flashydb.exe
```

Release builds use `windows_subsystem = "windows"`, so launching `flashydb.exe` opens directly without a console window.

### Linux (Wayland / X11)

On **Fedora**:

```bash
sudo dnf install pkg-config libxkbcommon-devel wayland-devel libX11-devel \
  libXcursor-devel libXrandr-devel libXi-devel fontconfig-devel gtk3-devel openssl-devel
cargo run --release
```

On **Ubuntu / Debian**:

```bash
sudo apt-get update
sudo apt-get install -y pkg-config libxkbcommon-dev libwayland-dev libx11-dev \
  libxcursor-dev libxrandr-dev libxi-dev libfontconfig1-dev libgtk-3-dev libssl-dev
cargo run --release
```

### Run Tests

```bash
cargo test --locked
```

## License

FlashyDB is released under the [MIT License](LICENSE). Copyright (c) 2026 FlashyDB Contributors.
