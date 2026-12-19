<p align="center">
  <img src="app-icon.svg" width="128" height="128" alt="">
</p>

<h1 align="center">LTC Generator</h1>

<p align="center">Make and check SMPTE linear timecode WAV files on the Mac.</p>

<p align="center">
  <img src="docs/generate.png" width="420" alt="The Generate tab: track names, timecode, audio format, a picture of the first frame, and the resulting file">
  <img src="docs/read.png" width="420" alt="The Read tab: three files checked, two good and one with a timecode jump">
</p>

LTC Generator writes SMPTE 12M linear timecode (LTC) as a mono WAV file, ready to drop into a playback session and drive lighting, video or show control in sync with the music.

**Generate.** Choose the frame rate (23.976, 24, 25, 29.97 or 30 fps, with drop frame where it applies), the start timecode, the length and an optional pre-roll that starts the timecode a few seconds early. Pick 44.1 or 48 kHz, 8, 16 or 24-bit, and the level. As you type, the app shows where the file starts and ends, its length and size, and a picture of the first frame. The file is named after its settings, such as `LTC_01000000_5m_30_NDF_FPS_48k_16bit.wav`, with an optional project name, track number and track name in front.

**Read.** Drop LTC WAV files on the window, or open them, to check them. The timecode is read from the audio, not the filename: frame rate, first and last timecode, length, format and peak level. The check is strict and names the first problem it finds, such as a jump in the timecode or a file that is not LTC at all.

A native SwiftUI app for macOS 15 or later on Apple Silicon. The timecode, encoding and reading are done by a Rust core.

## Command line

The same core is also available as `ltc` for scripts and batch work.

- `ltc generate` writes the file and prints its path. `-o, --output PATH` is a directory or a file name (default `.`); an existing file is only overwritten with `--force`.
- `ltc describe` shows the name, timecodes, length and size without writing. `--json` prints JSON.
- `ltc read FILE…` checks files like the Read tab and exits with status 1 if any is not good. `--json` prints JSON.

Settings for `generate` and `describe`; anything left out takes the default:

| Flag | Values | Default |
|---|---|---|
| `--rate` | 23.976, 24, 25, 29.97, 30 | 30 |
| `--drop-frame` | switch; only at 29.97 and 30 | off |
| `--start HH:MM:SS:FF` | start timecode, not counting pre-roll (`;` also accepted) | 01:00:00:00 |
| `--length` | up to 24 hours: minutes (`5`), or `1h2m30s`, `30s`, `1m25s`, `3m30s12f`, or a timecode (`00:03:30:00`) | 5 minutes |
| `--preroll SECONDS` | 0–600 | 0 |
| `--sample-rate HZ` | 44100, 48000 | 48000 |
| `--bit-depth BITS` | 8, 16, 24 | 16 |
| `--level DB` | −18 to 0 dBFS | −6 |
| `--project NAME` | up to 100 characters, none of `/ \ : * ? " < > \|` | empty |
| `--track-name NAME` | same rules | empty |
| `--track-number N` | 0–999 | none |

`ltc --help` lists them too.
