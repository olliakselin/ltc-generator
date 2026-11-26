//! The core of the macOS app: timecode, LTC encoding and decoding, WAV files, generation and reading.
//! Knows nothing about the UI. `ffi` is the C interface the app links against (`projects/macos`).

mod decode;
mod encode;
pub mod ffi;
pub mod job;
mod ltc;
pub mod present;
pub mod read;
pub mod timecode;
mod wav;
