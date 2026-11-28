//! Headless tests of the window in `main.rs`, run under Xvfb.
//!
//! FLTK pins its window asserts to the thread that first uses them, so every window scenario runs from `ui_scenarios`, on one thread.

use super::*;
use crate::dialog::fake::{ANSWERS, Answers, DROP_TEXT, SHOWN};
use chrono::{Local, TimeZone};
use fltk::group::Group;
use std::{
    fs,
    panic::catch_unwind,
    sync::{Mutex, MutexGuard, PoisonError},
};

/// A 1x1 RGBA PNG that the image decoder accepts.
const ONE_PX_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d,
    0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01,
    0x08, 0x06, 0x00, 0x00, 0x00, 0x1f, 0x15, 0xc4, 0x89, 0x00, 0x00, 0x00,
    0x0d, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x64, 0x60, 0xf8, 0x5f,
    0x0f, 0x00, 0x02, 0x87, 0x01, 0x80, 0xeb, 0x47, 0xba, 0x92, 0x00, 0x00,
    0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// Held by the window test and by the tests that check translated text, since the window test switches the language.
static LANGUAGE: Mutex<()> = Mutex::new(());

fn language_lock() -> MutexGuard<'static, ()> {
    LANGUAGE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A built application, its windows closed when it goes out of scope.
struct Harness(Rc<RefCell<Application>>);

impl Harness {
    fn new() -> Self {
        SHOWN.with_borrow_mut(Vec::clear);
        DROP_TEXT.with_borrow_mut(|text| *text = None);
        ANSWERS.with_borrow_mut(|answers| *answers = Answers::default());

        let app = Application::build();
        app.borrow_mut().retranslate(Some("en"));
        Self(app)
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        let mut app = self.0.borrow_mut();
        if let Some(about) = app.about_window.take() {
            Window::delete(about);
        }

        Window::delete(app.window.clone());
    }
}

macro_rules! invoke {
    ($harness:ident, $app:ident, $widget:ident) => {{
        let mut widget = $app.$widget.clone();
        drop($app);
        widget.do_callback();
        $app = $harness.0.borrow_mut();
    }};
    ($app:ident, $widget:ident) => {{
        let mut widget = $app.$widget.clone();
        drop($app);
        widget.do_callback();
    }};
}

/// Sets the answers the next modal questions get, in order.
fn answer(
    choices: &[Option<i32>],
    inputs: &[Option<&str>],
    files: &[Option<&str>],
) {
    ANSWERS.with_borrow_mut(|answers| {
        answers.choices = choices.iter().copied().collect();
        answers.inputs = inputs
            .iter()
            .map(|input| input.map(str::to_owned))
            .collect();
        answers.files =
            files.iter().map(|file| file.map(str::to_owned)).collect();
    });
}

fn shown() -> Vec<String> {
    SHOWN.with_borrow(Clone::clone)
}

fn clear_shown() {
    SHOWN.with_borrow_mut(Vec::clear);
}

fn only_run(output: &Path) -> PathBuf {
    let mut entries = fs::read_dir(output).unwrap();
    let run = entries.next().unwrap().unwrap().path();
    assert!(entries.next().is_none());
    run
}

fn add_preview_asset(app: &mut Application, path: &Path) {
    let name = PathBuf::from(path.file_name().unwrap());
    app.add_asset(path.to_path_buf(), name.clone(), name);
}

fn list_lines(app: &Application) -> Vec<String> {
    (1..=app.file_list.size())
        .filter_map(|line| app.file_list.text(line))
        .map(|line| line.replace('\\', "/"))
        .collect()
}

fn sorted(mut lines: Vec<String>) -> Vec<String> {
    lines.sort();
    lines
}

fn engine_items(app: &Application) -> Vec<String> {
    let menu = app.output_engine_select.menu_button();
    (0..menu.size())
        .filter_map(|index| menu.text(index))
        .collect()
}

/// Selects `line` as a click does: it becomes the current line and runs the list's callback.
fn path_str(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn touch(path: &Path) {
    write_with_parents(path, b"x").unwrap();
}

fn one_px_image() -> PreviewImage {
    PreviewImage::Png(PngImage::from_data(ONE_PX_PNG).unwrap())
}

/// An MP4 with a movie header and no tracks: a container with no audio track.
fn mp4_without_audio() -> Vec<u8> {
    fn atom(kind: [u8; 4], body: &[u8]) -> Vec<u8> {
        let mut atom = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        atom.extend_from_slice(&kind);
        atom.extend_from_slice(body);
        atom
    }

    let mut ftyp = b"isom".to_vec();
    ftyp.extend_from_slice(&0u32.to_be_bytes());
    ftyp.extend_from_slice(b"isom");

    // Version 0 movie header: timescale at 12, rate at 16, volume at 20.
    let mut mvhd = vec![0u8; 100];
    mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
    mvhd[16..20].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    mvhd[20..22].copy_from_slice(&0x0100u16.to_be_bytes());

    [
        atom(*b"ftyp", &ftyp),
        atom(*b"moov", &atom(*b"mvhd", &mvhd)),
    ]
    .concat()
}

/// A player with no stream, which the tests of the playback controls use.
fn test_player(id: u64, seconds: i64) -> AudioPlayer {
    AudioPlayer {
        id,
        _stream: None,
        paused: Arc::new(AtomicBool::new(false)),
        seek_pos: Arc::new(AtomicU64::new(u64::MAX)),
        duration: Time::try_new(seconds, 0).unwrap(),
    }
}

/// The first button labelled `label` inside `group`, at any depth.
fn find_button(group: &Group, label: &str) -> Option<Button> {
    for index in 0..group.children() {
        let Some(child) = group.child(index) else {
            continue;
        };

        if child.label() == label {
            return Button::from_dyn_widget(&child);
        }

        if let Some(inner) = Group::from_dyn_widget(&child)
            && let Some(found) = find_button(&inner, label)
        {
            return Some(found);
        }
    }

    None
}

fn remove_drops_only_the_selected_entries() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.state = State::DecryptAsset;

    for name in ["a", "b", "c", "d"] {
        add_preview_asset(&mut app, Path::new(&format!("www/{name}.rpgmvp")));
    }
    assert_eq!(
        list_lines(&app),
        ["a.rpgmvp", "b.rpgmvp", "c.rpgmvp", "d.rpgmvp"]
    );

    app.file_list.select(2);
    app.file_list.select(4);
    invoke!(harness, app, remove_button);

    assert_eq!(list_lines(&app), ["a.rpgmvp", "c.rpgmvp"]);
    let mapped: Vec<String> = app
        .file_list_map
        .keys()
        .map(|path| path_str(path))
        .collect();
    assert_eq!(mapped, ["www/a.rpgmvp", "www/c.rpgmvp"]);

    // Nothing selected: nothing is removed.
    invoke!(harness, app, remove_button);
    assert_eq!(list_lines(&app).len(), 2);
}

