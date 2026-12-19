<p align="center">
  <img src="app-icon.svg" width="128" height="128" alt="">
</p>

<h1 align="center">LTC Generator</h1>

<p align="center">
  <img src="docs/generate.png" width="420" alt="The Generate tab: track names, timecode, audio format, a picture of the first frame, and the resulting file">
  <img src="docs/read.png" width="420" alt="The Read tab: three files checked, two good and one with a timecode jump">
</p>

LTC Generator writes SMPTE 12M linear timecode (LTC) as a mono WAV file, and checks files that claim to be LTC.

**Generate.** Choose the frame rate, the start timecode and the length, plus an optional pre-roll that starts the timecode a few seconds early. As you type, the app shows where the file starts and ends, its length and size, and a picture of the first frame. The file is named after its settings, for example `LTC_01000000_5m_30_NDF_FPS_48k_16bit.wav`, with an optional project name, track number and track name in front.

**Read.** Drop LTC WAV files on the window to check them. The timecode comes from the audio, not the filename: frame rate, first and last timecode, length, format and peak level. The check is strict and names the first problem it finds, such as a jump in the timecode or a file that is not LTC at all.

A native SwiftUI app for macOS 15 or later on Apple Silicon, with the timecode, encoding and reading done by a Rust core.
