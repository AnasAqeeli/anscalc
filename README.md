# <img src="anscalc.png" width="40" alt=""> AnsCalc

**A keyboard-first scientific calculator for Linux.** Type a fraction as you would write it on paper, see exact and decimal answers together, and switch between eight workspaces without losing your place.

[Download for Linux x86_64](https://github.com/AnasAqeeli/anscalc/releases) · [First calculation](#first-calculation) · [Installation](#installation) · [Build from source](#build-and-test) · [Release notes](CHANGELOG.md)

![AnsCalc showing sin(30°) + √9 as 7/2 and 3.5, alongside examples of integration, complex division, quadratic roots, matrix entry, weighted data and a function table](workspaces.png)

AnsCalc runs offline. It remembers preferences, the last answer and named registers locally. Saving calculation history between sessions is opt-in. [View the full calculator](calculator.png) or [report a security issue privately](SECURITY.md).

## First calculation

In degree mode, type `sin(30)+sqrt(9)` and press **Enter**. The display shows **7/2** and **3.5**. Press **F7** to change which answer is emphasized.

The `/` key opens a fraction. The cursor stays in the denominator until you move it out:

| Keys | Expression | Result |
| --- | --- | --- |
| `12/3+4` followed by **Enter** | 12 ÷ (3 + 4) | **12/7** |
| `12/3` then **Space**, `+4`, **Enter** | (12 ÷ 3) + 4 | **8** |

Use **Enter** to calculate. Typing `=` inserts an equality, which lets you enter an equation such as `2x²+5x−3=0`.

## Eight workspaces

| Keys | Mode | Example |
| --- | --- | --- |
| Alt+1 | Standard | Integrate cos(x) from 0 to π/2 in radians → 1 |
| Alt+2 | Complex | (2 + 6i) ÷ (2i) → 3 − i |
| Alt+3 | Statistics | Enter observations and frequencies for a weighted mean |
| Alt+4 | Base conversion | Convert decimal 555 to hexadecimal → 0000022B |
| Alt+5 | Equations | Solve 2x² + 5x − 3 = 0 → ½ and −3 |
| Alt+6 | Matrices | Paste tab-separated rows into a matrix |
| Alt+7 | Tables | Evaluate a function over a range of up to 30 rows |
| Alt+8 | Vectors | Find the dot product of (1, 2) and (3, 4) → 11 |

### Keyboard reference

| Shortcut | Action |
| --- | --- |
| Ctrl+K | Search actions |
| Ctrl+H | Open history |
| Ctrl+, | Change preferences and shortcuts |
| F6 / F7 / F8 | Solve / switch result emphasis / toggle panel |

## Installation

Tested on Arch Linux x86_64 with glibc 2.44, Wayland and X11. Older systems are unverified. Choose one download from [GitHub Releases](https://github.com/AnasAqeeli/anscalc/releases) and save `SHA256SUMS` alongside it in an empty folder.

| Download | Use it for |
| --- | --- |
| `AnsCalc-x86_64.AppImage` | Run directly without installing |
| `AnsCalc-1.0.0-x86_64.tar.gz` | Add AnsCalc to your application launcher |
| `AnsCalc-1.0.0-source.tar.gz` | Rebuild offline with the included dependencies |

### Run directly

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

Check that the file you downloaded is listed as `OK` before proceeding. Compare hashes with a trusted release record; the checksum file alone cannot authenticate its publisher.

```sh
chmod +x AnsCalc-x86_64.AppImage
./AnsCalc-x86_64.AppImage
```

If FUSE is unavailable, use `./AnsCalc-x86_64.AppImage --appimage-extract-and-run`.

### Install, upgrade or remove

Verify the installer archive as above. With Python 3 and `desktop-file-utils` installed, run these commands in a fresh folder as your usual user:

```sh
tar -xzf AnsCalc-1.0.0-x86_64.tar.gz
cd AnsCalc-dist
sha256sum -c SHA256SUMS && python3 install.py
```

Search for **AnsCalc** in your launcher. To upgrade, repeat with the new verified bundle. To uninstall, run `python3 install.py --remove` from the extracted bundle. The installer protects modified files and rejects symlinked destinations. Removal keeps preferences and memory in the `anscalc` subdirectories of your XDG config and state folders.

## Build and test

Use stable Rust with Cargo, a C linker and a Linux Wayland or X11 session. The [math engine](crates/math), [session and editor](crates/session) and [Slint desktop interface](crates/desktop) are separate Rust crates.

```sh
cargo test --workspace --locked
cargo build --release --locked --bin anscalc
./target/release/anscalc
```

### Build an AppImage

On Arch Linux x86_64, run `python3 packaging/clean.py` with Python 3.12+, curl, desktop-file-utils, DejaVu fonts, fontconfig, freetype2, expat, zlib, bzip2, libpng, brotli and libxkbcommon. The script verifies the AppImage tools by SHA-256, builds twice in fresh directories and checks for private build paths. Set `ANSCALC_PRIVATE_MARKERS` to additional private strings, one per line, to reject them during packaging.

Run `cargo fetch --locked` first to cache sources for every target. The packaging script expects Arch's zlib-ng-compat package and writes to a fresh `dist/v1.0.0-local.4` directory. Check both checksum files as described above.

## Rebuild from the release source archive

In a fresh extraction of `AnsCalc-1.0.0-source.tar.gz`, enter `AnsCalc-source` and run `python3 packaging/sources.py`. This checks every registry archive against Cargo.lock and builds `target/release/anscalc` offline with a fresh Cargo home. Use Python 3.12+, Rust 1.100.1 and a Linux C toolchain. To regenerate the original mountain, run `python3 spec/m8_ridge.py` with NumPy and Pillow. The editable logo and launcher icon are SVG files.

To build the launcher offline, run `python3 packaging/runtime.py` with Arch base-devel, bubblewrap, Meson, Ninja, Python, tar, gzip and xz. The isolated build uses the archived Type 2 runtime, musl 1.2.6 with three Alpine security patches, zlib 1.4, Zstandard, Squashfuse and patched libfuse under `third-party/runtime`. `packaging/notices/Origins.txt` records their hashes. For a modified libfuse, replace its archive and update its hash, then run the build in a fresh extraction. Pass `target/runtime-v4` to appimagetool with `--runtime-file` as in `packaging/release.py`. Review changed launcher hashes before updating `packaging/review.sh`.

## License

AnsCalc code is licensed under [GPL-3.0-only](LICENSE). Third-party components and artwork retain their own terms.