fn remove_drops_the_selected_archive_entries() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.state = State::DecryptArchive;
    app.archive_files = vec![
        archive_file("Data/a.rxdata", 0),
        archive_file("Data/b.rxdata", 1),
        archive_file("Data/c.rxdata", 2),
    ];
    app.refill_file_list();

    app.file_list.select(1);
    invoke!(harness, app, remove_button);

    assert_eq!(list_lines(&app), ["Data/b.rxdata", "Data/c.rxdata"]);
    let paths: Vec<&str> = app
        .archive_files
        .iter()
        .map(|file| file.path.as_str())
        .collect();
    assert_eq!(paths, ["Data/b.rxdata", "Data/c.rxdata"]);
}

fn import_preserves_relative_labels_and_asks_about_mixed_inputs() {
    let dir = TempDir::new("ui-parse-modes");
    let root = dir.path();
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();

    let assets = root.join("assets");
    touch(&assets.join("www/img/a.png"));
    touch(&assets.join("www/b.ogg"));
    app.mode = Mode::Encrypt;
    app.import_paths(std::slice::from_ref(&assets));
    assert!(matches!(app.state, State::EncryptAsset));
    assert_eq!(sorted(list_lines(&app)), ["www/b.ogg", "www/img/a.png"]);
    assert_eq!(engine_items(&app), ["MV", "MZ"]);
    assert_eq!(app.process_button.label(), "Encrypt");
    assert!(app.process_button.visible());
    assert_eq!(shown().len(), 0);

    // Encrypted files are not imported in Encrypt mode.
    let decrypt_dir = root.join("decrypt");
    touch(&decrypt_dir.join("x.rpgmvp"));
    app.import_paths(std::slice::from_ref(&decrypt_dir));
    assert_eq!(sorted(list_lines(&app)), ["www/b.ogg", "www/img/a.png"]);
    assert!(matches!(app.state, State::EncryptAsset));
    assert_eq!(shown(), ["No eligible files were found."]);

    app.mode = Mode::Decrypt;
    app.import_paths(std::slice::from_ref(&decrypt_dir));
    assert!(matches!(app.state, State::DecryptAsset));
    assert_eq!(list_lines(&app), ["x.rpgmvp"]);
    assert_eq!(engine_items(&app).len(), 0);
    assert_eq!(app.process_button.label(), "Decrypt");

    // The user can cancel an ambiguous import without losing the current list.
    write_two_entry_archive(&decrypt_dir.join("Game.rgss3a"));
    let files = collect_files(std::slice::from_ref(&decrypt_dir)).unwrap();
    let archive_first = files[0].state == State::DecryptArchive;
    app.import_paths(std::slice::from_ref(&decrypt_dir));
    assert_eq!(list_lines(&app), ["x.rpgmvp"]);
    assert!(shown().last().unwrap().contains("Decrypt assets"));

    answer(&[], &[Some(if archive_first { "1" } else { "2" })], &[]);
    app.import_paths(&[decrypt_dir]);
    assert_eq!(app.state, State::DecryptArchive);
    assert_eq!(list_lines(&app), ["Data/a.rxdata", "Data/b.rxdata"]);
}

fn parse_files_keeps_the_archive_mode_for_an_undecided_folder() {
    let dir = TempDir::new("ui-parse-undecided");
    let root = dir.path();
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();

    let game = root.join("Game.rgss3a");
    fs::write(
        &game,
        build_archive(
            vec![
                (b"Data\\a.rxdata".to_vec(), b"alpha".to_vec()),
                (b"Graphics\\b.png".to_vec(), b"beta".to_vec()),
            ],
            Engine::Vxace,
        ),
    )
    .unwrap();
    app.import_paths(std::slice::from_ref(&game));
    assert!(matches!(app.state, State::DecryptArchive));
    assert_eq!(list_lines(&app), ["Data/a.rxdata", "Graphics/b.png"]);
    assert_eq!(app.process_button.label(), "Decrypt");

    // A folder whose files say nothing about the mode leaves the list alone.
    let unknown = root.join("unknown");
    touch(&unknown.join("Game.exe"));
    app.import_paths(std::slice::from_ref(&unknown));
    assert!(matches!(app.state, State::DecryptArchive));
    assert_eq!(list_lines(&app), ["Data/a.rxdata", "Graphics/b.png"]);
    assert_eq!(shown(), ["No eligible files were found."]);
}

fn parse_files_lists_nothing_for_fonts_only() {
    let dir = TempDir::new("ui-parse-fonts");
    let root = dir.path();
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();

    // RPG Maker encrypts no fonts, so a folder of only fonts under `www` has nothing to encrypt.
    let fonts = root.join("fonts");
    touch(&fonts.join("www/Fonts/x.ttf"));
    app.import_paths(std::slice::from_ref(&fonts));
    assert_eq!(app.state, State::None);
    assert_eq!(list_lines(&app).len(), 0);
    assert_eq!(shown(), ["No eligible files were found."]);
}

/// Writes an archive at `path` with `Data/a.rxdata` and `Data/b.rxdata`.
fn write_two_entry_archive(path: &Path) {
    fs::write(
        path,
        build_archive(
            vec![
                (b"Data\\a.rxdata".to_vec(), b"alpha".to_vec()),
                (b"Data\\b.rxdata".to_vec(), b"beta".to_vec()),
            ],
            Engine::Vxace,
        ),
    )
    .unwrap();
}

fn decrypt_archive_writes_the_selected_entries() {
    let dir = TempDir::new("ui-decrypt-archive");
    let root = dir.path();
    let archive = root.join("Game.rgss3a");
    write_two_entry_archive(&archive);
    let out = root.join("out");
    fs::create_dir_all(&out).unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.import_paths(std::slice::from_ref(&archive));
    app.output_dir_input.set_value(&path_str(&out));
    app.file_list.select(1);

    invoke!(app, process_button);

    assert_eq!(
        fs::read(only_run(&out).join("Data/a.rxdata")).unwrap(),
        b"alpha"
    );
    assert!(!only_run(&out).join("Data/b.rxdata").exists());
}

