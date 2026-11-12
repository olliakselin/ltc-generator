# LTC Generator

Desktop generator for SMPTE 12M linear timecode (LTC) WAV files, with pre-roll.
Tauri 2, Rust core, React + TypeScript frontend.

## Install on macOS (Apple Silicon)

There is no prebuilt download; the app is built from source on the Mac it runs on.

1. Install the build tools (once):

   ```
   xcode-select --install
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   brew install node
   ```

   Open a new terminal afterwards so `cargo` is on the `PATH`. Node 20 or newer is required; any installer works if you don't use Homebrew.

2. Get the source and build:

   ```
   git clone https://github.com/olliakselin/ltc-generator.git
   cd ltc-generator
   npm install
   npm run tauri build
   ```

3. Install the app:

   ```
   cp -R "src-tauri/target/release/bundle/macos/LTC Generator.app" /Applications/
   ```

   A disk image is also written to `src-tauri/target/release/bundle/dmg/`.

The app is unsigned and not notarized. A copy built on the same Mac opens normally. A copy transferred from another Mac is blocked by Gatekeeper; clear the quarantine flag to run it:

```
xattr -cr "/Applications/LTC Generator.app"
```

## Development

```
npm install
npm run tauri dev      # run with hot reload
npm run tauri build    # bundle (unsigned)
```

Windows x64 builds the same way on a Windows machine with the [Tauri 2 prerequisites](https://tauri.app/start/prerequisites/).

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
