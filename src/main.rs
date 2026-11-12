#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod decode;
mod encode;
mod job;
mod ltc;
mod read;
mod settings;
mod timecode;
mod view;
mod wav;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

use slint::winit_030::winit::event::WindowEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use job::Config;

slint::include_modules!();

struct State {
    config: Config,
    settings_path: PathBuf,
    /// Last line of the log: settings or save result. Cleared by the next edit.
    notice: Option<String>,
    busy: bool,
}

fn strings(items: &[&str]) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(items.iter().map(|s| SharedString::from(*s)).collect::<Vec<_>>()))
}

/// Writes every display value from `state` into the window.
fn render(ui: &AppWindow, state: &State) {
    let c = &state.config;
    ui.set_project_name(c.project_name.as_str().into());
    ui.set_track_name(c.track_name.as_str().into());
    ui.set_track_number(view::int_text(c, Field::TrackNumber).into());
    ui.set_hours(view::int_text(c, Field::Hours).into());
    ui.set_minutes(view::int_text(c, Field::Minutes).into());
    ui.set_seconds(view::int_text(c, Field::Seconds).into());
    ui.set_frames(view::int_text(c, Field::Frames).into());
    ui.set_frame_separator(if c.drop_frame { ";" } else { ":" }.into());
    ui.set_duration(view::int_text(c, Field::Duration).into());
    ui.set_preroll(view::int_text(c, Field::Preroll).into());
    ui.set_rate_index(view::index_of(&view::RATES, c.rate) as i32);
    ui.set_drop_frame_allowed(c.rate.allows_drop_frame());
    ui.set_drop_frame(c.drop_frame);
    ui.set_sample_rate_index(view::index_of(&view::SAMPLE_RATES, c.sample_rate) as i32);
    ui.set_bit_depth_index(view::index_of(&view::BIT_DEPTHS, c.bit_depth) as i32);
    ui.set_level_db(c.level_db.into());
    ui.set_level_text(view::level_text(c.level_db).into());
    ui.set_amplitude_text(view::amplitude_text(c.level_db).into());
    ui.set_busy(state.busy);

    let mut log = Vec::new();
    match job::describe(c) {
        Ok(derived) => {
            let wave = view::waveform(&derived.preview_bits, c.level_db);
            ui.set_wave_commands(wave.commands.into());
            ui.set_wave_cells(wave.cells as i32);
            ui.set_wave_guides(ModelRc::new(VecModel::from(wave.guides.to_vec())));
            ui.set_wave_has_level_label(wave.level_label.is_some());
            if let Some((text, y)) = wave.level_label {
                ui.set_wave_level_label(text.into());
                ui.set_wave_level_label_y(y);
            }
            ui.set_has_derived(true);
            log.extend(view::derived_lines(&derived, c.sample_rate));
        }
        Err(error) => {
            ui.set_has_derived(false);
            log.push(error);
        }
    }
    log.extend(state.notice.clone());
    ui.set_log(log.join("\n").into());
}

/// Applies an edit, saves the settings and re-renders.
fn change(ui: &AppWindow, state: &RefCell<State>, apply: impl FnOnce(&mut Config)) {
    let mut s = state.borrow_mut();
    apply(&mut s.config);
    s.notice = settings::save(&s.settings_path, &s.config).err();
    ui.set_log_follow(false);
    render(ui, &s);
}

/// The files of the last Open… or drop. Only the UI thread touches it; the mutex lets reader threads hand it back.
#[derive(Default)]
struct Reads {
    /// Goes up with every Open… or drop, so that results for files no longer listed are discarded.
    batch: u64,
    entries: Vec<view::ReadEntry>,
}

/// Empties the Read log for the files of a new Open… or drop.
fn start_batch(reads: &Mutex<Reads>) {
    let mut r = reads.lock().unwrap();
    r.batch += 1;
    r.entries.clear();
}

/// Lists `path` in the Read log and reads it on its own thread.
fn start_read(ui: &AppWindow, reads: &Arc<Mutex<Reads>>, path: PathBuf) {
    let (batch, index) = {
        let mut r = reads.lock().unwrap();
        r.entries.push((path.clone(), None));
        ui.set_read_log(view::read_log(&r.entries).into());
        (r.batch, r.entries.len() - 1)
    };
    let (weak, reads) = (ui.as_weak(), reads.clone());
    std::thread::spawn(move || {
        let result = read::read_file(&path);
        weak.upgrade_in_event_loop(move |ui| {
            let mut r = reads.lock().unwrap();
            if r.batch == batch {
                r.entries[index].1 = Some(result);
                ui.set_read_log(view::read_log(&r.entries).into());
            }
        })
        .expect("event loop is running");
    });
}