fn decrypt_archive_names_the_run_folder_after_the_archive() {
    let dir = TempDir::new("ui-decrypt-run");
    let root = dir.path();
    let archive = root.join("Game.rgss3a");
    write_two_entry_archive(&archive);
    let runs_root = root.join("runs");
    fs::create_dir_all(&runs_root).unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.import_paths(std::slice::from_ref(&archive));

    // The process button writes into a folder named after the archive's extension and the time.
    app.output_dir_input.set_value(&path_str(&runs_root));
    invoke!(harness, app, deselect_all_button);
    app.file_list.select(2);
    let mut process = app.process_button.clone();
    drop(app);
    process.do_callback();

    let runs: Vec<PathBuf> = fs::read_dir(&runs_root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(runs.len(), 1);
    let run_name = runs[0].file_name().unwrap().to_string_lossy().into_owned();
    assert!(run_name.starts_with("rgss3a-decrypted_"), "{run_name}");
    assert_eq!(fs::read(runs[0].join("Data/b.rxdata")).unwrap(), b"beta");
}

fn decrypt_archive_refuses_two_entries_with_one_name() {
    let dir = TempDir::new("ui-decrypt-dup");
    let root = dir.path();
    // Two entries with one name would be written to the same file: nothing is written.
    let dup = root.join("Dup.rgss3a");
    fs::write(
        &dup,
        build_archive(
            vec![
                (b"Data\\a.rxdata".to_vec(), b"one".to_vec()),
                (b"Data\\a.rxdata".to_vec(), b"two".to_vec()),
            ],
            Engine::Vxace,
        ),
    )
    .unwrap();
    let dup_out = root.join("dup-out");
    fs::create_dir_all(&dup_out).unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.import_paths(std::slice::from_ref(&dup));
    app.output_dir_input.set_value(&path_str(&dup_out));
    invoke!(harness, app, select_all_button);
    invoke!(app, process_button);

    assert_eq!(
        shown(),
        ["Aborting decryption: Several files would be written to \
          Data/a.rxdata."]
    );
    assert!(fs::read_dir(&dup_out).unwrap().next().is_none());
}

fn decrypt_archive_refuses_an_empty_selection_or_a_bad_output_dir() {
    let dir = TempDir::new("ui-decrypt-refuse");
    let root = dir.path();
    let archive = root.join("Game.rgss3a");
    write_two_entry_archive(&archive);
    let out = root.join("out");
    fs::create_dir_all(&out).unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.import_paths(std::slice::from_ref(&archive));
    app.output_dir_input.set_value(&path_str(&out));

    // Nothing selected.
    invoke!(harness, app, deselect_all_button);
    invoke!(harness, app, process_button);
    assert_eq!(shown(), ["No files selected."]);

    // An output directory that is empty, missing or a file stops the decryption before anything is written.
    let missing = path_str(&root.join("missing"));
    let archive_path = path_str(&archive);
    invoke!(harness, app, select_all_button);
    for (value, message) in [
        ("", "Output directory not specified."),
        (missing.as_str(), "Output directory does not exist."),
        (
            archive_path.as_str(),
            "Output directory is not a directory.",
        ),
    ] {
        clear_shown();
        app.output_dir_input.set_value(value);
        invoke!(harness, app, process_button);
        assert_eq!(shown(), [message]);
    }
    assert!(!out.join("Data/b.rxdata").exists());
}

fn decrypt_assets_writes_each_asset_under_its_decrypted_name() {
    let dir = TempDir::new("ui-decrypt-assets");
    let root = dir.path();
    let plain = root.join("plain/www/img/www/x.png");
    write_with_parents(&plain, PLAIN_PNG).unwrap();
    let enc = root.join("enc");
    encrypt_asset_to(
        &plain,
        FileType::Png,
        &key_from_text(rpgmasd::DEFAULT_KEY).unwrap(),
        &enc.join("www/img/www/x.rpgmvp"),
    )
    .unwrap();

    let out = root.join("out");
    fs::create_dir_all(&out).unwrap();
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.import_paths(std::slice::from_ref(&enc));
    app.output_dir_input.set_value(&path_str(&out));
    invoke!(harness, app, select_all_button);

    invoke!(harness, app, process_button);

    assert_eq!(
        fs::read(only_run(&out).join("www/img/www/x.png")).unwrap(),
        PLAIN_PNG
    );

    // The same asset from two folders would be written to one name.
    clear_shown();
    let source = fs::read(enc.join("www/img/www/x.rpgmvp")).unwrap();
    let dup = root.join("dup");
    for copy in ["a", "b"] {
        write_with_parents(&dup.join(copy).join("www/img/x.rpgmvp"), &source)
            .unwrap();
    }
    let dup_out = root.join("dup-out");
    fs::create_dir_all(&dup_out).unwrap();
    app.import_paths(std::slice::from_ref(&dup));
    app.output_dir_input.set_value(&path_str(&dup_out));
    invoke!(harness, app, select_all_button);
    invoke!(app, process_button);

    assert_eq!(
        shown()
            .into_iter()
            .map(|msg| msg.replace('\\', "/"))
            .collect::<Vec<_>>(),
        ["Aborting decryption: Several files would be written to \
          www/img/x.png."]
    );
    assert!(fs::read_dir(&dup_out).unwrap().next().is_none());
}

fn decrypt_mz_m4a_with_a_game_key_keeps_its_path_and_bytes() {
    let dir = TempDir::new("ui-decrypt-mz-m4a");
    let game = dir.path().join("game");
    let output = dir.path().join("output");
    let source = game.join("audio/bgm/theme.m4a_");
    let mut plain = include_bytes!("../../tests/fixtures/tone.m4a").to_vec();
    plain[8..12].copy_from_slice(b"isom");
    let encrypted =
        encrypt(&plain, FileType::M4a, rpgmasd::DEFAULT_KEY).unwrap();
    write_with_parents(&source, &encrypted).unwrap();
    fs::create_dir(&output).unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.import_paths(&[game]);
    app.output_dir_input.set_value(&path_str(&output));
    app.file_list.select(1);
    answer(&[Some(0)], &[Some(rpgmasd::DEFAULT_KEY)], &[]);
    invoke!(app, process_button);

    assert_eq!(
        fs::read(only_run(&output).join("audio/bgm/theme.m4a")).unwrap(),
        plain
    );
}

/// A plain `www` PNG, and the key file: that PNG encrypted with the default key.
fn asset_key_fixture(root: &Path) -> (PathBuf, String) {
    let plain_root = root.join("plain/www");
    write_with_parents(&plain_root.join("img/x.png"), PLAIN_PNG).unwrap();

    // The key source is an asset encrypted with the default key.
    let key_source = root.join("key");
    encrypt_asset_to(
        &plain_root.join("img/x.png"),
        FileType::Png,
        &key_from_text(rpgmasd::DEFAULT_KEY).unwrap(),
        &key_source.join("www/img/x.rpgmvp"),
    )
    .unwrap();
    (plain_root, path_str(&key_source.join("www/img/x.rpgmvp")))
}

fn encrypt_assets_asks_for_the_key_and_writes_the_assets() {
    let dir = TempDir::new("ui-encrypt-assets");
    let root = dir.path();
    let (plain_root, key_file) = asset_key_fixture(root);

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.mode = Mode::Encrypt;
    app.import_paths(std::slice::from_ref(&plain_root));
    invoke!(harness, app, select_all_button);
    let out = root.join("out");
    fs::create_dir_all(&out).unwrap();
    app.output_dir_input.set_value(&path_str(&out));

    // No engine chosen.
    invoke!(harness, app, process_button);
    assert_eq!(shown(), ["Output engine not specified."]);
    assert!(fs::read_dir(&out).unwrap().next().is_none());

    // Engine MV, key typed in.
    clear_shown();
    app.output_engine_select.set_value_index(0);
    answer(&[Some(0)], &[Some(rpgmasd::DEFAULT_KEY)], &[]);
    invoke!(harness, app, process_button);

    let encrypted = fs::read(only_run(&out).join("www/img/x.rpgmvp")).unwrap();
    assert_eq!(
        strip_asset_header(encrypted, FileType::Png).unwrap(),
        PLAIN_PNG
    );

    // Key taken from a file.
    clear_shown();
    let out_from_file = root.join("out-from-file");
    fs::create_dir_all(&out_from_file).unwrap();
    app.output_dir_input.set_value(&path_str(&out_from_file));
    answer(&[Some(1)], &[], &[Some(&key_file)]);
    invoke!(app, process_button);
    let encrypted =
        fs::read(only_run(&out_from_file).join("www/img/x.rpgmvp")).unwrap();
    assert_eq!(
        strip_asset_header(encrypted, FileType::Png).unwrap(),
        PLAIN_PNG
    );
}

fn encrypt_assets_stops_when_the_key_question_is_cancelled() {
    let dir = TempDir::new("ui-encrypt-cancel");
    let root = dir.path();
    let (plain_root, _) = asset_key_fixture(root);

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.mode = Mode::Encrypt;
    app.import_paths(std::slice::from_ref(&plain_root));
    invoke!(harness, app, select_all_button);
    app.output_engine_select.set_value_index(0);

    // Backing out of the key question writes nothing.
    let out_cancelled = root.join("out-cancelled");
    fs::create_dir_all(&out_cancelled).unwrap();
    app.output_dir_input.set_value(&path_str(&out_cancelled));
    answer(&[None], &[], &[]);
    invoke!(harness, app, process_button);
    assert_eq!(
        shown(),
        ["Asset encryption requires a key. Set it manually or from file?"]
    );
    assert!(fs::read_dir(&out_cancelled).unwrap().next().is_none());

    // Each key failure is reported, and nothing is written.
    for (choice, input, file, message) in [
        (
            Some(0),
            None,
            None,
            "Aborting encryption: No encryption key entered.",
        ),
        (
            Some(0),
            Some("not a key"),
            None,
            "Aborting encryption: Parsing key from string failed:",
        ),
        (
            Some(1),
            None,
            Some("noext"),
            "Aborting encryption: Passed path is not a file.",
        ),
    ] {
        clear_shown();
        answer(&[choice], &[input], &[file]);
        invoke!(harness, app, process_button);
        assert!(
            shown().last().unwrap().starts_with(message),
            "{:?}",
            shown()
        );
    }
    assert!(fs::read_dir(&out_cancelled).unwrap().next().is_none());
}

fn encrypt_assets_writes_into_a_run_folder_from_the_process_button() {
    let dir = TempDir::new("ui-encrypt-run");
    let root = dir.path();
    let (plain_root, _) = asset_key_fixture(root);

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.mode = Mode::Encrypt;
    app.import_paths(std::slice::from_ref(&plain_root));
    invoke!(harness, app, select_all_button);
    app.output_engine_select.set_value_index(0);

    // The process button writes into a folder named after `www`, the mode and the time.
    let runs = root.join("runs");
    fs::create_dir_all(&runs).unwrap();
    app.output_dir_input.set_value(&path_str(&runs));
    answer(&[Some(0)], &[Some(rpgmasd::DEFAULT_KEY)], &[]);
    let mut process = app.process_button.clone();
    drop(app);
    process.do_callback();

    let run = fs::read_dir(&runs).unwrap().next().unwrap().unwrap().path();
    assert!(
        run.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("www-encrypted_")
    );
    let encrypted = fs::read(run.join("www/img/x.rpgmvp")).unwrap();
    assert_eq!(
        strip_asset_header(encrypted, FileType::Png).unwrap(),
        PLAIN_PNG
    );
}

fn encrypt_assets_refuses_two_files_with_one_output_name() {
    let dir = TempDir::new("ui-encrypt-dup");
    let root = dir.path();
    write_with_parents(&root.join("a/www/img/x.png"), PLAIN_PNG).unwrap();
    write_with_parents(&root.join("b/www/img/x.png"), PLAIN_PNG).unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.mode = Mode::Encrypt;
    app.import_paths(&[root.to_path_buf()]);
    invoke!(harness, app, select_all_button);
    app.output_engine_select.set_value_index(0);
    let out = root.join("out");
    fs::create_dir_all(&out).unwrap();
    app.output_dir_input.set_value(&path_str(&out));

    invoke!(app, process_button);

    assert_eq!(
        shown()
            .into_iter()
            .map(|msg| msg.replace('\\', "/"))
            .collect::<Vec<_>>(),
        ["Aborting encryption: Several files would be written to \
          www/img/x.rpgmvp."]
    );
    assert!(fs::read_dir(&out).unwrap().next().is_none());
}

fn encrypt_archive_packs_the_selected_files() {
    let dir = TempDir::new("ui-encrypt-archive");
    let root = dir.path();
    let tree = root.join("tree");
    write_with_parents(&tree.join("Graphics/Data/a.rxdata"), b"alpha").unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.mode = Mode::Encrypt;
    app.import_paths(std::slice::from_ref(&tree));
    assert!(matches!(app.state, State::EncryptArchive));
    assert_eq!(
        engine_items(&app),
        [XP_ENGINE_LABEL, VX_ENGINE_LABEL, VXACE_ENGINE_LABEL]
    );
    assert_eq!(list_lines(&app), ["Graphics/Data/a.rxdata"]);

    invoke!(harness, app, select_all_button);
    app.output_engine_select.set_value_index(2);
    let out = root.join("out");
    fs::create_dir_all(&out).unwrap();
    app.output_dir_input.set_value(&path_str(&out));

    invoke!(app, process_button);

    let mut archive = decrypt_from_reader(
        File::open(only_run(&out).join("Game.rgss3a")).unwrap(),
    )
    .unwrap();
    let (files, skipped) = index_archive(&archive, UTF_8);
    assert_eq!(skipped, 0);
    assert_eq!(files[0].path, "Graphics/Data/a.rxdata");
    assert_eq!(read_archive_entry(&mut archive, files[0].index), b"alpha");
}

fn poll_audio_applies_only_the_current_track() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    let (stale, current) = (1, 2);
    app.audio_player = Some(test_player(current, 10));

    let report = |id, second| AudioReport::Position { id, second };
    app.audio_sender.send(report(stale, 5));
    app.audio_sender.send(report(current, 7));
    app.poll_audio();
    assert_eq!(app.progress_label.label(), "00:07 / 00:10");
    assert_eq!(app.progress_slider.value(), 7.0);

    // Locked by a drag: the label follows, the slider stays under the mouse.
    app.progress_slider_locked = true;
    app.audio_sender.send(report(current, 3));
    app.poll_audio();
    assert_eq!(app.progress_label.label(), "00:03 / 00:10");
    assert_eq!(app.progress_slider.value(), 7.0);
    app.progress_slider_locked = false;

    // An end from an earlier track keeps the current one.
    app.audio_sender.send(AudioReport::End { id: stale });
    app.poll_audio();
    assert!(app.audio_player.is_some());

    // The end comes right after a position report, as the callback sends them.
    app.audio_sender.send(report(current, 9));
    app.audio_sender.send(AudioReport::End { id: current });
    app.poll_audio();
    assert!(app.audio_player.is_none());
    assert_eq!(app.progress_label.label(), "00:00 / 00:00");

    app.audio_player = Some(test_player(current, 10));
    app.audio_sender.send(AudioReport::Error {
        id: stale,
        reason: "stale".to_owned(),
    });
    app.poll_audio();
    assert!(app.audio_player.is_some());
    assert_eq!(shown().len(), 0);

    app.audio_sender.send(AudioReport::Error {
        id: current,
        reason: "device disconnected".to_owned(),
    });
    app.poll_audio();
    assert!(app.audio_player.is_none());
    assert_eq!(shown(), ["Audio playback failed: device disconnected"]);
}

