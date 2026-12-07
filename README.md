<p align="center">
  <img src="assets/icon.png" width="112" alt="chonk icon">
</p>

<h1 align="center">chonk</h1>

<p align="center">
  See what eats your disk.<br>
  A disk space map for Windows, macOS and Linux, written in Rust.
</p>

<p align="center">
  <a href="https://github.com/ryczek02/chonk/actions/workflows/build.yml"><img src="https://github.com/ryczek02/chonk/actions/workflows/build.yml/badge.svg" alt="build"></a>
  <a href="https://github.com/ryczek02/chonk/releases/latest"><img src="https://img.shields.io/github/v/release/ryczek02/chonk?color=ebb042" alt="release"></a>
  <img src="https://img.shields.io/badge/size-under%205%20MB-4a81d6" alt="size">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-5cc48c" alt="license"></a>
</p>

![chonk showing the Applications folder](docs/map.jpg)

chonk scans a disk or folder and draws every file as a block. A big block is a big file. Folders hold their files inside them, so you can see at a glance which folder is the heavy one.

The map updates while the scan runs. You can click around before it ends.

## Download

| System | File |
| --- | --- |
| Windows 10 / 11 (x64) | [chonk-windows-x64.exe](https://github.com/ryczek02/chonk/releases/latest/download/chonk-windows-x64.exe) |
| macOS 11+, Apple chip (M1 or newer) | [chonk-macos-arm64.zip](https://github.com/ryczek02/chonk/releases/latest/download/chonk-macos-arm64.zip) |
| Linux (x64) | [chonk-linux-x64.tar.gz](https://github.com/ryczek02/chonk/releases/latest/download/chonk-linux-x64.tar.gz) |

Each one is a single file with nothing to install.

On Windows, SmartScreen may warn you because the file is not signed. Click "More info", then "Run anyway".

On macOS, unzip it and move `chonk.app` to Applications. The app is not signed by Apple, so macOS blocks the first launch. Run this once in Terminal:

```sh
xattr -dr com.apple.quarantine /Applications/chonk.app
```

On Linux:

```sh
tar -xzf chonk-linux-x64.tar.gz
./chonk
```

## Usage

1. Pick a disk from the start screen, type a folder path and press Enter, or drop a folder on the window.
2. Click a block to open that folder. Its contents fill the whole map.
3. Go up with Backspace, Esc, the Up button, or a name in the path bar.
4. The `<` and `>` buttons go back and forward through the folders you opened. The mouse back and forward buttons do the same, and so do Cmd+[ and Cmd+] on macOS or Alt+Left and Alt+Right on Windows and Linux.

| Action | Result |
| --- | --- |
| Hover a block | Full path, size, share of the current view, file count |
| Click | Open the folder |
| Right click | Show in Finder / Explorer, copy path |
| Detail slider | Make small blocks visible, or group more of them |
| Side list | Biggest items in the current folder. Hover one to find it on the map |
| "folders could not be read" in the status bar | List of folders chonk could not open |

You can also start a scan from the command line:

```sh
chonk ~/Downloads
chonk D:\
```

chonk only reads your files. It has no delete button.

## Screenshots

The scan of `/Library`, one second in. Blocks appear and grow as folders are read.

![scan in progress](docs/live.jpg)

Inside `Xcode.app`, after one click.

![inside a folder](docs/drill.jpg)

The start screen lists your disks and how full they are.

![disk list](docs/disks.png)

## Speed

Measured on a MacBook with an Apple M5 chip and its built-in SSD, macOS 27, release build:

| Folder | Files | Folders | Time |
| --- | --- | --- | --- |
| `/Applications` | 503,383 | 70,439 | 2.1 s |
| Home folder | 3,525,046 | 529,671 | 28 s |

The home folder scan used about 300 MB of RAM. Your numbers depend on the disk and on how many files you have.

The release binary is 4.7 MB on macOS. A clean release build takes about 45 seconds on the same machine.

## Internals

The scan runs on 4 to 16 worker threads, one per CPU core. Each thread takes a folder from a shared queue, reads it, sends the entries to the UI thread in one batch, and puts the subfolders back in the queue.

The UI thread stores all files and folders in one flat array. When a batch arrives, it adds the new sizes to every parent folder up to the root. So the sizes on the map are right at every moment of the scan.

The map uses the squarified treemap layout, which keeps blocks close to square so they are easy to click and read. Items too small to see are merged into one grey block. The layout is computed again only when the data or the window changes, at most about 8 times per second during a scan.

Sizes on macOS and Linux are the space a file really takes on disk (allocated blocks). A sparse file such as `Docker.raw` shows the space it uses right now. Hard links are counted once. Symlinks are not followed.

On Linux, the scan stays on one file system, so `/proc`, `/sys` and other mounts are skipped. On macOS, a scan of `/` skips `/System/Volumes` and `/Volumes`, so the same data is not counted twice.

The UI is [egui](https://github.com/emilk/egui) on OpenGL. The disk list comes from [sysinfo](https://github.com/GuillaumeGomez/sysinfo). There are no other dependencies.

## Build from source

You need [Rust](https://rustup.rs) 1.88 or newer.

```sh
git clone https://github.com/ryczek02/chonk
cd chonk
cargo build --release
./target/release/chonk
```

Linux needs no extra packages to build. To run, it needs X11 or Wayland and OpenGL, which every desktop has.

On macOS, this builds `chonk.app` and puts it in Applications:

```sh
scripts/install-macos.sh
```

The app icon is `assets/chonk.icon`, made with Icon Composer. Xcode 26 or newer turns it into a Liquid Glass icon with light, dark, clear and tinted looks. Older macOS versions get a plain `chonk.icns`. Without Xcode 26 the script uses `assets/icon.png` instead.

## Versions

The version is in the window title and in the top right corner of the app. `chonk --version` prints it too. On Windows you can also see it in the file properties of `chonk.exe`.

Version numbers follow [Semantic Versioning](https://semver.org). Changes for each version are in [CHANGELOG.md](CHANGELOG.md).

GitHub Actions builds all three files on every push to `master`. You can download them from the run page, under "Artifacts".

To publish a new version, write your changes under `## Unreleased` in `CHANGELOG.md`, commit, then run:

```sh
scripts/release.sh 0.2.0
```

The script sets the version in `Cargo.toml`, moves the notes under the new version number, commits, tags `v0.2.0` and pushes. The workflow then checks that the tag matches `Cargo.toml`, builds the files and creates the GitHub release with the notes from the changelog.

## License

MIT. See [LICENSE](LICENSE).
