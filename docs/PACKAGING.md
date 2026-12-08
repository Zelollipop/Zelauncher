# Packaging (M8)

Version **2.0.0** (workspace `Cargo.toml`, `src-tauri/tauri.conf.json`, `ui/package.json`).

| Platform | Format | Built by | Size |
|---|---|---|---|
| Linux (any distro, glibc ≥ 2.35) | AppImage | CI on Ubuntu 22.04, or locally | ~117 MB (bundles WebKitGTK) |
| Arch / CachyOS | pacman package from `packaging/arch/PKGBUILD` | `makepkg` | 14.5 MB (uses the system WebKitGTK) |
| Windows 10/11 | NSIS installer (`Zelauncher_2.0.0_x64-setup.exe`) | CI on `windows-latest` | — |

Bundled robes ship as Tauri resources (`resources/robes/` → `<resources>/robes/`, see `docs/ROBES.md`). Where Tauri
looks for them: inside the AppImage `usr/lib/Zelauncher/robes`; a system install `/usr/lib/Zelauncher/robes`; Windows
the install folder `robes\`. Development builds running from `<repo>/target/<profile>/` fall back to `<repo>/resources/robes`
(worked out from the executable's location).

## AppImage
```sh
NO_STRIP=true deno run -A ui/node_modules/@tauri-apps/cli/tauri.js build --bundles appimage
# → target/release/bundle/appimage/Zelauncher_2.0.0_amd64.AppImage
```
- Tauri downloads `linuxdeploy` and its AppImage plugin from GitHub on first use (cached in `target/release/bundle/appimage/tools`).
- `NO_STRIP=true` is needed on Arch-based systems: the bundled `strip` cannot handle their newer ELF sections.
- Build it on an old distro (CI uses Ubuntu 22.04) so it runs on more systems; an AppImage built on CachyOS needs a
  glibc as new as CachyOS's.
- `bundleMediaFramework` is off: the app plays no audio or video.
- **Launching from an AppImage:** the AppImage runtime points `PATH`, `LD_LIBRARY_PATH`, `PYTHONHOME`, GTK and
  GStreamer variables into the mounted image. Steam started with those could load the wrong libraries, so
  `steam_manager::launch` gives the programs it starts a clean environment (`child_env_changes`: entries inside the
  image are dropped, the image's own variables removed).

## Arch package
```sh
cd packaging/arch
makepkg -si                     # builds the committed state of this repository
ZELAUNCHER_GIT=git+https://github.com/Zelollipop/Vibez_Zelauncher_v2.git#tag=v2.0.0 makepkg -si   # a release (private repo: needs your GitHub login)
```
- Source: the repository the PKGBUILD lives in (`git+file://`), or `ZELAUNCHER_GIT`. Only committed files are built.
- `prepare()` fetches crates (`--locked`) and the UI's npm packages (`deno install --frozen`, from `ui/deno.lock`);
  `build()` and `check()` then run offline (`--frozen`). `check()` runs the full test suite.
- Installs `/usr/bin/zelauncher`, `/usr/lib/Zelauncher/robes/`, a desktop entry, icons (32, 128, 512 px), and
  `LICENSE`, `NOTICE.md` and the asset licences in `/usr/share/licenses/zelauncher/`.
- With Rust from rustup instead of pacman, use `makepkg -d` (skips the `rust`/`cargo` package check).
- `RUSTFLAGS=--remap-path-prefix` keeps build paths out of the binary (no "reference to $srcdir" warning).
- Tested: builds (14.5 MB package), `check()` passes, and the installed layout finds its bundled robes.

## Windows installer
Built by the `windows` job of `.github/workflows/build.yml` (`tauri build --bundles nsis`).
- Per-user install (`installMode: currentUser`): no administrator rights; installs under `%LOCALAPPDATA%\Zelauncher`
  with a Start menu folder *Zelauncher 2.0*.
- WebView2 is preinstalled on Windows 10/11; otherwise the installer downloads Microsoft's bootstrapper.
- The title bar is Windows' own (the slim custom one is Linux only).
- Not code-signed: Windows SmartScreen shows "Windows protected your PC" → *More info* → *Run anyway*.

## CI (`.github/workflows/build.yml`)
- `linux` (Ubuntu 22.04): UI type-check, `cargo fmt --check`, clippy `-D warnings`, all tests, AppImage artifact.
- `windows`: all tests, installer artifact.
- `release`: on a `v*` tag, a **draft** GitHub release with the AppImage, the installer and `SHA256SUMS.txt`.

To release: `git tag v2.0.0 && git push origin v2.0.0`, wait for the workflow, check the draft, publish it.