fn output_callback_is_silent_while_paused() {
    let harness = Harness::new();
    let app = harness.0.borrow();
    let sender = app.audio_sender;

    // Paused: silence, and nothing reported.
    let mut callback = output_callback(
        fixture_audio(),
        Arc::new(AtomicBool::new(true)),
        Arc::new(AtomicU64::new(u64::MAX)),
        sender,
        7,
        |time: &cpal::OutputStreamTimestamp| *time,
    );
    let mut out = vec![1f32; 4096];
    let start = cpal::OutputStreamTimestamp {
        callback: cpal::StreamInstant::ZERO,
        playback: cpal::StreamInstant::from_millis(20),
    };
    callback(&mut out, &start);
    assert!(out.iter().all(|&sample| sample == 0.0));
    assert_eq!(app.audio_receiver.recv(), None);
}

fn output_callback_plays_the_samples_then_reports_the_end_once() {
    let harness = Harness::new();
    let app = harness.0.borrow();
    let sender = app.audio_sender;
    let decoded = decoded_fixture();

    // The final callback fills the buffer. EOF is delivered only after its queued audio plays.
    let mut callback = output_callback(
        fixture_audio(),
        Arc::new(AtomicBool::new(false)),
        Arc::new(AtomicU64::new(u64::MAX)),
        sender,
        7,
        |time: &cpal::OutputStreamTimestamp| *time,
    );
    let mut out = vec![1f32; 1 << 20];
    let start = cpal::OutputStreamTimestamp {
        callback: cpal::StreamInstant::ZERO,
        playback: cpal::StreamInstant::from_millis(20),
    };
    callback(&mut out, &start);
    assert_eq!(out[..decoded.len()], decoded[..]);
    assert!(out[decoded.len()..].iter().all(|&sample| sample == 0.0));
    assert_eq!(app.audio_receiver.recv(), None);
    let mut silence = [1.0; 16];
    callback(&mut silence, &start);
    assert_eq!(silence, [0.0; 16]);
    assert_eq!(app.audio_receiver.recv(), None);
    let drained = cpal::OutputStreamTimestamp {
        callback: cpal::StreamInstant::new(10, 0),
        playback: cpal::StreamInstant::new(10, 0),
    };
    callback(&mut silence, &drained);
    callback(&mut silence, &drained);
    let reports: Vec<AudioReport> =
        std::iter::from_fn(|| app.audio_receiver.recv()).collect();
    assert_eq!(
        reports
            .iter()
            .filter(|report| **report == AudioReport::End { id: 7 })
            .count(),
        1,
        "{reports:?}"
    );
}

