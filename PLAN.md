# LTC Generator desktop app — implementation plan

Clean-room desktop reimplementation of the LTC generator at https://elteesee.pehrhovey.net/ltc, plus a pre-roll input.
Reference behaviour below was measured black-box on 12/11/2026 by generating files on the site and decoding them. The site's JS is obfuscated; none of it is used. Own app name, own styling, no tip links, no site branding.

## 1. Reference behaviour (measured)

### Controls
| Control | Range | Default |
|---|---|---|
| Start timecode | HH 0–23, MM 0–59, SS 0–59, FF 0–(fps−1) | 01:00:00:00 |
| Duration | integer minutes, 1–1440 | 5 |
| Frame rate | 23.976 / 24 / 25 / 29.97 / 30 | 30 |
| Drop frame | checkbox, shown only for 29.97 and 30; cleared when another rate is selected | off |
| Sample rate | 44100 / 48000 | 48000 |
| Bit depth | 8 / 16 / 24 | 16 |
| Output level | slider −18…0 dBFS, step 1; shows "Amplitude: N%" = round(100·10^(dB/20)) | −6 |

Other UI: waveform preview canvas (biphase-mark square wave of the first bits, scaled by level, ±dBFS labels); "Generate" button which turns into "↓ Download <filename>" and reverts on any setting change; "Reset to defaults"; all settings persisted in localStorage.

### Output file
- WAV, PCM (format tag 1), mono. Chunk order: `fmt ` (16) → `data` → `LIST/INFO` (`ISFT`, `ICMT`).
- 8-bit unsigned, 16/24-bit signed little-endian.
- Pure square wave: exactly two sample values, ±round(fullscale · 10^(dB/20)). No rise-time shaping. 16-bit: −6 dB = ±16422, −3 dB = ±23197. 24-bit: 0 dB = ±8388607.
- First half bit-cell is negative.
- Frame count = minutes × 60 × nominal fps (24 for 23.976, 30 for 29.97). Duration is timecode time, not wall clock: a "1 min" 29.97 file is 1800 frames = 60.06 s.
- Fractional samples per frame (29.97 @ 48k = 1601.6) handled by rounding edge positions.
- Drop frame: bit 10 set; frames 00 and 01 skipped at each minute start except every 10th minute (01:00:59:29 → 01:01:00:02). Also applied at true 30 fps when checked.
- Wraps at 24 h (23:59:59:24 → 00:00:00:00 at 25 fps).
- User bits all 0. Bits 11, 27, 43, 58, 59 all 0.
- Sync word bits 64–79 = `0011 1111 1111 1101`.

### Filename
`LTC_{HHMMSSFF}_{N}mins_{rate}[_{NDF|DF}]_FPS_{sampleRate}x{bits}.wav`
- rate: `23_976`, `24`, `25`, `29_97`, `30`
- NDF/DF token present only for 29.97 and 30
- Verified examples:
  - `LTC_01000000_1mins_30_NDF_FPS_48000x16.wav`
  - `LTC_01005920_1mins_29_97_DF_FPS_48000x16.wav`
  - `LTC_00005928_1mins_30_DF_FPS_44100x24.wav`
  - `LTC_23595924_1mins_25_FPS_48000x8.wav`
  - `LTC_10000000_2mins_24_FPS_44100x8.wav`

### Site defects — do NOT replicate
1. Polarity-correction bit is never set, so frame-start polarity flips between frames. Ours: set it so every 80-bit frame has an even number of ones — bit 27 at 24/30-family rates, bit 59 at 25 fps.
2. At 23.976 the frames field max is 22.976; the value clamps to `22.976` and leaks into the filename (`LTC_00000022.976_…`). Ours: max 23.
3. Duration up to 1440 min is accepted although e.g. 48k/16-bit crosses the 4 GiB RIFF limit at ~745 min. Ours: reject when the file would exceed 4 GiB − 1.
4. 8-bit mapping is asymmetric (−18 dB → 144 / 111). Ours: 128 ± round(127·a).

## 2. New feature: pre-roll

