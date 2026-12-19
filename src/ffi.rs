//! C interface for the macOS app (`projects/macos`, declared in `LTCCore/ltc_core.h` there).
//!
//! Arguments and results are JSON in NUL-terminated UTF-8 strings; a `Config` is its serde JSON.
//! Every function returns `{"ok": value}` or `{"error": message}`, which the caller frees with `ltc_string_free`.

use std::ffi::{c_char, CStr, CString};
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::job::{self, Config};
use crate::{present, read};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Reply<T> {
    Ok(T),
    Error(String),
}

fn reply<T: Serialize>(result: Result<T, String>) -> *mut c_char {
    let reply = match result {
        Ok(value) => Reply::Ok(value),
        Err(error) => Reply::Error(error),
    };
    // serde_json escapes control characters, so the JSON has no interior NUL.
    CString::new(serde_json::to_string(&reply).expect("replies serialize")).expect("JSON has no NUL").into_raw()
}

/// # Safety
/// `text` is a valid NUL-terminated string.
unsafe fn text_arg(text: *const c_char) -> Result<String, String> {
    CStr::from_ptr(text).to_str().map(str::to_owned).map_err(|_| "The app passed text that is not UTF-8".to_string())
}

/// # Safety
/// `json` is a valid NUL-terminated string.
unsafe fn json_arg<T: DeserializeOwned>(json: *const c_char) -> Result<T, String> {
    serde_json::from_str(&text_arg(json)?).map_err(|e| format!("The app passed invalid input: {e}"))
}

/// What the Generate tab shows for a valid config.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub filename: String,
    pub first_tc: String,
    pub last_tc: String,
    pub length: String,
    pub size: String,
    /// The first frame as biphase-mark half-cells, for the waveform.
    pub half_cells: Vec<bool>,
}

pub fn summary(config: &Config) -> Result<Summary, String> {
    let d = job::describe(config)?;
    Ok(Summary {
        length: present::length_text(d.total_samples, config.sample_rate, d.total_frames),
        size: present::format_bytes(d.file_bytes),
        half_cells: present::half_cells(&d.preview_bits),
        filename: d.filename,
        first_tc: d.first_tc,
        last_tc: d.last_tc,
    })
}

/// What the Read tab shows for a good file, with the labels' values formatted as in `summary`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadSummary {
    pub frame_rate: String,
    pub first_tc: String,
    pub last_tc: String,
    pub length: String,
    pub format: String,
    pub level: String,
}

pub fn read_summary(path: &Path) -> Result<ReadSummary, String> {
    let r = read::read_file(path)?;
    Ok(ReadSummary {
        frame_rate: present::rate_text(r.rate, r.drop_frame),
        length: present::length_text(r.total_samples, r.sample_rate, r.total_frames),
        format: present::format_text(r.sample_rate, r.bit_depth),
        level: present::peak_text(r.level_db),
        first_tc: r.first_tc,
        last_tc: r.last_tc,
    })
}

/// `{"ok": Config}` with the default values.
#[no_mangle]
pub extern "C" fn ltc_default_config() -> *mut c_char {
    reply(Ok(Config::default()))
}

/// `{"ok": Summary}`, or the validation error for `config`.
///
/// # Safety
/// `config` is a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn ltc_describe(config: *const c_char) -> *mut c_char {
    reply(json_arg(config).and_then(|c| summary(&c)))
}

/// Writes the WAV file for `config` to `path`. `{"ok": null}` once it is written. Blocks: call off the main thread.
///
/// # Safety
/// `config` and `path` are valid NUL-terminated strings.
#[no_mangle]
pub unsafe extern "C" fn ltc_write_file(config: *const c_char, path: *const c_char) -> *mut c_char {
    reply(json_arg::<Config>(config).and_then(|c| job::write_file(&c, Path::new(&text_arg(path)?))))
}

/// `{"ok": ReadSummary}`, or why the file at `path` is not a good LTC file. Blocks: call off the main thread.
///
/// # Safety
/// `path` is a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn ltc_read_file(path: *const c_char) -> *mut c_char {
    reply(text_arg(path).and_then(|p| read_summary(Path::new(&p))))
}

/// Frees a string returned by any `ltc_` function.
///
/// # Safety
/// `text` was returned by an `ltc_` function and is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn ltc_string_free(text: *mut c_char) {
    if !text.is_null() {
        drop(CString::from_raw(text));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    /// Takes ownership of a returned string and parses it.
    fn take(text: *mut c_char) -> Value {
        let json = unsafe { CStr::from_ptr(text) }.to_str().unwrap().to_owned();
        unsafe { ltc_string_free(text) };
        serde_json::from_str(&json).unwrap()
    }

    fn c(text: &str) -> CString {
        CString::new(text).unwrap()
    }

    #[test]
    fn default_config_json() {
        let value = take(ltc_default_config());
        let config: Config = serde_json::from_value(value["ok"].clone()).unwrap();
        assert_eq!(config, Config::default());
        assert_eq!(value["ok"]["rate"], "30");
        assert_eq!(value["ok"]["trackNumber"], Value::Null);
    }

    #[test]
    fn describe_valid_and_invalid() {
        let config = json!({"rate": "29.97", "dropFrame": true, "start": {"hh": 1, "mm": 1, "ss": 0, "ff": 2},
                            "length": {"hh": 0, "mm": 1, "ss": 0, "ff": 0}, "prerollSeconds": 2});
        let value = take(unsafe { ltc_describe(c(&config.to_string()).as_ptr()) });
        let ok = &value["ok"];
        assert_eq!(ok["filename"], "LTC_01010002_1m_29_97_DF_FPS_48k_16bit_PR2s.wav");
        assert_eq!(ok["firstTc"], "01:00:58;00");
        assert_eq!(ok["lastTc"], "01:02:00;03");
        assert_eq!(ok["length"], "1 min 2 s · 1,860 frames");
        assert_eq!(ok["size"], "5.7 MiB");
        assert_eq!(ok["halfCells"].as_array().unwrap().len(), 160);

        let value = take(unsafe { ltc_describe(c(r#"{"length": {"hh": 0, "mm": 0, "ss": 0, "ff": 0}}"#).as_ptr()) });
        assert_eq!(value, json!({"error": "Length must be from one frame to 24 hours"}));

        let value = take(unsafe { ltc_describe(c(r#"{"colour": 1}"#).as_ptr()) });
        assert!(value["error"].as_str().unwrap().starts_with("The app passed invalid input: unknown field `colour`"));
    }

    #[test]
    fn write_then_read() {
        let dir = std::env::temp_dir().join(format!("ltc-generator-ffi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("one.wav");
        let config = json!({"rate": "25", "length": {"hh": 0, "mm": 1, "ss": 0, "ff": 0}, "bitDepth": 24});
        let path_c = c(path.to_str().unwrap());
        let written = take(unsafe { ltc_write_file(c(&config.to_string()).as_ptr(), path_c.as_ptr()) });
        assert_eq!(written, json!({"ok": null}));

        let value = take(unsafe { ltc_read_file(path_c.as_ptr()) });
        assert_eq!(
            value,
            json!({"ok": {"frameRate": "25 fps", "firstTc": "01:00:00:00", "lastTc": "01:00:59:24",
                          "length": "1 min 0 s · 1,500 frames", "format": "48000 Hz · 24-bit", "level": "−6.0 dBFS"}})
        );
        std::fs::remove_dir_all(&dir).unwrap();

        let value = take(unsafe { ltc_read_file(path_c.as_ptr()) });
        assert!(value["error"].as_str().unwrap().contains("one.wav"));
    }
}