fn output_callback_takes_a_seek_once_and_reports_from_it() {
    let harness = Harness::new();
    let app = harness.0.borrow();
    let sender = app.audio_sender;

    // A seek is taken once, and the reports start at the seek second.
    let seek = Arc::new(AtomicU64::new(3));
    let mut callback = output_callback(
        long_fixture_audio(),
        Arc::new(AtomicBool::new(false)),
        seek.clone(),
        sender,
        8,
        |time: &cpal::OutputStreamTimestamp| *time,
    );
    let mut out = vec![0f32; 1024];
    let start = cpal::OutputStreamTimestamp {
        callback: cpal::StreamInstant::ZERO,
        playback: cpal::StreamInstant::from_millis(20),
    };
    callback(&mut out, &start);
    assert_eq!(seek.load(Ordering::Acquire), u64::MAX);

    let first = app.audio_receiver.recv();
    assert!(
        matches!(first, Some(AudioReport::Position { id: 8, second }) if (2..=3).contains(&second)),
        "{first:?}"
    );
}

fn selecting_a_file_previews_it_or_says_why_it_cannot() {
    let dir = TempDir::new("ui-preview");
    let root = dir.path();
    fs::write(root.join("pic.png"), ONE_PX_PNG).unwrap();
    fs::write(root.join("bad.png"), b"not a png").unwrap();
    fs::write(root.join("bad.ttf"), b"not a font").unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    add_preview_asset(&mut app, &root.join("pic.png"));
    add_preview_asset(&mut app, &root.join("bad.png"));
    add_preview_asset(&mut app, &root.join("bad.ttf"));
    add_preview_asset(&mut app, &fixture("Lato-Regular.ttf"));
    add_preview_asset(&mut app, Path::new("Data.rxdata"));
    app.file_list.add("notes.xyz");
    app.file_list_map
        .insert("notes.xyz".into(), asset_record("notes.xyz", None));

    app.file_list.select(1);
    invoke!(harness, app, file_list);
    assert!(app.image_view.borrow().image.is_some());

    app.file_list.select(2);
    invoke!(harness, app, file_list);
    assert!(app.image_view.borrow().image.is_none());
    assert!(
        shown()
            .last()
            .unwrap()
            .starts_with("Unable to parse PNG data from the file:")
    );

    app.file_list.select(3);
    invoke!(harness, app, file_list);
    assert!(app.image_view.borrow().image.is_none());
    assert!(shown().last().unwrap().starts_with("Font parsing failed:"));

    app.file_list.select(4);
    invoke!(harness, app, file_list);
    assert!(app.image_view.borrow().image.is_some());

    app.file_list.select(5);
    invoke!(harness, app, file_list);
    assert_eq!(
        app.image_frame.label(),
        "rxdata: Binary file contents can't be displayed."
    );

    app.file_list.select(6);
    invoke!(harness, app, file_list);
    assert!(
        app.image_frame
            .label()
            .starts_with("xyz: Unsupported file extension.")
    );
}