- Input: whole seconds, 0–600, default 0. Persisted with the other settings, included in Reset.
- `prerollFrames = prerollSeconds × nominalFps` (timecode seconds, same unit as duration).
- `firstFrame = (frameNumber(startTC) − prerollFrames) mod framesPerDay`. Done in frame-number space, DF-aware, wraps backwards through midnight.
- Duration counts from the start TC: `totalFrames = prerollFrames + durationFrames`.
- UI shows derived read-only values: "File starts at" (first frame TC) and "Ends at" (last frame TC).
- Preview draws the actual first frame of the file (after pre-roll).
- Filename keeps the entered start TC and appends `_PR{n}s` before `.wav` only when pre-roll > 0:
  `LTC_01000000_5mins_30_NDF_FPS_48000x16_PR2s.wav`. Pre-roll 0 → identical to the site's name.

Vectors:
- 01:00:00:00, 30 NDF, 2 s → 00:59:58:00
- 00:00:01:00, 30 NDF, 2 s → 23:59:59:00
- 01:01:00;02, 29.97 DF, 2 s → 01:00:58;00
- 01:00:00:00, 25, 2 s → 00:59:58:00 (50 frames)

## 3. Stack

Tauri 2, Rust core, React + TypeScript + Vite frontend. Targets: macOS arm64, Windows x64. Built natively on each machine (`npm run tauri build`), unsigned.

All timecode/DSP/WAV logic lives in Rust — one source of truth. The frontend is a form: it holds settings, calls `describe` on every change, and calls `generate` with a path from the native save dialog. No fs plugin, no store plugin; only `tauri-plugin-dialog`. The Rust command writes with `std::fs`.

```
src-tauri/src/
  timecode.rs   Rate, Timecode, frame-number conversion (NDF/DF), wrap
  ltc.rs        frame number -> [u8; 80] bits
  encode.rs     bits -> samples (biphase-mark, exact edge timing)
  wav.rs        RIFF header, LIST/INFO, sample packing
  job.rs        Config, validation, filename, Derived
  lib.rs        tauri commands: describe, generate
src/
  api.ts        typed invoke wrappers + Config/Derived types
  settings.ts   defaults, localStorage load/save
  App.tsx
  components/   TimecodeInput, Segmented, LevelSlider, WaveformPreview
```

## 4. Core spec (Rust)

### Types
```rust
enum Rate { F23_976, F24, F25, F29_97, F30 }
// nominal(): 24,24,25,30,30   exact(): (24000,1001) (24,1) (25,1) (30000,1001) (30,1)
struct Config {
  rate: Rate, drop_frame: bool,
  start: Timecode,            // hh mm ss ff
  duration_minutes: u32,      // 1..=1440
  preroll_seconds: u32,       // 0..=600
  sample_rate: u32,           // 44100 | 48000
  bit_depth: u8,              // 8 | 16 | 24
  level_db: i8,               // -18..=0
}
struct Derived { filename, first_tc, last_tc, total_frames, total_samples, file_bytes, preview_bits: Vec<u8> /* 80 */ }
```

### Validation (fail fast, `Result<_, String>`, no clamping)
- field ranges as above; `ff < nominal`
- `drop_frame` only with F29_97 / F30
- DF start TC must exist: reject `ss == 0 && ff < 2 && mm % 10 != 0`
- `file_bytes <= u32::MAX`

### Frame numbering
- NDF: `fn = nominal·(3600h + 60m + s) + f`; `framesPerDay = 86400·nominal`
- DF (nominal 30): `fn = 30·(3600h + 60m + s) + f − 2·(M − M/10)`, `M = 60h + m`; `framesPerDay = 2_589_408`
- DF inverse: `d = fn / 17982; r = fn % 17982; fn += 18·d + if r >= 2 { 2·((r − 2) / 1798) } else { 0 }`, then decompose as NDF at 30
- `first = (fn(start) + framesPerDay − prerollFrames % framesPerDay) % framesPerDay`; frame i of the file = `(first + i) % framesPerDay`

### LTC frame (80 bits, LSB first within each BCD field)
| Bits | Content |
|---|---|
| 0–3 | frame units |
| 8–9 | frame tens |
| 10 | drop-frame flag |
| 16–19 / 24–26 | seconds units / tens |
| 32–35 / 40–42 | minutes units / tens |
| 48–51 / 56–57 | hours units / tens |
| 27 (24/30 family) or 59 (25) | polarity correction: set so the count of ones in the frame is even |
| 64–79 | sync `0011111111111101` |
| everything else | 0 |