fn main() {
    // Dropped files arrive through the winit backend's event hook.
    slint::BackendSelector::new().backend_name("winit".into()).select().expect("winit backend is available");
    let ui = AppWindow::new().expect("window can be created");
    let platform = ui.global::<Platform>();
    if cfg!(target_os = "macos") {
        platform.set_mono_font("Menlo".into());
        platform.set_clear_icon_width(0.0);
    } else {
        platform.set_mono_font(if cfg!(target_os = "windows") { "Consolas" } else { "DejaVu Sans Mono" }.into());
        platform.set_clear_icon_width(19.0);
    }
    ui.set_rate_labels(strings(&view::RATE_LABELS));
    ui.set_sample_rate_labels(strings(&view::SAMPLE_RATE_LABELS));
    ui.set_bit_depth_labels(strings(&view::BIT_DEPTH_LABELS));

    // An unreadable settings file is reported and replaced by defaults; it is overwritten on the next change.
    let settings_path = settings::path();
    let (config, notice) = match settings::load(&settings_path) {
        Ok(config) => (config, None),
        Err(error) => (Config::default(), Some(error)),
    };
    let state = Rc::new(RefCell::new(State { config, settings_path, notice, busy: false }));
    render(&ui, &state.borrow());

    let handle = |f: fn(&AppWindow, &RefCell<State>, i32)| {
        let (weak, state) = (ui.as_weak(), state.clone());
        move |value: i32| f(&weak.unwrap(), &state, value)
    };
    ui.on_rate_selected(handle(|ui, state, i| change(ui, state, |c| view::set_rate(c, view::RATES[i as usize]))));
    ui.on_sample_rate_selected(handle(|ui, state, i| {
        change(ui, state, |c| c.sample_rate = view::SAMPLE_RATES[i as usize])
    }));
    ui.on_bit_depth_selected(handle(|ui, state, i| change(ui, state, |c| c.bit_depth = view::BIT_DEPTHS[i as usize])));

    {
        let (weak, state) = (ui.as_weak(), state.clone());
        ui.on_edited(move |field, text| change(&weak.unwrap(), &state, |c| view::edit(c, field, &text)));
    }
    {
        let (weak, state) = (ui.as_weak(), state.clone());
        ui.on_step(move |field, delta| change(&weak.unwrap(), &state, |c| view::step(c, field, delta)));
    }
    {
        let (weak, state) = (ui.as_weak(), state.clone());
        ui.on_drop_frame_toggled(move |checked| change(&weak.unwrap(), &state, |c| c.drop_frame = checked));
    }
    {
        let (weak, state) = (ui.as_weak(), state.clone());
        ui.on_level_changed(move |value| change(&weak.unwrap(), &state, |c| c.level_db = value.round() as i8));
    }
    {
        let (weak, state) = (ui.as_weak(), state.clone());
        ui.on_reset(move || change(&weak.unwrap(), &state, |c| *c = Config::default()));
    }
    {
        let (weak, state) = (ui.as_weak(), state.clone());
        ui.on_generate(move || {
            let ui = weak.unwrap();
            let config = state.borrow().config.clone();
            let filename = job::describe(&config).expect("Generate is enabled only for a valid config").filename;
            let Some(path) = rfd::FileDialog::new().set_file_name(&filename).add_filter("WAV", &["wav"]).save_file()
            else {
                return;
            };
            {
                let mut s = state.borrow_mut();
                s.busy = true;
                s.notice = None;
                render(&ui, &s);
            }
            let weak = ui.as_weak();
            std::thread::spawn(move || {
                let message = match job::write_file(&config, &path) {
                    Ok(()) => format!("Saved {}", path.display()),
                    Err(error) => error,
                };
                weak.upgrade_in_event_loop(move |ui| ui.invoke_write_finished(message.into()))
                    .expect("event loop is running");
            });
        });
    }
    {
        let (weak, state) = (ui.as_weak(), state.clone());
        ui.on_write_finished(move |message| {
            let ui = weak.unwrap();
            let mut s = state.borrow_mut();
            s.busy = false;
            s.notice = Some(message.into());
            ui.set_log_follow(true);
            render(&ui, &s);
        });
    }

    let reads = Arc::new(Mutex::new(Reads::default()));
    {
        let (weak, reads) = (ui.as_weak(), reads.clone());
        ui.on_open(move || {
            let Some(paths) = rfd::FileDialog::new().add_filter("WAV", &["wav"]).pick_files() else {
                return;
            };
            start_batch(&reads);
            for path in paths {
                start_read(&weak.unwrap(), &reads, path);
            }
        });
    }
    {
        // winit reports each file on its own: `HoveredFile` when the drag enters the window, `DroppedFile` on the drop.
        // The files dropped since the last hover are one batch.
        let weak = ui.as_weak();
        let mut new_drop = true;
        ui.window().on_winit_window_event(move |_, event| {
            match event {
                WindowEvent::HoveredFile(_) => new_drop = true,
                WindowEvent::DroppedFile(path) => {
                    let ui = weak.unwrap();
                    if std::mem::take(&mut new_drop) {
                        start_batch(&reads);
                    }
                    ui.set_tab_index(1);
                    start_read(&ui, &reads, path.clone());
                }
                _ => {}
            }
            EventResult::Propagate
        });
    }

    ui.run().expect("event loop runs");
}