fn update_display_shows_each_mode() {
    let dir = TempDir::new("ui-display");
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();

    app.update_display(DisplayMode::Image(one_px_image()));
    assert!(app.image_view.borrow().image.is_some());
    assert_eq!(app.image_frame.label(), "");
    assert!(!app.audio_controls.visible());

    add_preview_asset(&mut app, &fixture("tone_3s.ogg"));
    app.update_display(DisplayMode::Audio(0));
    assert!(app.audio_controls.visible());
    assert_eq!(app.progress_label.label(), "00:00 / 00:03");
    assert_eq!(app.opened_track.as_ref().map(|(index, _)| *index), Some(0));
    assert!(app.image_view.borrow().image.is_none());

    app.update_display(DisplayMode::Message("hello".to_owned()));
    assert_eq!(app.image_frame.label(), "hello");
    assert!(!app.audio_controls.visible());
    assert!(app.opened_track.is_none());
    app.update_display(DisplayMode::Audio(0));

    // A track that does not open is reported, and the controls stay hidden.
    let bad = dir.path().join("bad.ogg");
    fs::write(&bad, b"not audio").unwrap();
    add_preview_asset(&mut app, &bad);
    app.update_display(DisplayMode::Audio(1));
    assert!(
        shown()
            .last()
            .unwrap()
            .starts_with("Probing format failed:")
    );
    assert!(app.opened_track.is_none());
    assert!(!app.audio_controls.visible());
}

fn clear_empties_the_list_and_shows_the_welcome() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.state = State::DecryptAsset;
    add_preview_asset(&mut app, Path::new("www/a.rpgmvp"));
    add_preview_asset(&mut app, Path::new("www/b.rpgmvp"));
    app.process_button.show();

    invoke!(harness, app, clear_button);

    assert!(matches!(app.state, State::None));
    assert_eq!(app.file_list.size(), 0);
    assert_eq!(app.file_list_map.len(), 0);
    assert!(!app.process_button.visible());
    assert_eq!(app.image_frame.label(), WELCOME);
}

fn retranslate_switches_the_labels_and_the_language() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    // With a decryption set up, the process button shows its label too.
    app.state = State::DecryptAsset;

    let menu = app.menu_bar.clone();
    let mut russian = menu.find_item(MENU_BAR_ITEMS[3]).unwrap();
    drop(app);
    russian.do_callback(&menu);
    let mut app = harness.0.borrow_mut();
    assert!(!USE_RUSSIAN.load(Ordering::Relaxed));
    app.poll_events();
    assert!(USE_RUSSIAN.load(Ordering::Relaxed));
    for (widget, key) in &app.translatable {
        assert_eq!(lookup_russian(key), Some(widget.label().as_str()), "{key}");
    }
    assert_eq!(
        lookup_russian(WELCOME),
        Some(app.image_frame.label().as_str())
    );
    assert_eq!(
        lookup_russian("Decrypt"),
        Some(app.process_button.label().as_str())
    );

    let menu = app.menu_bar.clone();
    let mut english = menu.find_item(tr!(MENU_BAR_ITEMS[4])).unwrap();
    drop(app);
    english.do_callback(&menu);
    let mut app = harness.0.borrow_mut();
    app.poll_events();
    assert!(!USE_RUSSIAN.load(Ordering::Relaxed));
    for (widget, key) in &app.translatable {
        assert_eq!(widget.label(), *key);
    }
    assert_eq!(app.image_frame.label(), WELCOME);
    assert_eq!(app.process_button.label(), "Decrypt");

    // The selectors show the mode and the encoding in use.
    assert_eq!(app.mode_select.value(), 0);
    assert_eq!(app.encoding_select.value(), 0);
    assert_eq!(app.mode_select.text(0).as_deref(), Some(tr!("Decrypt")));
}

fn archive_encoding_reads_the_names_again() {
    let dir = TempDir::new("ui-archive-encoding");
    let root = dir.path();
    let archive = root.join("Game.rgss3a");
    fs::write(
        &archive,
        build_archive(
            vec![(b"Data\\a.rxdata".to_vec(), b"alpha".to_vec())],
            Engine::Vxace,
        ),
    )
    .unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.import_paths(std::slice::from_ref(&archive));
    assert_eq!(list_lines(&app), ["Data/a.rxdata"]);

    app.file_list.select(1);
    app.encoding_select.set_value(1);
    invoke!(harness, app, encoding_select);
    assert_eq!(app.file_list.selected_items(), [1]);
    assert_eq!(app.archive_encoding.name(), SHIFT_JIS.name());
    assert_eq!(list_lines(&app), ["Data/a.rxdata"]);
    assert_eq!(app.image_frame.label(), "");

    // The open handle retains the archive even when the source name moves.
    fs::rename(&archive, root.join("renamed.rgss3a")).unwrap();
    clear_shown();
    app.encoding_select.set_value(0);
    invoke!(harness, app, encoding_select);
    assert_eq!(list_lines(&app), ["Data/a.rxdata"]);
    assert_eq!(shown().len(), 0);
}

fn archive_encoding_reports_a_file_that_is_not_an_archive() {
    let dir = TempDir::new("ui-archive-garbage");
    let root = dir.path();
    let garbage = root.join("garbage.rgss3a");
    fs::write(&garbage, b"not an archive").unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    let archive = root.join("Game.rgss3a");
    write_two_entry_archive(&archive);
    app.import_paths(&[archive]);
    app.file_list.select(1);
    app.remove_button_cb(&mut Button::default());
    app.file_list.select(1);

    app.import_paths(&[garbage]);
    assert_eq!(app.state, State::DecryptArchive);
    assert_eq!(list_lines(&app), ["Data/b.rxdata"]);
    assert_eq!(app.file_list.selected_items(), [1]);
    assert!(
        shown().last().unwrap().starts_with("Decrypting file"),
        "{:?}",
        shown()
    );
    app.set_archive_encoding(SHIFT_JIS);
    assert_eq!(list_lines(&app), ["Data/b.rxdata"]);
    assert_eq!(app.file_list.selected_items(), [1]);
}

fn archive_encoding_skips_names_it_cannot_read() {
    let dir = TempDir::new("ui-archive-skipped");
    let root = dir.path();
    let skipped = root.join("skipped.rgss3a");
    fs::write(
        &skipped,
        build_archive(
            vec![
                (vec![0xff, b'x'], b"x".to_vec()),
                (b"Data\\ok.rxdata".to_vec(), b"ok".to_vec()),
            ],
            Engine::Vxace,
        ),
    )
    .unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.import_paths(std::slice::from_ref(&skipped));
    assert_eq!(list_lines(&app), ["Data/ok.rxdata"]);
    assert_eq!(
        shown(),
        [
            "1 entries were skipped, their names aren't valid UTF-8. Pick \
             another encoding in the encoding selector."
        ]
    );
}

