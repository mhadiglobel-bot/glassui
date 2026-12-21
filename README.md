<h1 align="center">Glass UI</h1>

<p align="center"><img src="docs/readme/glass-ui-hero.svg" alt="Glass UI: a cobalt glass folder logo beside an illustrated file manager with tabs, two panes, and a quick preview." width="100%"></p>

<p align="center">
  <a href="#download">Download</a> ·
  <a href="#install-on-windows">Install on Windows</a> ·
  <a href="#uninstall">Uninstall</a> ·
  <a href="#build-on-macos-beta">macOS beta</a> ·
  <a href="LICENSE">MIT License</a>
</p>

Glass UI is a desktop file manager built on [RustyFiles](https://github.com/gelenmedya/rustyfiles). Keep two folders in view, open archives like folders, and preview a file with <kbd>Space</kbd>. The illustration above is a product mock-up, not a screenshot.

## What you can do

- **Browse and organize:** tabs, dual panes, pinned folders, multiple views, bulk rename, and undo.
- **Look before opening:** press <kbd>Space</kbd> for a preview. On Windows, the separate DirectLook companion also brings previews to File Explorer.
- **Work with archives:** browse supported archives as folders, then extract what you need.
- **Use the look you prefer:** Windows uses Mica by default; HyperGlass is an experimental option.

## Download

There are no packaged Glass UI releases yet. [Releases](https://github.com/mhadiglobel-bot/glassui/releases) is where builds will appear if published. For now, get the source through **Code → Download ZIP** on GitHub, or clone it using the commands below. The ZIP is source code, not an installer.

## Install on Windows

Use Windows 11, Git (if cloning), a current stable [Rust toolchain](https://rustup.rs/), and [Visual Studio Build Tools](https://visualstudio.microsoft.com/downloads/) with **Desktop development with C++** and the Windows SDK. On ARM64, install the matching ARM64 MSVC tools and Rust toolchain; the repository has an ARM64 CI build, not a released installer.

From PowerShell:

```powershell
git clone https://github.com/mhadiglobel-bot/glassui.git
cd glassui
.\scripts\install.ps1
```

If you downloaded the ZIP, extract it, open PowerShell in the extracted folder, and run the last line only. Once the build and install finish, search for **glassui** in Start. The script installs for your Windows account in `%LOCALAPPDATA%\Programs\glassui`. It does not replace File Explorer by default.

To try the application without registering it or making it the default file manager:

```powershell
cargo run --release -p rf-app --bin glassui
```

## Uninstall

**Windows source install:** In the same checkout or extracted source folder, run:

```powershell
.\scripts\install.ps1 -Uninstall
```

The script removes the installed files and shortcuts. It keeps `%APPDATA%\glassui` so you can recover your preferences. Back up and remove that folder separately only if you want to discard your settings. If you only ran Glass UI with Cargo, there is no installed Start shortcut to remove.

**macOS local build:** Quit the app. Remove the app bundle from `macos/build`, and remove any copy you placed in Applications. Preferences and app-support files are separate from the app bundle.

## Build on macOS (beta)

On macOS 26 or later with a matching full Xcode toolchain, Rust and Python 3, run the local build script from the repository root:

```sh
bash macos/build.sh
open macos/build/glassui.app
```

This builds a local app bundle; it is not a notarized public download. Linux is in development and does not have a packaged download.

## Source and license

Glass UI carries forward the [RustyFiles](https://github.com/gelenmedya/rustyfiles) codebase by Özer Güzel and its contributors. The original copyright and notices are in [LICENSE](LICENSE). See [CONTRIBUTING.md](CONTRIBUTING.md) for development guidance.
