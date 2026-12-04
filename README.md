# Poetry

A customisable desktop browser written in Rust with [Tauri](https://tauri.app). Poetry ships with
Brave Search, blocks ads and trackers by default, and keeps everything — history, bookmarks,
settings and an encrypted vault — in a local profile with no account, sync or telemetry.

Poetry uses WebView2 on Windows. On Linux it uses WebKitGTK: the AppImage bundles its own copy so it
runs out of the box, while a source build links against the system WebKitGTK.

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
- Frameless window with its own title bar.

## Download

Grab the archive for your system from
[Releases](https://github.com/welovepoetry/poetry-browser/releases).

| Platform | Asset | Web engine |
| --- | --- | --- |
| Windows 10/11 x64 | `Poetry-*-windows-x64.zip` | WebView2 (ships with Windows) |
| Linux x86_64 | `Poetry_*_amd64.AppImage` | Bundled WebKitGTK, GTK and GStreamer plugin |
| Debian/Ubuntu x86_64 | `Poetry_*_amd64.deb` | system WebKitGTK 4.1, GTK 3, libsoup 3 |

Every release also carries `SHA256SUMS-linux.txt` for the Linux builds. The Windows binary is
unsigned, so SmartScreen may ask for confirmation.

## Run on Omarchy Linux

Omarchy is Arch Linux with Hyprland. The AppImage is the quickest path: it carries its own
WebKitGTK, GTK and GStreamer, so the only package an Omarchy install may lack is FUSE 2 for
mounting. It still uses the desktop's X11/Wayland, font and GL libraries.

```bash
mkdir -p ~/Applications && cd ~/Applications
# download Poetry_0.1.0-beta.1_amd64.AppImage from the Releases page into this folder
chmod +x Poetry_0.1.0-beta.1_amd64.AppImage
./Poetry_0.1.0-beta.1_amd64.AppImage
```

If the file refuses to start, install FUSE 2 (`sudo pacman -S --needed fuse2`) or run it unpacked:

```bash
./Poetry_0.1.0-beta.1_amd64.AppImage --appimage-extract-and-run
```

**About the bundled engine:** the AppImage bundles the WebKitGTK it was built against, so it does
not pick up Arch's WebKit security updates. For a browser that matters. If you would rather run on
Arch's own updated WebKitGTK, build from source (below); the resulting binary links the system
engine and needs `webkit2gtk-4.1`, `gtk3` and `libsoup3`.

### Window handling on Hyprland

Poetry draws its own title bar. On a tiling workspace it opens as a normal tiled window, and its
title bar is the only chrome. `Super` + left-drag moves a window and `Super` + right-drag resizes
it (Hyprland's default binds).

Floating windows are different: Omarchy 4.5 gives every window on a floating workspace its own
themed title bar, and Omarchy 4.6 does the same for any floating window on any workspace. A
floating Poetry therefore shows Omarchy's title bar above Poetry's own chrome. Use
`Super` + `L` to cycle the workspace between tiling, scrolling and floating, or `Super` + `T` (4.6)
to tile the focused window again, if you want only Poetry's title bar.

The title bar's Close button works. Minimize does not work through Hyprland: Hyprland has no native
minimize, so the request Poetry sends is ignored. On Omarchy 4.5 and newer, float the window and
use Omarchy's own title-bar minimize button or `Super` + `M` to send it to the dock.
Maximize/Restore also depends on the compositor's layout. Poetry is a normal toplevel, so your
tiling and float rules apply to it.

### Troubleshooting on Linux

- **Blank or black page area:** WebKitGTK's compositing can fail on some GPU/driver combinations.
  Start Poetry with `WEBKIT_DISABLE_COMPOSITING_MODE=1 ./Poetry_0.1.0-beta.1_amd64.AppImage`
  (and `WEBKIT_DISABLE_DMABUF_RENDERER=1` on NVIDIA).
- **Wrong theme or missing cursor:** run with `GDK_BACKEND=x11` to use XWayland.
- **Profile location:** `~/.local/share/dev.poetry.browser` unless `POETRY_PROFILE` is set.

## Build from source

Tauri 2 and Rust 1.87 or newer are required (a Linux dependency uses edition 2024).

### Arch / Omarchy

These packages provide the system WebKitGTK and the build toolchain:

```bash
sudo pacman -S --needed base-devel git webkit2gtk-4.1 gtk3 libsoup3 librsvg
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
git clone https://github.com/welovepoetry/poetry-browser.git
cd poetry-browser/src-tauri
cargo build --release --locked
./target/release/poetry
```

To package it as an AppImage or a `.deb` instead, install the bundling helpers first:

```bash
sudo pacman -S --needed patchelf fuse2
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
window controls and drag regions, then exits 0 or 1. CI runs the bundled AppImage under Xvfb on
Ubuntu 22.04, then again inside an `archlinux:latest` container with GTK 3 installed and WebKitGTK
taken from the AppImage itself.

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
  build is compile- and self-test-verified in CI on Ubuntu 22.04 and Arch Linux (both X11 under
  Xvfb) but has not been exercised on a Wayland/Hyprland desktop yet.
- The AppImage bundles WebKitGTK from the Ubuntu 22.04 build image, so it does not receive Arch's
  engine updates. Build from source to use Arch's WebKitGTK.
- CI runs the AppImage with `APPIMAGE_EXTRACT_AND_RUN=1`, so it exercises the extracted payload;
  the FUSE mount path itself is not covered by the automated runs.
- Ad blocking is host-based with cosmetic rules. It is not a full MITM content blocker.
- The Windows binary is unsigned.
- Extensions use Poetry's local manifest format, not Chrome/Firefox extensions.

## License

No license has been chosen yet. The source is published for transparency and personal builds; all
rights are reserved by the author.