fn file_without_an_audio_track_is_reported() {
    let dir = TempDir::new("ui-no-audio-track");
    let file = dir.path().join("movie.m4a");
    fs::write(&file, mp4_without_audio()).unwrap();

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    add_preview_asset(&mut app, &file);

    assert_eq!(
        app.open_audio(0).err().as_deref(),
        Some("Unable to find playable track")
    );

    // Selecting the file shows the same message, and the controls stay hidden.
    app.update_display(DisplayMode::Audio(0));
    assert_eq!(shown(), ["Unable to find playable track"]);
    assert!(app.opened_track.is_none());
    assert!(!app.audio_controls.visible());
}

fn selected_line_maps_to_its_entry() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    assert_eq!(app.selected_index(), None);

    add_preview_asset(&mut app, &fixture("tone_3s.ogg"));
    app.file_list.select(1);
    assert_eq!(app.selected_index(), Some(0));

    let track = app.open_audio(0).unwrap();
    assert_eq!(track.duration.as_secs(), 3);
}

fn image_frame_draws_the_picture_once_shown() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.update_display(DisplayMode::Image(one_px_image()));
    assert!(app.image_frame.damage());

    for _ in 0..200 {
        if !app.image_frame.damage() {
            break;
        }
        drop(app);
        let _ = app::wait_for(0.01);
        app = harness.0.borrow_mut();
    }

    assert!(!app.image_frame.damage(), "the frame was not drawn");
}

fn buttons_select_all_and_deselect_all() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    for name in ["a", "b", "c"] {
        add_preview_asset(&mut app, Path::new(&format!("www/{name}.rpgmvp")));
    }

    invoke!(harness, app, select_all_button);
    assert_eq!(app.file_list.selected_items(), [1, 2, 3]);
    invoke!(harness, app, deselect_all_button);
    assert_eq!(app.file_list.selected_items().len(), 0);
}

fn buttons_play_pause_and_stop_the_player() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    for name in ["a", "b", "c"] {
        add_preview_asset(&mut app, Path::new(&format!("www/{name}.rpgmvp")));
    }

    // Play with nothing selected starts nothing.
    invoke!(harness, app, play_button);
    assert!(app.audio_player.is_none());
    assert_eq!(shown().len(), 0);

    app.audio_player = Some(test_player(1, 10));
    invoke!(harness, app, pause_button);
    assert!(
        app.audio_player
            .as_ref()
            .unwrap()
            .paused
            .load(Ordering::Acquire)
    );

    // Play with a player only resumes it.
    invoke!(harness, app, play_button);
    assert!(
        !app.audio_player
            .as_ref()
            .unwrap()
            .paused
            .load(Ordering::Acquire)
    );

    invoke!(harness, app, stop_button);
    assert!(app.audio_player.is_none());
    assert_eq!(app.progress_label.label(), "00:00 / 00:00");
}

/// The About windows on screen.
fn visible_about_windows() -> usize {
    app::windows().map_or(0, |windows| {
        windows
            .iter()
            .filter(|window| {
                window.visible() && window.label() == "About RPGMDec"
            })
            .count()
    })
}

fn about_window_is_replaced_and_its_ok_button_hides_it() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();

    app.show_about();
    app.show_about();

    // The first window was deleted, so the second is the only one on screen.
    assert_eq!(visible_about_windows(), 1);

    let about = app.about_window.clone().expect("about window");
    assert!(about.visible());

    let mut ok =
        find_button(&about.as_group().unwrap(), "OK").expect("OK button");
    ok.do_callback();
    assert!(!about.visible());
    assert_eq!(visible_about_windows(), 0);
}

fn drag_and_drop_updates_output_dir_or_imports_files() {
    let dir = TempDir::new("ui-dnd");
    let root = dir.path();
    let out_a = root.join("out_a");
    let out_b = root.join("out_b");
    fs::create_dir_all(&out_a).unwrap();
    fs::create_dir_all(&out_b).unwrap();
    let archive = root.join("Game.rgss3a");
    write_two_entry_archive(&archive);

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    // Engine selector input must not capture drops meant for the window.
    assert!(!app.output_engine_select.input().active());

    // Dropping a plain path (Windows style, without `file://`) onto a non-empty output input replaces it instead of splicing.
    app.output_dir_input.set_value(&path_str(&out_a));
    let mut input = app.output_dir_input.clone();
    assert!(app.output_dir_input_handle(&mut input, Event::DndRelease));
    DROP_TEXT.with_borrow_mut(|text| *text = Some(path_str(&out_b)));
    assert!(app.output_dir_input_handle(&mut input, Event::Paste));
    assert_eq!(app.output_dir_input.value(), path_str(&out_b));

    // Dropping an archive onto the window imports it.
    DROP_TEXT.with_borrow_mut(|text| *text = Some(path_str(&archive)));
    assert!(app.window_handle(Event::Paste));
    assert_eq!(list_lines(&app), ["Data/a.rxdata", "Data/b.rxdata"]);

    // Keyboard paste (without `DndRelease`) into the focused input returns `false` and does not clobber the open file list.
    let other = root.join("x.rpgmvp");
    fs::write(&other, b"x").unwrap();
    input.take_focus().unwrap();
    DROP_TEXT.with_borrow_mut(|text| *text = Some(path_str(&other)));
    assert!(!app.output_dir_input_handle(&mut input, Event::Paste));
    assert_eq!(list_lines(&app), ["Data/a.rxdata", "Data/b.rxdata"]);

    // Dropping a file onto `output_dir_input` imports it.
    assert!(app.output_dir_input_handle(&mut input, Event::DndRelease));
    DROP_TEXT.with_borrow_mut(|text| *text = Some(path_str(&other)));
    assert!(app.output_dir_input_handle(&mut input, Event::Paste));
    assert_eq!(list_lines(&app), [path_str(&other).replace('\\', "/")]);

    // A drop on another widget sends `Paste` to the unfocused input: it imports, and the input's text stays.
    app.file_list.take_focus().unwrap();
    app.output_dir_input.set_value(&path_str(&out_a));
    DROP_TEXT.with_borrow_mut(|text| *text = Some(path_str(&archive)));
    assert!(app.output_dir_input_handle(&mut input, Event::Paste));
    assert_eq!(app.output_dir_input.value(), path_str(&out_a));
    assert_eq!(list_lines(&app), ["Data/a.rxdata", "Data/b.rxdata"]);

    // Dropping an invalid URI onto the window reports the error.
    clear_shown();
    DROP_TEXT.with_borrow_mut(|text| {
        *text = Some("https://example.com/bad.ogg".to_owned());
    });
    assert!(app.window_handle(Event::Paste));
    assert_eq!(shown(), ["The drop does not contain valid local paths."]);
}

