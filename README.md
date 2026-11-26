# LTC Generator

macOS app that generates SMPTE 12M linear timecode (LTC) WAV files, with pre-roll.
The Read tab reports the frame rate, first and last timecode and length found in the audio of LTC WAV files. Choose them with Open…, drop them on the window or the Dock icon, or use Open With in Finder.
SwiftUI on a Rust core. macOS 15 or later, Apple Silicon.

## Install

### Prebuilt

A disk image is built on GitHub Actions, on request only.

1. Open [Build macOS app](https://github.com/olliakselin/ltc-generator/actions/workflows/build-macos.yml) (requires being signed in to GitHub with access to the repository). To build the current code, choose **Run workflow**, pick the branch and wait for the run to finish. Otherwise open the latest successful run.
2. Under **Artifacts**, download `LTC-Generator-macos-arm64` and unzip it.
3. Open the `.dmg` and drag `LTC Generator` to `Applications`.
4. The app is not notarized, so Gatekeeper blocks a downloaded copy. Clear the quarantine flag once per download:

   ```
   xattr -cr "/Applications/LTC Generator.app"
   ```

### From source

1. Install the build tools (once): Xcode from the App Store, then Rust:

   ```
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```

   Open a new terminal afterwards so `cargo` is on the `PATH`. If `xcodebuild -version` reports only the Command Line Tools, select Xcode with `sudo xcode-select -s /Applications/Xcode.app`.

2. Get the source (once):

   ```
   git clone https://github.com/olliakselin/ltc-generator.git
   cd ltc-generator
   ```

3. Build. Repeat this step for every later version, after `git pull`:

   ```
   ./build-macos.sh
   ```

   It runs the Rust and Swift tests, builds a release and prints the path of the app, `projects/macos/build/Build/Products/Release/LTC Generator.app`. It stops with a message if a tool is missing or a test fails.

4. Install the app:

   ```
   cp -R "projects/macos/build/Build/Products/Release/LTC Generator.app" /Applications/
   ```

A copy built on the same Mac opens normally, without the `xattr` step.

## Development

Open `projects/macos/LTCGenerator.xcodeproj` in Xcode and run. Its first build phase compiles the Rust core as a static library (`projects/macos/build-core.sh`). Builds started in Xcode go to Xcode's DerivedData folder: Product → Show Build Folder in Finder.

## Test

```
./build-macos.sh                                                                  # everything, then the app
cargo test                                                                        # Rust core
xcodebuild -project projects/macos/LTCGenerator.xcodeproj -scheme LTCGenerator test  # Swift
LTC_OUT=/some/dir cargo test acceptance_files -- --ignored                        # writes sample files for ltcdump
LTC_IN=/some/file.wav cargo test read_external_file -- --ignored --nocapture      # reads a file, prints the result
```

## Icons

`app-icon.svg` is the source of `projects/macos/LTCGenerator/Assets.xcassets/AppIcon.appiconset`. To regenerate it (the only step that needs Node):

```
npx @tauri-apps/cli icon app-icon.svg -o /tmp/ltc-icons
iconutil -c iconset /tmp/ltc-icons/icon.icns -o /tmp/ltc-icons/LTC.iconset
cp /tmp/ltc-icons/LTC.iconset/*.png projects/macos/LTCGenerator/Assets.xcassets/AppIcon.appiconset/
```

## Layout

```
src/                    the Rust core, a library
  timecode.rs           Rate, Timecode, frame-number conversion (NDF/DF), wrap
  ltc.rs                timecode <-> 80 LTC bits
  encode.rs             bits -> half-bit runs (biphase-mark, exact edge timing)
  decode.rs             samples -> 80-bit frames (biphase-mark)
  wav.rs                RIFF header, LIST/INFO, sample packing and unpacking
  job.rs                Config (+ defaults), validation, filename, Derived, file writing
  read.rs               Reading: frame rate, timecode run and level of a file
  present.rs            display strings (rates, sizes, lengths, half-cells)
  ffi.rs                C interface for the app: JSON in, JSON out
projects/macos/
  LTCGenerator.xcodeproj  Xcode project (folders below are synchronized: files added there are built)
  LTCGenerator/           SwiftUI app: Generate and Read views, models, Core.swift (calls the Rust core)
  LTCGeneratorTests/      Swift tests
  LTCCore/                C header and module map of src/ffi.rs
  build-core.sh           build phase: the Rust core as a static library
  Info.plist              WAV as a document type (Open With, Dock icon)
build-macos.sh          tests, then the Release app
```
