# LTC Generator

Desktop generator for SMPTE 12M linear timecode (LTC) WAV files, with pre-roll.
Tauri 2, Rust core, React + TypeScript frontend.

## Build

Requires Node 20+, Rust stable and the [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/) for the platform.

```
npm install
npm run tauri dev      # run
npm run tauri build    # bundle (unsigned); run on macOS arm64 / Windows x64 natively
```

## Test

```
cd src-tauri
cargo test
LTC_OUT=/some/dir cargo test acceptance_files -- --ignored   # writes sample files for ltcdump
```

## Layout

```
src-tauri/src/
  timecode.rs   Rate, Timecode, frame-number conversion (NDF/DF), wrap
  ltc.rs        timecode -> 80 LTC bits
  encode.rs     bits -> half-bit runs (biphase-mark, exact edge timing)
  wav.rs        RIFF header, LIST/INFO, sample packing
  job.rs        Config, validation, filename, Derived, file writing
  lib.rs        tauri commands: describe, generate
src/
  api.ts        typed invoke wrappers + Config/Derived types
  settings.ts   defaults, localStorage load/save
  App.tsx
  components/   TimecodeInput, IntInput, Segmented, LevelSlider, WaveformPreview
```
