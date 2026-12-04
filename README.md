# Poetry

A customisable desktop browser written in Rust with [Tauri](https://tauri.app). Poetry uses the
system web engine (WebView2 on Windows, WebKitGTK on Linux), ships with Brave Search, blocks ads
and trackers by default, and keeps everything — history, bookmarks, settings and an encrypted
vault — in a local profile with no account, sync or telemetry.

Status: **0.1.0 beta**. The Windows build is tested end to end. Linux builds are produced and
self-tested by CI from the same source; Linux desktop integration is still young.

## Features

- Brave Search as the default engine. Add `+ai` anywhere in a query to ask Brave AI; Poetry strips
  the token before the query leaves the machine and marks the tab for its AI summary.
- Shields: EasyList, EasyPrivacy and Poetry's own rules, applied per host plus cosmetic filtering.
  An optional local filtering proxy extends host checks to HTTPS without decrypting TLS.
- Encrypted vault: Argon2id key derivation with XChaCha20-Poly1305, auto-lock timer. The password
  never leaves the machine.
- Tabs, session restore, bookmarks, bookmarks bar, history, page zoom.
- Lightweight / Normal / Speed modes for how eagerly background tabs load.
- Purple-first theming: accent colours, density, corner radius, font scale, tab style, wallpapers,
  custom CSS.
- Extensions in Poetry's own local manifest format (two built in: Poetry Clean and Focus).
- Frameless window with its own title bar on Windows.

## Download

Grab the archive for your system from
[Releases](https://github.com/welovepoetry/poetry-browser/releases).

| Platform | Asset | Runtime |
| --- | --- | --- |
| Windows 10/11 x64 | `Poetry-*-windows-x64.zip` | WebView2 (ships with Windows) |
| Linux x86_64 | `Poetry_*_amd64.AppImage` | WebKitGTK 4.1, GTK 3, libsoup 3 |
| Debian/Ubuntu x86_64 | `Poetry_*_amd64.deb` | WebKitGTK 4.1, GTK 3, libsoup 3 |

Every release also carries `SHA256SUMS-linux.txt` for the Linux builds.

The Windows binary is unsigned, so SmartScreen may ask for confirmation.

## Run on Omarchy Linux

Omarchy is Arch Linux with Hyprland. Install the WebKitGTK runtime once:

```bash
sudo pacman -S --needed webkit2gtk-4.1 gtk3 libsoup3
```

Then run the AppImage:

```bash
mkdir -p ~/Applications && cd ~/Applications
# download Poetry_0.1.0-beta.1_amd64.AppImage from the Releases page into this folder
chmod +x Poetry_0.1.0-beta.1_amd64.AppImage
./Poetry_0.1.0-beta.1_amd64.AppImage
```

AppImages need FUSE 2. If the file refuses to start, either install it
(`sudo pacman -S --needed fuse2`) or run it unpacked:

```bash
./Poetry_0.1.0-beta.1_amd64.AppImage --appimage-extract-and-run
```

Arch users can also install the `.deb` contents by hand, but the AppImage is the supported path.

### Window handling on Hyprland

Poetry draws its own title bar, so the compositor does not add one. Hyprland's default binds move
and resize undecorated windows:

- `Super` + left-drag moves the window.
- `Super` + right-drag resizes it.
- The title bar's own Minimize, Maximize/Restore and Close buttons work.

Poetry is a normal toplevel, so any tiling or float rules you already use apply to it as well.

### Troubleshooting on Linux

- **Blank or black page area:** WebKitGTK's compositing can fail on some GPU/driver combinations.
  Start Poetry with `WEBKIT_DISABLE_COMPOSITING_MODE=1 ./Poetry_0.1.0-beta.1_amd64.AppImage`
  (and `WEBKIT_DISABLE_DMABUF_RENDERER=1` on NVIDIA).
- **Wrong theme or missing cursor:** run with `GDK_BACKEND=x11` to use XWayland.
- **Profile location:** `~/.local/share/dev.poetry.browser` unless `POETRY_PROFILE` is set.

## Build from source

Tauri 2 and Rust 1.87 or newer are required (a Linux dependency uses edition 2024).

### Arch / Omarchy

```bash
sudo pacman -S --needed base-devel git webkit2gtk-4.1 gtk3 libsoup3 librsvg
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
git clone https://github.com/welovepoetry/poetry-browser.git
cd poetry-browser/src-tauri
cargo build --release --locked
./target/release/poetry
```

To build an AppImage or a `.deb` instead:

```bash
cargo install tauri-cli --version "^2" --locked
cargo tauri build --bundles appimage,deb
```

### Windows

Install the Rust GNU or MSVC toolchain and the WebView2 runtime, then:

```powershell
cd src-tauri
cargo build --release
```

The UI lives in `ui/` and is embedded into the binary at build time; there is no Node build step.
A GNU-toolchain build needs `WebView2Loader.dll` next to `target/release/poetry.exe`; copy it from
the release zip or the WebView2 SDK.

### Tests

```bash
cd src-tauri
cargo test
cargo build --release --locked
./target/release/poetry --selftest   # writes selftest.json into the profile
```

`--selftest` opens a local fixture page, checks the page webview, tab bridge, shields proxy,
window controls and drag regions, then exits 0 or 1. CI runs it under Xvfb for every Linux release.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+L` | Focus the address bar |
| `Ctrl+T` / `Ctrl+W` | New tab / close tab |
| `Ctrl+D` | Bookmark the page |
| `Ctrl+H` | History |
| `Ctrl+Shift+O` | Bookmarks |
| `Ctrl+Shift+B` | Bookmarks bar |
| `Ctrl+Shift+E` | Extensions |
| `Ctrl+Shift+S` | Shields |
| `Ctrl+,` | Settings |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Page zoom |

## Privacy

Poetry stores its profile on disk: settings, history, bookmarks, session and the encrypted vault.
There is no account, no sync and no telemetry. The shield proxy runs on `127.0.0.1` and only checks
request hosts; it never decrypts TLS.

## Known limitations

- Beta software. The Windows build is verified with automated UI and real-input tests; the Linux
  build is compile- and self-test-verified in CI (X11 under Xvfb) but has not been exercised on a
  Wayland/Hyprland desktop yet.
- Ad blocking is host-based with cosmetic rules. It is not a full MITM content blocker.
- The Windows binary is unsigned.
- Extensions use Poetry's local manifest format, not Chrome/Firefox extensions.

## License

No license has been chosen yet. The source is published for transparency and personal builds; all
rights are reserved by the author.
