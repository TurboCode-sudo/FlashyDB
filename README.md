<p align="center">
  <img src="assets/flashydb-banner.svg" alt="FlashyDB — Fast, native, zero-Chromium liquid-glass database client in Rust" width="100%" />
</p>

<p align="center">
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-Edition_2024-0F172A?style=flat-square&logo=rust&logoColor=F8FAFC" alt="Rust Edition 2024" /></a>
  <a href="#features"><img src="https://img.shields.io/badge/UI-eframe_0.38_%2F_Liquid_Glass-0284C7?style=flat-square" alt="UI eframe 0.38 Liquid Glass" /></a>
  <a href="#databases"><img src="https://img.shields.io/badge/Databases-Postgres_%7C_MySQL_%7C_SQLite-4F46E5?style=flat-square" alt="Databases" /></a>
  <a href="#security-architecture"><img src="https://img.shields.io/badge/Vault-Argon2id_%2B_XChaCha20--Poly1305-059669?style=flat-square" alt="Encrypted Vault" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-334155?style=flat-square" alt="MIT License" /></a>
</p>

<p align="center">
  A lightweight, native desktop database client built in Rust with a custom Liquid Glass renderer, pure-Rust TLS, encrypted credential storage, and zero browser runtime.
</p>

---

## Why FlashyDB

Most modern database tools wrap an entire Chromium browser just to show tables and run SQL. FlashyDB compiles to a single native binary using `eframe`/`egui` and renders crisp vector SVG icons with `resvg` + `tiny-skia`. No Electron, no WebView, no heavy background processes.

## Features

- **Liquid Glass Interface** — Custom frosted-surface renderer in `src/glass.rs` with translucent panels, top specular rims, layered ambient mesh gradients, and a visual **Styles** preview popover covering 24 built-in dark and light themes.
- **Vector Icon System** — Crisp custom SVG icons rasterized at runtime via `resvg` 0.51.0 and `tiny-skia` 0.12.0 (`src/icons.rs`), with `assets/flashydb-logo.svg` embedded as the single source of truth for the topbar and OS window icon.
- **Connection Manager** — Create, edit, and test PostgreSQL, MySQL/MariaDB, and SQLite connections with SSL mode configuration and native CA certificate picking via `rfd`.
- **Database Navigator** — Browsable schema/table/object tree for inspecting databases, schemas, tables, and views.
- **Multi-Tab SQL Editor** — Independent SQL tabs with per-tab active connection and schema binding, syntax highlighting, line numbers, autocomplete, `Ctrl+Enter` execution, Run Selection, and integrated Console / History pane.
- **Data Grid & Safe Editing** — Tabbed `Data | DDL | Properties` view with pagination (`100` / `500` / `1000` rows), column sorting, `WHERE` filter bar, inline cell editing (Primary Key with SQLite `rowid` fallback), and a transactional staging buffer with **Preview SQL**, **Commit**, and **Rollback**.
- **Export** — Export query results and table data to CSV or JSON.
- **Session Persistence** — Automatically saves and restores connections, open SQL tabs, active connection/schema per tab, query history, selected theme, and grid settings via `session.json`.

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
    UI["Native UI<br/>eframe 0.38.1 / egui"] --> Glass["Liquid Glass Renderer<br/>src/glass.rs + 24 Themes"]
    UI --> Icons["SVG Icon Engine<br/>resvg 0.51 + tiny-skia"]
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
- **Memory hygiene** — Secret key material is wrapped with `zeroize` (`Zeroizing<[u8; 32]>`) so keys are wiped when dropped.

## Built-in Themes (24)

Click **Styles** in the topbar to open the live frosted-glass preview grid. All 24 themes are defined in `src/theme.rs` and apply consistently across glass panels, SQL syntax highlighting, and data grids:

| Dark Themes (20) | Light Themes (4) |
| --- | --- |
| Dark | Light |
| Tokyo Night | Catppuccin Latte |
| Catppuccin Mocha | Solarized Light |
| Dracula | Nord Light |
| Nord | |
| Gruvbox Dark | |
| One Dark | |
| Solarized Dark | |
| Rose Pine | |
| Everforest Dark | |
| Kanagawa | |
| Monokai Pro | |
| GitHub Dark | |
| Night Owl | |
| SynthWave '84 | |
| Ayu Mirage | |
| Material Ocean | |
| Cobalt2 | |
| Horizon | |
| Vesper | |

## Build and Run

### Prerequisites

- Rust stable toolchain (supports Edition 2024)
- Platform windowing libraries (Linux only; Windows requires no extra native packages beyond the Rust toolchain and MSVC Build Tools)

### Windows 10 / 11

```powershell
cargo run --release
```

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
