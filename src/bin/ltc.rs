//! The `ltc` command line: the same core as the macOS app, with no UI. Generates and checks LTC WAV files.
//! Holds no LTC logic: values are validated by the core, and the text shown is the app's (`ffi::summary`, `ffi::read_summary`).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand};
use ltc_generator::ffi::{read_summary, summary, ReadSummary};
use ltc_generator::job::{self, Config};
use ltc_generator::timecode::Timecode;
use serde_json::{json, Value};

/// Make and check SMPTE 12M linear timecode (LTC) WAV files.
///
/// Settings left out take the macOS app's defaults: 30 fps, start 01:00:00:00, 5 minutes, no pre-roll, 48000 Hz,
/// 16-bit, -6 dBFS. Errors go to stderr and the exit status is 1.
#[derive(Parser)]
#[command(name = "ltc", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Write an LTC WAV file and print its path
    Generate {
        #[command(flatten)]
        settings: Settings,
        /// Directory to write the generated file name into, or the file to write
        #[arg(short, long, default_value = ".", value_name = "PATH")]
        output: PathBuf,
        /// Overwrite an existing file
        #[arg(long)]
        force: bool,
    },
    /// Show the file name, first and last timecode, length and size for the settings, without writing
    Describe {
        #[command(flatten)]
        settings: Settings,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Check LTC WAV files and report what they contain; exit status 1 if any is not good
    Read {
        /// The files to check, in this order
        #[arg(required = true, value_name = "FILE")]
        files: Vec<PathBuf>,
        /// Print a JSON array instead of text
        #[arg(long)]
        json: bool,
    },
}

#[derive(Args)]
struct Settings {
    /// Frame rate (default 30)
    #[arg(long, value_parser = ["23.976", "24", "25", "29.97", "30"])]
    rate: Option<String>,
    /// Drop-frame counting; only at 29.97 and 30
    #[arg(long)]
    drop_frame: bool,
    /// Timecode of the start, not counting the pre-roll (default 01:00:00:00)
    #[arg(long, value_parser = parse_timecode, value_name = "HH:MM:SS:FF")]
    start: Option<Timecode>,
    /// Length in minutes of timecode, 1–1440 (default 5)
    #[arg(long, value_name = "N")]
    minutes: Option<u32>,
    /// Pre-roll in whole seconds, 0–600 (default 0)
    #[arg(long, value_name = "SECONDS")]
    preroll: Option<u32>,
    /// 44100 or 48000 (default 48000)
    #[arg(long, value_name = "HZ")]
    sample_rate: Option<u32>,
    /// 8, 16 or 24 (default 16)
    #[arg(long, value_name = "BITS")]
    bit_depth: Option<u8>,
    /// Level in dBFS, -18 to 0 (default -6)
    #[arg(long, allow_negative_numbers = true, value_name = "DB")]
    level: Option<i8>,
    /// Project name, the first part of the file name
    #[arg(long, value_name = "NAME")]
    project: Option<String>,
    /// Track name, the last part before LTC in the file name
    #[arg(long, value_name = "NAME")]
    track_name: Option<String>,
    /// Track number, 0–999
    #[arg(long, value_name = "N")]
    track_number: Option<u32>,
}

impl Settings {
    /// The app's defaults with these settings on top. The core validates the result.
    fn config(self) -> Config {
        let mut c = Config::default();
        if let Some(rate) = self.rate {
            c.rate = serde_json::from_value(Value::String(rate)).expect("clap accepts only the five rates");
        }
        c.drop_frame = self.drop_frame;
        if let Some(start) = self.start {
            c.start = start;
        }
        if let Some(v) = self.minutes {
            c.duration_minutes = v;
        }
        if let Some(v) = self.preroll {
            c.preroll_seconds = v;
        }
        if let Some(v) = self.sample_rate {
            c.sample_rate = v;
        }
        if let Some(v) = self.bit_depth {
            c.bit_depth = v;
        }
        if let Some(v) = self.level {
            c.level_db = v;
        }
        if let Some(v) = self.project {
            c.project_name = v;
        }
        if let Some(v) = self.track_name {
            c.track_name = v;
        }
        c.track_number = self.track_number;
        c
    }
}

