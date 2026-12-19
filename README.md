# LTC Generator

A macOS app and command-line tool that write SMPTE 12M linear timecode (LTC) as a mono WAV file, and check files that claim to be LTC.

<img src="docs/generate.png" width="420" alt="The Generate tab: track names, timecode, audio format, a picture of the first frame, and the resulting file"> <img src="docs/read.png" width="420" alt="The Read tab: three files checked, two good and one with a timecode jump">

Requires a Mac with Apple silicon and macOS 15 or later.

## Install

Download the `.dmg` from [Releases](../../releases/latest) and drag the app to Applications. Builds aren't notarized, so on first launch open the app once, then click **Open Anyway** in System Settings › Privacy & Security.

To build from source you need Xcode (not just the Command Line Tools) and Rust from [rustup.rs](https://rustup.rs):

```bash
./build-macos.sh
```

This runs the tests and leaves `LTC Generator.app` in `projects/macos/build/Build/Products/Release/`.

## App

**Generate.** Choose the frame rate (23.976, 24, 25, 29.97 or 30, with drop frame at 29.97 and 30), the start timecode and the length, plus an optional pre-roll that starts the timecode a few seconds early. The app shows where the file starts and ends, its length and size, and a picture of the first frame. Press ⌘S to save.

Files are named after their settings, with an optional project name, track number and track name in front:

```
Gala_03_Opening_LTC_01000000_5m_30_NDF_FPS_48k_16bit.wav
```

**Read.** Drop LTC WAV files on the window, or press ⌘O. The timecode comes from the audio, not the filename: frame rate, first and last timecode, length, format and peak level. The check is strict and names the first problem it finds, such as a jump in the timecode or a file that is not LTC. It reads mono PCM WAV at 8, 16 or 24 bits and 16 kHz or higher.

Nothing is remembered between launches.

## Command line

`ltc` uses the same core as the app and prints the same values.

```bash
cargo install --path .
```

```bash
ltc generate --rate 29.97 --drop-frame --start 10:00:00:00 --length 2 --preroll 5 -o out/
ltc describe --length 1h30m          # what generate would write, without writing
ltc read out/*.wav                   # check files
```

| Command | Purpose |
|---|---|
| `ltc generate [settings] [-o PATH] [--force]` | Write the file and print its path. `PATH` is an existing folder or a file name; an existing file is kept unless `--force`. |
| `ltc describe [settings] [--json]` | Show name, first and last timecode, length and size. |
| `ltc read FILE… [--json]` | Check files. |

Settings, with the defaults used when left out:

| Option | Default | Purpose |
|---|---|---|
| `--rate` | `30` | `23.976`, `24`, `25`, `29.97` or `30` |
| `--drop-frame` | off | Only at 29.97 and 30 |
| `--start HH:MM:SS:FF` | `01:00:00:00` | Start timecode, not counting the pre-roll |
| `--length` | `5` (minutes) | Up to 24 hours: `5`, `1h2m30s`, `3m30s12f` or `00:03:30:12` |
| `--preroll SECONDS` | `0` | Whole seconds, 0–600 |
| `--sample-rate HZ` | `48000` | `44100` or `48000` |
| `--bit-depth BITS` | `16` | `8`, `16` or `24` |
| `--level DB` | `-6` | −18 to 0 dBFS |
| `--project`, `--track-name`, `--track-number` | none | Parts of the file name |

Errors go to stderr. Exit status: `0` all good, `1` any failure, `2` bad arguments. `ltc --help` lists everything.

## Development

```bash
cargo test           # the Rust core and the command line
./build-macos.sh     # both test suites, then a Release build
```

The timecode, encoding and reading logic is in the Rust crate at the root (`src/`). The SwiftUI app in `projects/macos` links it as a static library and holds no LTC logic.

## License

[MIT](LICENSE)
