//! The `ltc` binary, run as a user would run it.

use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;

fn ltc(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ltc")).args(args).output().unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

/// An empty directory of its own under the system temp directory.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ltc-cli-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const SETTINGS: [&str; 16] = [
    "--rate", "25", "--start", "10:00:00:00", "--length", "1", "--preroll", "2", "--bit-depth", "24", "--project", "Gala",
    "--track-number", "3", "--track-name", "Opening",
];

#[test]
fn describe_with_the_defaults() {
    let out = ltc(&["describe"]);
    assert!(out.status.success());
    let text = stdout(&out);
    assert!(text.contains("LTC_01000000_5m_30_NDF_FPS_48k_16bit.wav"), "{text}");
    assert!(text.contains("Starts at  01:00:00:00"), "{text}");
    assert!(text.contains("Ends at    01:04:59:29"), "{text}");
    assert!(text.contains("5 min 0 s · 9,000 frames"), "{text}");
}

#[test]
fn length_is_minutes_or_a_typed_length_or_a_timecode() {
    let describe = |length: &str| stdout(&ltc(&["describe", "--rate", "25", "--length", length]));
    let minutes = describe("90");
    assert!(minutes.contains("LTC_01000000_1h30m_25_FPS_48k_16bit.wav"), "{minutes}");
    assert!(minutes.contains("Ends at    02:29:59:24"), "{minutes}");
    let typed = describe("1h2m30s");
    assert!(typed.contains("LTC_01000000_1h2m30s_25_FPS_48k_16bit.wav"), "{typed}");
    assert!(typed.contains("Ends at    02:02:29:24"), "{typed}");
    assert!(describe("30s").contains("LTC_01000000_30s_25_FPS"));
    assert!(describe("1m25s").contains("Length     1 min 25 s · 2,125 frames"));
    let exact = describe("00:03:30:12");
    assert!(exact.contains("LTC_01000000_3m30s12f_25_FPS_48k_16bit.wav"), "{exact}");
    assert!(exact.contains("Ends at    01:03:30:11"), "{exact}");
    assert_eq!(describe("00:05:00:00"), describe("5"));
    assert_eq!(describe("300s"), describe("5m"));

    let bad = ltc(&["describe", "--length", "00:00:00:30"]);
    assert_eq!(bad.status.code(), Some(1));
    assert!(stderr(&bad).contains("Length frames must be 0–29"), "{}", stderr(&bad));
    let zero = ltc(&["describe", "--length", "0"]);
    assert!(stderr(&zero).contains("Length must be from one frame to 24 hours"), "{}", stderr(&zero));
    for length in ["1441", "abc", "1:00", "30s1m"] {
        assert_ne!(ltc(&["describe", "--length", length]).status.code(), Some(0), "{length}");
    }
}

#[test]
fn describe_json_leaves_out_the_waveform() {
    let out = ltc(&["describe", "--json", "--rate", "29.97", "--drop-frame", "--start", "10;00;00;02", "--level", "-12"]);
    assert!(out.status.success(), "{}", stderr(&out));
    let value: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(value["filename"], "LTC_10000002_5m_29_97_DF_FPS_48k_16bit.wav");
    assert_eq!(value["firstTc"], "10:00:00;02");
    assert!(value.get("halfCells").is_none());
}

#[test]
fn generate_then_read() {
    let dir = scratch("roundtrip");
    let mut args = vec!["generate", "-o", dir.to_str().unwrap()];
    args.extend(SETTINGS);
    let out = ltc(&args);
    assert!(out.status.success(), "{}", stderr(&out));
    let path = dir.join("Gala_03_Opening_LTC_10000000_1m_25_FPS_48k_24bit_PR2s.wav");
    assert_eq!(stdout(&out).trim(), path.to_str().unwrap());
    assert!(path.is_file());

    let out = ltc(&["read", path.to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    let text = stdout(&out);
    assert!(text.contains("Frame rate  25 fps"), "{text}");
    assert!(text.contains("Starts at   09:59:58:00"), "{text}");
    assert!(text.contains("Ends at     10:00:59:24"), "{text}");
    assert!(text.contains("Format      48000 Hz · 24-bit"), "{text}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn generate_to_a_named_file_needs_force_to_overwrite() {
    let dir = scratch("force");
    let path = dir.join("click.wav");
    let args = ["generate", "--length", "1", "-o", path.to_str().unwrap()];
    assert!(ltc(&args).status.success());
    let again = ltc(&args);
    assert_eq!(again.status.code(), Some(1));
    assert!(stderr(&again).contains("already exists"), "{}", stderr(&again));
    assert!(ltc(&[&args[..], &["--force"]].concat()).status.success());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_cores_validation_messages_reach_stderr() {
    for (args, message) in [
        (&["describe", "--bit-depth", "12"][..], "Bit depth must be 8, 16 or 24"),
        (&["describe", "--rate", "25", "--drop-frame"], "Drop frame is only valid at 29.97 and 30 fps"),
        (&["describe", "--start", "25:00:00:00"], "Hours must be 0–23"),
        (&["describe", "--track-name", "a/b"], "Track name cannot contain '/'"),
    ] {
        let out = ltc(args);
        assert_eq!(out.status.code(), Some(1), "{args:?}");
        assert!(stdout(&out).is_empty());
        assert!(stderr(&out).contains(message), "{args:?}: {}", stderr(&out));
    }
}

#[test]
fn bad_arguments_are_a_usage_error() {
    for args in [&["describe", "--rate", "50"][..], &["describe", "--start", "1:00"], &["read"], &["nonsense"]] {
        assert_eq!(ltc(args).status.code(), Some(2), "{args:?}");
    }
}

#[test]
fn read_checks_every_file_and_fails_if_any_is_bad() {
    let dir = scratch("read");
    let good = dir.join("good.wav");
    assert!(ltc(&["generate", "--length", "1", "-o", good.to_str().unwrap()]).status.success());
    let bad = dir.join("bad.wav");
    std::fs::write(&bad, "not audio").unwrap();
    let missing = dir.join("missing.wav");
    let (good, bad, missing) = (good.to_str().unwrap(), bad.to_str().unwrap(), missing.to_str().unwrap());

    let out = ltc(&["read", bad, good, missing]);
    assert_eq!(out.status.code(), Some(1));
    let text = stdout(&out);
    assert!(text.starts_with(bad) && text.contains(&format!("\n{good}\n")), "{text}");
    assert!(text.contains("Frame rate  30 fps NDF"), "{text}");
    let errors = stderr(&out);
    assert!(errors.contains(&format!("{bad}: Not a WAV file")), "{errors}");
    assert_eq!(errors.matches(missing).count(), 1, "{errors}");

    let out = ltc(&["read", "--json", good, bad]);
    assert_eq!(out.status.code(), Some(1));
    let value: Value = serde_json::from_str(&stdout(&out)).unwrap();
    assert_eq!(value[0]["summary"]["frameRate"], "30 fps NDF");
    assert_eq!(value[1]["error"], "Not a WAV file");
    std::fs::remove_dir_all(dir).unwrap();
}