### Encoding
- 160 half-bit slots per frame. Signal toggles at the start of every bit cell, and again mid-cell for a 1. Initial state chosen so the first half-cell is negative.
- Edge position of half-bit slot k (global index across the whole file), exact integer math in u64:
  `pos(k) = (k · sr · den + (num·160)/2) / (num·160)` with fps = num/den. No accumulated drift.
- `total_samples = pos(total_frames · 160)`.
- Amplitude: 16-bit `round(32767·a)`, 24-bit `round(8388607·a)`, 8-bit `128 ± round(127·a)`, `a = 10^(level_db/20)`.

### WAV
- Sizes are known up front: write the 44-byte header, stream samples through a `BufWriter`, then `LIST/INFO` with `ISFT` = app name and `ICMT` = "SMPTE 12M Linear Timecode", each null-terminated and padded to even length.
- Constant memory regardless of duration.

### Commands
- `describe(config) -> Result<Derived, String>` — pure, called on every UI change.
- `generate(config, path) -> Result<(), String>` — runs off the main thread (`#[tauri::command(async)]` + blocking task); creates/truncates `path`.

## 5. Frontend
- Same controls as §1 plus Pre-roll (s). Drop-frame checkbox rendered only for 29.97/30 and reset to off on switching to other rates. Frames max = nominal − 1.
- Derived panel: filename, "File starts at", "Ends at", file size. Validation error from `describe` shown inline; Generate disabled while an error exists.
- Generate: `save({ defaultPath: derived.filename, filters: [{ name: 'WAV', extensions: ['wav'] }] })` → `generate(config, path)` → show "Saved <path>" or the error. Cancelled dialog = no-op.
- Settings persisted to localStorage under one key; Reset restores defaults.
- WaveformPreview: canvas, draws `preview_bits` as biphase-mark at the current amplitude.

## 6. Tests (`cargo test`) — written before the UI
1. timecode: fn ↔ TC round-trip over a full DF day at minute boundaries; 01:00:59;29 + 1 → 01:01:00;02; 00:09:59;29 + 1 → 00:10:00;00; 23:59:59:29 + 1 → 00:00:00:00; the four pre-roll vectors in §2; invalid DF start rejected.
2. ltc: 01:00:00:00 @ 30 → only bit 48 + sync set (14 ones, parity bit 0); 01:00:00:01 → parity bit 27 = 1; same at 25 fps uses bit 59; every frame of a 1 min file has an even count of ones.
3. encode: test-only decoder round-trips the TC sequence for all 5 rates × 2 sample rates × DF on/off; sample counts: 30/48k/1 min = 2_880_000, 29.97/48k/1 min = 2_882_880, 23.976/44.1k/1 min = 2_648_646; only two distinct sample values; first sample negative.
4. wav: header fields; 30/48k/16-bit/1 min → data chunk 5_760_000 bytes, RIFF size = file size − 8; 8-bit unsigned; 24-bit 3-byte LE.
5. filename: the five verified names in §1; pre-roll suffix present only when > 0.
6. limits: 48k/24-bit/1440 min rejected; 44.1k/8-bit/1440 min accepted.

Acceptance (manual, per OS):
- `ltcdump` (ltc-tools / libltc) on a generated file: continuous TC, first frame = start − pre-roll, no discontinuity warnings, for 25 NDF, 29.97 DF, 23.976.
- A/B against a site file with identical settings and pre-roll 0: same filename, same frame count, same decoded TC sequence. Expected differences only: polarity bit, ±1 sample edge placement at fractional rates, total length ≤ 2 samples.

## 7. Milestones
1. Scaffold: `npm create tauri-app@latest` (React + TS), add dialog plugin, strip template.
2. Rust core (`timecode`, `ltc`, `encode`, `wav`, `job`) with pre-roll in `Config` from the start; tests 1–6 green.
3. Commands + `api.ts` types.
4. UI + settings persistence + preview.
5. Acceptance checks; `tauri build` on macOS arm64 and Windows x64.

## 8. Out of scope
User bits / date, stereo or multi-channel output, audio playback, batch generation, RF64, code signing / notarization, auto-update, the site's landing page.