/// `HH:MM:SS:FF`, with `;` or `:` between any of the fields. Whether the numbers exist is the core's to say.
fn parse_timecode(text: &str) -> Result<Timecode, String> {
    let bad = || format!("expected HH:MM:SS:FF, got {text:?}");
    let parts: Vec<u8> = text
        .split([':', ';'])
        .map(|part| part.parse().map_err(|_| bad()))
        .collect::<Result<_, _>>()?;
    match parts[..] {
        [hh, mm, ss, ff] => Ok(Timecode { hh, mm, ss, ff }),
        _ => Err(bad()),
    }
}

fn main() -> ExitCode {
    match run(Cli::parse().command) {
        Ok(status) => status,
        Err(message) => {
            eprintln!("ltc: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<ExitCode, String> {
    match command {
        Command::Generate { settings, output, force } => generate(&settings.config(), &output, force).map(|()| ExitCode::SUCCESS),
        Command::Describe { settings, json } => describe(&settings.config(), json).map(|()| ExitCode::SUCCESS),
        Command::Read { files, json } => Ok(read(&files, json)),
    }
}

fn generate(config: &Config, output: &Path, force: bool) -> Result<(), String> {
    let filename = job::describe(config)?.filename;
    let path = if output.is_dir() { output.join(filename) } else { output.to_path_buf() };
    if path.exists() && !force {
        return Err(format!("{} already exists; use --force to overwrite it", path.display()));
    }
    job::write_file(config, &path)?;
    println!("{}", path.display());
    Ok(())
}

fn describe(config: &Config, as_json: bool) -> Result<(), String> {
    let s = summary(config)?;
    if as_json {
        let mut value = serde_json::to_value(&s).expect("a summary is JSON");
        value.as_object_mut().expect("a summary is an object").remove("halfCells");
        print_json(&value);
    } else {
        print_rows(&[("Name", &s.filename), ("Starts at", &s.first_tc), ("Ends at", &s.last_tc), ("Length", &s.length), ("Size", &s.size)]);
    }
    Ok(())
}

fn read(files: &[PathBuf], as_json: bool) -> ExitCode {
    let mut all_good = true;
    let mut objects = Vec::new();
    for (i, file) in files.iter().enumerate() {
        let result = read_summary(file);
        all_good &= result.is_ok();
        if as_json {
            objects.push(match &result {
                Ok(s) => json!({"file": file, "summary": s}),
                Err(e) => json!({"file": file, "error": e}),
            });
            continue;
        }
        if files.len() > 1 {
            if i > 0 {
                println!();
            }
            println!("{}", file.display());
        }
        match result {
            Ok(s) => print_read_rows(&s),
            Err(message) => eprintln!("{}", with_path(file, &message)),
        }
    }
    if as_json {
        print_json(&Value::Array(objects));
    }
    if all_good {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// The core's open errors already name the file; the others do not.
fn with_path(file: &Path, message: &str) -> String {
    let path = file.display().to_string();
    if message.starts_with(&path) {
        message.to_string()
    } else {
        format!("{path}: {message}")
    }
}

fn print_read_rows(s: &ReadSummary) {
    print_rows(&[("Frame rate", &s.frame_rate), ("Starts at", &s.first_tc), ("Ends at", &s.last_tc), ("Length", &s.length), ("Format", &s.format), ("Level", &s.level)]);
}

fn print_rows(rows: &[(&str, &str)]) {
    let width = rows.iter().map(|(label, _)| label.chars().count()).max().unwrap_or(0);
    for (label, value) in rows {
        println!("{label:<width$}  {value}");
    }
}

fn print_json(value: &Value) {
    println!("{}", serde_json::to_string_pretty(value).expect("JSON prints"));
}
