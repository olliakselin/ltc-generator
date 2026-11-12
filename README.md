# LTC Generator

Desktop generator for SMPTE 12M linear timecode (LTC) WAV files, with pre-roll.
The Read tab reports the frame rate, first and last timecode and length found in the audio of LTC WAV files. Choose them with Open…, or drop one or several on the window.
Rust, with a native [Slint](https://slint.dev) UI (no webview).

## Install on macOS (Apple Silicon)

### Prebuilt

A disk image is built on GitHub Actions, on request only.

1. Open [Build macOS app](https://github.com/olliakselin/ltc-generator/actions/workflows/build-macos.yml) (requires being signed in to GitHub with access to the repository). To build the current code, choose **Run workflow**, pick the branch and wait for the run to finish. Otherwise open the latest successful run.
2. Under **Artifacts**, download `LTC-Generator-macos-arm64` and unzip it.
3. Open the `.dmg` and drag `LTC Generator` to `Applications`.
4. The app is unsigned and not notarized, so Gatekeeper blocks a downloaded copy. Clear the quarantine flag once per download:

   ```
   xattr -cr "/Applications/LTC Generator.app"
   ```

### From source

1. Install the build tools (once):

   ```
   xcode-select --install
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

   Open a new terminal afterwards so `cargo` is on the `PATH`, then install the packager:

   ```
   cargo install cargo-packager --locked
   ```

2. Get the source (once):

   ```
   git clone https://github.com/olliakselin/ltc-generator.git
   cd ltc-generator
   ```

3. Build. Repeat this step for every later version, after `git pull`:

   ```
   ./build-macos.sh
   ```

   It runs the tests, packages a release build and prints the path of the app, `target/release/LTC Generator.app`. It stops with a message if a tool is missing or a test fails.

4. Install the app:

   ```
   cp -R "target/release/LTC Generator.app" /Applications/
   ```

A copy built on the same Mac opens normally, without the `xattr` step.

## Development

```
cargo run                                    # run
./build-macos.sh                             # test, then bundle the .app (unsigned, macOS)
cargo packager --release --formats app,dmg   # bundle the .app and a disk image
```

Windows x64 builds natively on Windows: `cargo packager --release --formats nsis` (the `.exe` icon is embedded by `build.rs`).
Linux needs `libxkbcommon-x11` (X11) at runtime.

## Test

```
cargo test
LTC_OUT=/some/dir cargo test acceptance_files -- --ignored   # writes sample files for ltcdump
LTC_IN=/some/file.wav cargo test read_external_file -- --ignored --nocapture   # reads a file, prints the result
```

## Icons

`app-icon.svg` is the source. Regenerate `icons/` with `npx @tauri-apps/cli icon app-icon.svg -o icons`, then delete the `android/`, `ios/`, `Square*Logo.png` and `StoreLogo.png` outputs. This is the only step that needs Node.

## Licence of the UI toolkit

Slint is used under the [Slint Royalty-free License 2.0](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md). Its attribution condition is met by the `AboutSlint` widget in Help → About LTC Generator; keep that dialog.

## Layout

```
src/
  timecode.rs   Rate, Timecode, frame-number conversion (NDF/DF), wrap
  ltc.rs        timecode <-> 80 LTC bits
  encode.rs     bits -> half-bit runs (biphase-mark, exact edge timing)
  decode.rs     samples -> 80-bit frames (biphase-mark)
  wav.rs        RIFF header, LIST/INFO, sample packing and unpacking
  job.rs        Config (+ defaults), validation, filename, Derived, file writing
  read.rs       Reading: frame rate, timecode run and level of a file
  view.rs       edits -> Config, display strings, log lines, waveform path (pure, tested)
  settings.rs   settings.json in the OS config directory
  main.rs       window setup and callback wiring, dropped files; writes and reads files on background threads
ui/
  app.slint       window, Generate and Read tabs, About dialog
  int-field.slint integer field (arrow keys step)
  waveform.slint  one LTC frame, drawn from view::waveform
  platform.slint  per-OS values set at startup
build.rs        compiles the UI (Cupertino style on macOS, Fluent elsewhere); Windows exe icon
build-macos.sh  local macOS build: cargo test, then the .app
```