fn unselected_focus_line_neither_previews_nor_plays() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    add_preview_asset(&mut app, &fixture("tone_3s.ogg"));
    add_preview_asset(&mut app, &fixture("tone.ogg"));

    app.file_list.select(1);
    invoke!(harness, app, file_list);
    assert!(app.audio_controls.visible());
    assert_eq!(app.selected_index(), Some(0));

    // Deselecting leaves `file_list.value()` at 1, but nothing is selected anymore.
    app.file_list.deselect(1);
    assert_eq!(app.file_list.value(), 1);
    assert_eq!(app.selected_index(), None);
    invoke!(harness, app, file_list);
    assert!(!app.audio_controls.visible());
    assert!(app.opened_track.is_none());

    invoke!(harness, app, play_button);
    assert!(app.audio_player.is_none());
}

fn slider_drag_and_image_repaint_work_cleanly() {
    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    app.audio_player = Some(test_player(1, 10));
    app.progress_slider.set_range(0.0, 10.0);
    app.progress_slider.set_value(4.0);

    let mut slider = app.progress_slider.clone();
    assert!(!app.progress_slider_handle(&slider, Event::Push));
    assert!(app.progress_slider_locked);
    slider.set_value(6.0);
    assert!(!app.progress_slider_handle(&slider, Event::Released));
    assert!(!app.progress_slider_locked);
    assert_eq!(
        app.audio_player
            .as_ref()
            .unwrap()
            .seek_pos
            .load(Ordering::Acquire),
        6
    );

    // Repainting `image_frame` while `Application` is mutably borrowed still succeeds.
    app.update_display(DisplayMode::Image(one_px_image()));
    Application::draw_image_frame(&app.image_frame, &app.image_view);
    let mut frame = app.image_frame.clone();
    assert!(app.image_frame_handle(&mut frame, Event::Push));
    assert!(app.image_frame_handle(&mut frame, Event::Drag));
    assert!(app.image_frame_handle(&mut frame, Event::Released));
}

fn hardware_audio_playback_runs_when_device_exists() {
    if cpal::default_host().default_output_device().is_none() {
        return;
    }

    let harness = Harness::new();
    let mut app = harness.0.borrow_mut();
    add_preview_asset(&mut app, &fixture("tone.ogg"));
    add_preview_asset(&mut app, &fixture("tone_3s.ogg"));

    for line in [1, 2] {
        app.file_list.select(line);
        invoke!(harness, app, file_list);
        invoke!(harness, app, play_button);
        if app.audio_player.is_none()
            && shown().last().is_some_and(|msg| {
                msg.starts_with("Creating audio stream failed:")
            })
        {
            // Headless Linux runners list a virtual ALSA default entry with no backing card.
            clear_shown();
            return;
        }
        assert!(app.audio_player.is_some(), "stream failed: {:?}", shown());
        drop(app);
        std::thread::sleep(Duration::from_millis(60));
        app = harness.0.borrow_mut();
        app.poll_audio();
        assert_eq!(shown().len(), 0);
        invoke!(harness, app, pause_button);
        invoke!(harness, app, play_button);
        invoke!(harness, app, stop_button);
        assert!(app.audio_player.is_none());
    }
}

macro_rules! scenarios {
    ($($name:ident),+ $(,)?) => {
        [$((stringify!($name), $name as fn())),+]
    };
}

#[test]
fn ui_scenarios() {
    let _language = language_lock();

    let scenarios = scenarios![
        about_window_is_replaced_and_its_ok_button_hides_it,
        remove_drops_only_the_selected_entries,
        remove_drops_the_selected_archive_entries,
        import_preserves_relative_labels_and_asks_about_mixed_inputs,
        parse_files_keeps_the_archive_mode_for_an_undecided_folder,
        parse_files_lists_nothing_for_fonts_only,
        decrypt_archive_writes_the_selected_entries,
        decrypt_archive_names_the_run_folder_after_the_archive,
        decrypt_archive_refuses_two_entries_with_one_name,
        decrypt_archive_refuses_an_empty_selection_or_a_bad_output_dir,
        decrypt_assets_writes_each_asset_under_its_decrypted_name,
        decrypt_mz_m4a_with_a_game_key_keeps_its_path_and_bytes,
        encrypt_assets_asks_for_the_key_and_writes_the_assets,
        encrypt_assets_stops_when_the_key_question_is_cancelled,
        encrypt_assets_writes_into_a_run_folder_from_the_process_button,
        encrypt_assets_refuses_two_files_with_one_output_name,
        encrypt_archive_packs_the_selected_files,
        poll_audio_applies_only_the_current_track,
        output_callback_is_silent_while_paused,
        output_callback_plays_the_samples_then_reports_the_end_once,
        output_callback_takes_a_seek_once_and_reports_from_it,
        selecting_a_file_previews_it_or_says_why_it_cannot,
        update_display_shows_each_mode,
        clear_empties_the_list_and_shows_the_welcome,
        retranslate_switches_the_labels_and_the_language,
        archive_encoding_reads_the_names_again,
        archive_encoding_reports_a_file_that_is_not_an_archive,
        archive_encoding_skips_names_it_cannot_read,
        selected_line_maps_to_its_entry,
        file_without_an_audio_track_is_reported,
        image_frame_draws_the_picture_once_shown,
        buttons_select_all_and_deselect_all,
        buttons_play_pause_and_stop_the_player,
        drag_and_drop_updates_output_dir_or_imports_files,
        unselected_focus_line_neither_previews_nor_plays,
        slider_drag_and_image_repaint_work_cleanly,
        hardware_audio_playback_runs_when_device_exists,
    ];

    let mut failed = Vec::new();
    for (name, scenario) in scenarios {
        if catch_unwind(scenario).is_err() {
            failed.push(name);
        }
    }
    assert_eq!(failed, [] as [&str; 0]);
}

#[test]
fn output_dir_name_is_the_kind_mode_and_local_start_time() {
    let now = Local.with_ymd_and_hms(2024, 3, 5, 7, 8, 9).unwrap();

    assert_eq!(
        output_dir_name("rgss3a", true, now),
        "rgss3a-decrypted_2024-03-05_07-08-09"
    );
    assert_eq!(
        output_dir_name("www", false, now),
        "www-encrypted_2024-03-05_07-08-09"
    );
}

#[test]
fn output_dir_error_names_why_a_folder_cannot_take_output() {
    let _language = language_lock();
    // The English switch `Harness::new` makes, without building an application.
    USE_RUSSIAN.store(false, Ordering::Relaxed);
    let dir = TempDir::new("ui-output-dir");
    let file = dir.path().join("a.bin");
    fs::write(&file, b"x").unwrap();

    assert_eq!(output_dir_error(&path_str(dir.path())), None);
    assert_eq!(
        output_dir_error("").as_deref(),
        Some("Output directory not specified.")
    );
    assert_eq!(
        output_dir_error(&path_str(&file)).as_deref(),
        Some("Output directory is not a directory.")
    );
    assert_eq!(
        output_dir_error(&path_str(&dir.path().join("missing"))).as_deref(),
        Some("Output directory does not exist.")
    );
}
