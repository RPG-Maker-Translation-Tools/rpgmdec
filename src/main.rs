#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#![warn(clippy::all, clippy::pedantic, clippy::nursery)]
#![allow(clippy::cast_possible_truncation)]
#![allow(clippy::cast_possible_wrap)]
#![allow(clippy::cast_sign_loss)]
#![allow(clippy::cast_precision_loss)]

use chrono::Local;
use encoding_rs::{
    BIG5, EUC_KR, Encoding, GB18030, SHIFT_JIS, UTF_8, WINDOWS_1251,
    WINDOWS_1252,
};
use fltk::{
    app::{self, App, Receiver, Scheme, Sender, version_str},
    browser::MultiBrowser,
    button::Button,
    draw::{draw_box, pop_clip, push_clip},
    enums::{
        Color, ColorDepth, Cursor as MouseCursor, Event, FrameType, Shortcut,
    },
    frame::Frame,
    group::Flex,
    image::{PngImage, RgbImage},
    input::FileInput,
    menu::{Choice, MenuBar, MenuFlag},
    misc::InputChoice,
    prelude::*,
    utils::open_uri,
    valuator::HorNiceSlider,
    widget::Widget,
    window::Window,
};
use fltk_theme::{ColorTheme, color_themes::BLACK_THEME};
use fontdue::{Font, FontSettings};
use indexmap::IndexMap;
use rpgmad_lib::{StreamArchive, decrypt_from_reader};
use rpgmasd::{
    DECRYPTED_ASSET_EXTS, Decrypter as AssetDecrypter, ENCRYPTED_ASSET_EXTS,
    FileType, M4A_EXT, MV_M4A_EXT, MV_OGG_EXT, MV_PNG_EXT, MZ_M4A_EXT,
    MZ_OGG_EXT, MZ_PNG_EXT, OGG_EXT, PNG_EXT,
};
use std::{
    cell::RefCell,
    collections::HashSet,
    env::home_dir,
    ffi::OsStr,
    fs::{File, metadata},
    io::{BufReader, Read},
    path::{Path, PathBuf},
    rc::{Rc, Weak},
    sync::atomic::Ordering,
    time::Duration,
};
use sys_locale::get_locale;

#[cfg(test)]
use audio::{PlayableError, output_callback};
#[cfg(test)]
use audio::copy_pcm;
use audio::{AudioPlayer, AudioReport, AudioTrack};
#[cfg(test)]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
#[cfg(test)]
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64},
};
#[cfg(test)]
use symphonia::core::{
    codecs::audio::AudioDecoderOptions,
    formats::{FormatOptions, FormatReader, Track, TrackType, probe::Hint},
    io::{MediaSourceStream, MediaSourceStreamOptions},
    meta::MetadataOptions,
};
use dialog::{
    alert_default, choice2_default, dir_chooser, event_text, file_chooser,
    input_default, message_default,
};
#[cfg(test)]
use fltk::app::MouseWheel;
#[cfg(test)]
use i18n::{RUSSIAN, write_error};
use i18n::{USE_RUSSIAN, fmt1, fmt2, lookup_russian, path_error, tr};
#[cfg(test)]
use import::{asset_relative_path, first_anchor_path, imported_file};
use import::{choose_import, collect_files};
use output::{
    ArchiveFile, KEY_PREFIX_BYTES, archive_target, check_duplicate_outputs,
    checked_asset_output, decrypt_asset_to, encrypt_asset_to,
    encrypted_asset_kind, index_archive, key_from_file, key_from_text,
    output_dir_name, publish_output, selected_archive_sources,
    strip_asset_header, validate_key_source, write_archive,
    write_archive_entries,
};
#[cfg(test)]
use output::{
    ArchiveSource, WriteError, archive_entry_name, duplicate_check_name,
    first_duplicate_output, is_contained, write_with_parents,
};
use preview::{
    MAX_PREVIEW_BYTES, MAX_ZOOM, compose_text_rgb, max_zoom, png_preview,
    read_preview, zoom_at, zoomed_size,
};
#[cfg(test)]
use rpgmad_lib::{Engine, EntrySource, encrypt_to_writer};
#[cfg(test)]
use rpgmad_lib::{VX_RGSS2A_EXT, VXACE_RGSS3A_EXT, XP_RGSSAD_EXT};
#[cfg(test)]
use std::io::{self, Cursor, Seek};
#[cfg(test)]
use symphonia::core::units::Time;

mod audio;
mod i18n;
mod import;
mod output;
mod playback;
mod preview;

/// Modal dialogs. Under test they record the message and answer from a script, so nothing blocks on a window.
mod dialog {
    #[cfg(not(test))]
    pub use fltk::{
        app::event_text,
        dialog::{
            alert_default, choice2_default, dir_chooser, file_chooser,
            input_default, message_default,
        },
    };

    #[cfg(test)]
    pub use fake::*;

    #[cfg(test)]
    pub mod fake {
        use std::{cell::RefCell, collections::VecDeque, path::Path};

        /// The answers the next modal questions get, in order. An empty queue cancels.
        #[derive(Default)]
        pub struct Answers {
            pub choices: VecDeque<Option<i32>>,
            pub inputs: VecDeque<Option<String>>,
            pub files: VecDeque<Option<String>>,
        }

        thread_local! {
            /// Every message shown, in order.
            pub static SHOWN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
            pub static ANSWERS: RefCell<Answers> = RefCell::new(Answers::default());
            pub static DROP_TEXT: RefCell<Option<String>> = const { RefCell::new(None) };
        }

        pub fn event_text() -> String {
            DROP_TEXT
                .with_borrow_mut(Option::take)
                .unwrap_or_else(fltk::app::event_text)
        }

        fn show(message: &str) {
            SHOWN.with_borrow_mut(|shown| shown.push(message.to_owned()));
        }

        pub fn alert_default(message: &str) {
            show(message);
        }

        pub fn message_default(message: &str) {
            show(message);
        }

        pub fn choice2_default(
            message: &str,
            _: &str,
            _: &str,
            _: &str,
        ) -> Option<i32> {
            show(message);
            ANSWERS
                .with_borrow_mut(|answers| answers.choices.pop_front())
                .flatten()
        }

        pub fn input_default(message: &str, _: &str) -> Option<String> {
            show(message);
            ANSWERS
                .with_borrow_mut(|answers| answers.inputs.pop_front())
                .flatten()
        }

        pub fn file_chooser<P: AsRef<Path>>(
            message: &str,
            _: &str,
            _: P,
            _: bool,
        ) -> Option<String> {
            show(message);
            ANSWERS
                .with_borrow_mut(|answers| answers.files.pop_front())
                .flatten()
        }

        pub fn dir_chooser(message: &str, _: &str, _: bool) -> Option<String> {
            show(message);
            ANSWERS
                .with_borrow_mut(|answers| answers.files.pop_front())
                .flatten()
        }
    }
}

struct AssetFile {
    file_type: Option<FileType>,
    relative: PathBuf,
    display: PathBuf,
}

type IndexMapGx = IndexMap<PathBuf, AssetFile>;

const WINDOW_WIDTH: i32 = 1024;
const WINDOW_HEIGHT: i32 = 720;

/// Top-level directories of a game that an `.rgss` archive holds.
const ARCHIVE_DIRS: [&str; 4] = ["Audio", "Graphics", "Data", "Fonts"];

/// Asset extensions besides RPG Maker's encrypted or plain PNG/OGG/M4A: fonts and game data.
const EXTRA_ASSET_EXTS: &[&str] =
    &["ttf", "otf", "rxdata", "rvdata", "rvdata2"];

const MV_ENGINE_LABEL: &str = "MV";
const MZ_ENGINE_LABEL: &str = "MZ";
const XP_ENGINE_LABEL: &str = "XP";
const VX_ENGINE_LABEL: &str = "VX";
const VXACE_ENGINE_LABEL: &str = "VX Ace";

const LOGO_32PX: &[u8] = include_bytes!("../icons/32px.rgba");
const LOGO_256PX: &[u8] = include_bytes!("../icons/256px.rgba");

const WELCOME: &str = "Drop files/folders into the window or use `Open \
                       File`/`Open Folder` in the `File` menu.";

#[derive(Debug)]
enum PreviewImage {
    Png(PngImage),
    Rgb(RgbImage),
}

impl PreviewImage {
    fn data_size(&self) -> (i32, i32) {
        match self {
            Self::Png(image) => (image.data_w(), image.data_h()),
            Self::Rgb(image) => (image.data_w(), image.data_h()),
        }
    }

    fn draw_scaled(&mut self, x: i32, y: i32, width: i32, height: i32) {
        match self {
            Self::Png(image) => scale_and_draw(image, x, y, width, height),
            Self::Rgb(image) => scale_and_draw(image, x, y, width, height),
        }
    }
}

/// Scales `image` to `width` x `height` and draws it at `x`, `y`.
fn scale_and_draw(
    image: &mut impl ImageExt,
    x: i32,
    y: i32,
    width: i32,
    height: i32,
) {
    image.scale(width, height, false, true);
    image.draw(x, y, width, height);
}

struct ImageView {
    image: Option<PreviewImage>,
    scale: f32,
    offset_x: i32,
    offset_y: i32,
    last_mouse_pos: Option<(i32, i32)>,
}

impl Default for ImageView {
    fn default() -> Self {
        Self {
            image: None,
            scale: 1.0,
            offset_x: 0,
            offset_y: 0,
            last_mouse_pos: None,
        }
    }
}

enum DisplayMode {
    Image(PreviewImage),
    Audio(usize),
    Message(String),
}

/// Operations the mode selector offers, by their translation keys.
const MODE_ITEMS: &[(&str, Mode)] =
    &[("Decrypt", Mode::Decrypt), ("Encrypt", Mode::Encrypt)];

/// Encodings the encoding selector offers for file names in `.rgss` archives.
const ARCHIVE_ENCODINGS: &[(&str, &Encoding)] = &[
    ("UTF-8", UTF_8),
    ("Shift-JIS", SHIFT_JIS),
    ("GB18030", GB18030),
    ("Big5", BIG5),
    ("EUC-KR", EUC_KR),
    ("Windows-1251", WINDOWS_1251),
    ("Windows-1252", WINDOWS_1252),
];

/// The direction the user picked in the `Mode` menu. Only files of this direction are imported.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Decrypt,
    Encrypt,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    None,
    EncryptAsset,
    DecryptAsset,
    EncryptArchive,
    DecryptArchive,
}

impl State {
    const fn is_decrypt_archive(self) -> bool {
        matches!(self, Self::DecryptArchive)
    }

    const fn is_decrypt(self) -> bool {
        matches!(self, Self::DecryptArchive | Self::DecryptAsset)
    }
}

/// Run file I/O off the UI thread while FLTK handles native repaint and window events.
fn file_task<T: Send>(work: impl FnOnce() -> T + Send) -> T {
    std::thread::scope(|scope| {
        let worker = scope.spawn(|| {
            let out = work();
            app::awake();
            out
        });
        while !worker.is_finished() {
            if app::first_window().is_some() {
                let _ = app::wait_for(0.02);
            } else {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        worker.join().expect("file I/O worker panicked")
    })
}

fn decode_drop_path(line: &str) -> Option<PathBuf> {
    if line.is_empty() {
        return None;
    }
    let Some((scheme, address)) = line.split_once("://") else {
        return Some(PathBuf::from(line));
    };
    if !scheme.eq_ignore_ascii_case("file") {
        return None;
    }

    let slash = address.find('/')?;
    let (host, path) = address.split_at(slash);
    if !host.is_empty() && !host.eq_ignore_ascii_case("localhost") {
        return None;
    }
    let mut bytes = path.bytes();
    let mut decoded = Vec::with_capacity(path.len());
    while let Some(byte) = bytes.next() {
        let byte = if byte == b'%' {
            let high = (bytes.next()? as char).to_digit(16)?;
            let low = (bytes.next()? as char).to_digit(16)?;
            ((high << 4) | low) as u8
        } else {
            byte
        };
        if byte == 0 {
            return None;
        }
        decoded.push(byte);
    }

    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        Some(std::ffi::OsString::from_vec(decoded).into())
    }
    #[cfg(not(unix))]
    {
        let path = std::str::from_utf8(&decoded).ok()?;
        let path = if cfg!(windows) && decoded.get(2) == Some(&b':') {
            path.strip_prefix('/')?
        } else {
            path
        };
        Some(PathBuf::from(path))
    }
}

fn dropped_paths(text: &str) -> Option<Vec<PathBuf>> {
    text.lines().map(decode_drop_path).collect()
}

/// Why `dir` can't receive output, if it can't. The message is ready to show.
fn output_dir_error(dir: &str) -> Option<String> {
    if dir.is_empty() {
        return Some(tr!("Output directory not specified.").to_string());
    }

    match metadata(dir) {
        Ok(info) if info.is_dir() => None,
        Ok(_) => Some(tr!("Output directory is not a directory.").to_string()),
        Err(_) => Some(tr!("Output directory does not exist.").to_string()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum AssetEntry {
    Encrypted(FileType),
    Plain,
}

impl AssetEntry {
    const fn file_type(self) -> Option<FileType> {
        match self {
            Self::Encrypted(file_type) => Some(file_type),
            Self::Plain => None,
        }
    }
}

/// The kind of `file_path` if it is an asset to list. `listed` tells whether it is listed already.
fn asset_entry(file_path: &Path, listed: bool) -> Option<AssetEntry> {
    let extension = file_path
        .extension()
        .and_then(OsStr::to_str)
        .map(str::to_ascii_lowercase)?;

    let ext = extension.as_str();

    let is_allowed = ENCRYPTED_ASSET_EXTS.contains(&ext)
        || DECRYPTED_ASSET_EXTS.contains(&ext)
        || EXTRA_ASSET_EXTS.contains(&ext);

    if !is_allowed || listed {
        return None;
    }

    Some(
        FileType::try_from(ext)
            .map_or(AssetEntry::Plain, AssetEntry::Encrypted),
    )
}

/// Which of `size` entries stay when the 1-based `selected` items are removed.
fn unselected_mask(size: usize, selected: &[i32]) -> Vec<bool> {
    let mut keep = vec![true; size];

    for &item in selected {
        keep[item as usize - 1] = false;
    }

    keep
}

fn entry_data(
    file_list_map: &IndexMapGx,
    index: usize,
) -> Result<Vec<u8>, String> {
    let (path, asset) = file_list_map.get_index(index).unwrap();
    let file = File::open(path).map_err(|err| {
        path_error(tr!("Reading file {} failed: {}"), path, &err)
    })?;
    let hint_len = match file.metadata() {
        Ok(meta) if meta.len() > MAX_PREVIEW_BYTES => {
            return Err(tr!("This file is too large to preview.").to_owned());
        }
        Ok(meta) => meta.len() as usize,
        Err(_) => 0,
    };
    let data =
        read_preview(file, hint_len, tr!("This file is too large to preview."))
            .map_err(|err| {
                path_error(tr!("Reading file {} failed: {}"), path, &err)
            })?;
    match asset.file_type {
        Some(file_type) => strip_asset_header(data, file_type).map_err(|err| {
            path_error(tr!("Decryption of file {} failed: {}"), path, &err)
        }),
        None => Ok(data),
    }
}

/// `secs` as `mm:ss`.
fn mmss(secs: u64) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

fn browser_filename(path: &Path) -> String {
    let mut label = path.to_string_lossy().replace(['\r', '\n', '\t'], " ");
    if label.starts_with('@') {
        label.insert_str(0, "@.");
    }
    label
}

const MENU_BAR_ITEMS: &[&str] = &[
    "&File/Open File\t",
    "&File/Open Folder\t",
    "&File/Exit\t",
    "&Language/Русский\t",
    "&Language/English\t",
    "&Help/Help\t",
    "&Help/About\t",
];

struct Application {
    weak_self: Weak<RefCell<Self>>,
    /// The opened archive, decrypted in place. [`Application::archive_files`] index into it.
    archive: Option<StreamArchive<BufReader<File>>>,
    /// One per line of the file list while an archive is open.
    archive_files: Vec<ArchiveFile>,
    removed_archive_entries: HashSet<usize>,
    /// Where the open archive came from, to read it again when the encoding changes.
    archive_path: Option<PathBuf>,
    /// Encoding of the file names inside archives, for opening as well as for creating them.
    archive_encoding: &'static Encoding,
    file_list_map: IndexMapGx,
    audio_player: Option<AudioPlayer>,
    /// The audio file last selected, with the list index it was opened for.
    opened_track: Option<(usize, AudioTrack)>,
    next_player_id: u64,
    image_view: Rc<RefCell<ImageView>>,
    progress_slider_locked: bool,
    output_dir_drop: bool,
    /// The output directory as it was when a drop was released, restored after the drop if FLTK inserted the dropped text.
    output_dir_snapshot: Option<String>,
    mode: Mode,
    state: State,

    /// Widgets whose label is the translation of the given key.
    translatable: Vec<(Widget, &'static str)>,

    app: App,
    window: Window,
    audio_sender: Sender<AudioReport>,
    audio_receiver: Receiver<AudioReport>,

    menu_bar: MenuBar,
    pending_language: Option<&'static str>,

    select_output_dir_button: Button,
    output_dir_input: FileInput,
    output_engine_select: InputChoice,
    mode_select: Choice,
    encoding_select: Choice,

    file_list: MultiBrowser,

    select_all_button: Button,
    deselect_all_button: Button,

    button_layout: Flex,
    clear_button: Button,
    remove_button: Button,
    process_button: Button,

    right_layout: Flex,

    image_frame: Frame,
    audio_controls: Flex,
    play_button: Button,
    pause_button: Button,
    stop_button: Button,
    progress_label: Frame,
    progress_slider: HorNiceSlider,
    about_window: Option<Window>,
}

// FLTK can invoke callbacks inside a modal dialog or a flush.
macro_rules! with_application {
    ($weak:expr, |$app:ident| $action:expr) => {{
        let Some(application) = $weak.upgrade() else {
            return;
        };
        #[allow(unused_mut)]
        let Ok(mut $app) = application.try_borrow_mut() else {
            return;
        };
        $action;
    }};
    ($weak:expr, $default:expr, |$app:ident| $action:expr) => {{
        let Some(application) = $weak.upgrade() else {
            return $default;
        };
        #[allow(unused_mut)]
        let Ok(mut $app) = application.try_borrow_mut() else {
            return $default;
        };
        $action
    }};
}

impl Application {
    fn process_label(&self) -> &'static str {
        if self.state.is_decrypt() {
            tr!("Decrypt")
        } else {
            tr!("Encrypt")
        }
    }

    fn retranslate(&mut self, language: Option<&str>) {
        let russian = language.map_or_else(
            || get_locale().is_some_and(|locale| locale.starts_with("ru")),
            |language| language == "ru",
        );
        USE_RUSSIAN.store(russian, Ordering::Relaxed);

        for (widget, key) in &mut self.translatable {
            widget.set_label(tr!(*key));
        }

        // The frame may show a message about a file instead: only the welcome text is translated.
        let label = self.image_frame.label();

        if label == WELCOME
            || lookup_russian(WELCOME).is_some_and(|ru| label == ru)
        {
            self.image_frame.set_label(tr!(WELCOME));
        }

        let engine_index = self.output_engine_select.menu_button().value();

        if engine_index == -1 {
            self.output_engine_select
                .set_value(tr!("-Select engine for encryption-"));
        }

        // Labels are translated, so the items are refilled in the language now in use.
        let mode_index = MODE_ITEMS
            .iter()
            .position(|&(_, mode)| mode == self.mode)
            .expect("every mode is listed");
        self.mode_select.clear();
        for &(key, _) in MODE_ITEMS {
            self.mode_select.add_choice(tr!(key));
        }
        self.mode_select.set_value(mode_index as i32);

        if self.state != State::None {
            self.process_button.set_label(self.process_label());
        }

        // SAFETY: this runs outside menu callbacks. All menu user data was
        // allocated by MenuExt::add, and no item handles are retained.
        unsafe { self.menu_bar.unsafe_clear() };
        self.add_menubar_entries();
        self.window.redraw();
    }

    fn build_right_pane() -> (
        Flex,
        Frame,
        Flex,
        Button,
        Button,
        Button,
        Frame,
        HorNiceSlider,
    ) {
        let right_layout = Flex::default()
            .column()
            .with_size(WINDOW_WIDTH / 2, WINDOW_HEIGHT);
        let mut image_frame = Frame::default_fill().with_label(WELCOME);
        image_frame.set_frame(FrameType::DownBox);

        let mut audio_controls = Flex::default_fill().column();
        let play_button = Button::default();
        let pause_button = Button::default();
        let stop_button = Button::default();
        let progress_label = Frame::default().with_label("00:00 / 00:00");
        let progress_slider = HorNiceSlider::default();
        audio_controls.end();
        audio_controls.hide();
        right_layout.end();

        (
            right_layout,
            image_frame,
            audio_controls,
            play_button,
            pause_button,
            stop_button,
            progress_label,
            progress_slider,
        )
    }

    fn build_left_pane() -> (
        Button,
        FileInput,
        InputChoice,
        MultiBrowser,
        Button,
        Button,
        Flex,
        Button,
        Button,
        Button,
        Choice,
        Choice,
    ) {
        let mut left_layout = Flex::default()
            .column()
            .with_size(WINDOW_WIDTH / 2, WINDOW_HEIGHT);

        let options_layout = Flex::default().row();
        let mode_select = Choice::default();
        let mut encoding_select = Choice::default();
        for &(label, _) in ARCHIVE_ENCODINGS {
            encoding_select.add_choice(label);
        }
        encoding_select.set_value(0);
        options_layout.end();
        left_layout.fixed(&options_layout, 48);

        let input_layout = Flex::default().row();
        let select_output_dir_button = Button::default();
        let output_dir_input = FileInput::default();
        let mut output_engine_select = InputChoice::default();
        output_engine_select.input().deactivate();
        output_engine_select.set_value("-Select engine for encryption-");
        left_layout.fixed(&input_layout, 48);
        input_layout.end();

        let mut file_list = MultiBrowser::default();
        file_list.set_selection_color(Color::Blue);
        file_list.set_scrollbar_size(16);

        let select_button_layout = Flex::default().row();
        let select_all_button = Button::default();
        let deselect_all_button = Button::default();
        select_button_layout.end();
        left_layout.fixed(&select_button_layout, 48);

        let button_layout = Flex::default().row();
        let clear_button = Button::default();
        let remove_button = Button::default();
        let mut process_button = Button::default();
        process_button.hide();
        button_layout.end();
        left_layout.fixed(&button_layout, 48);
        left_layout.end();

        (
            select_output_dir_button,
            output_dir_input,
            output_engine_select,
            file_list,
            select_all_button,
            deselect_all_button,
            button_layout,
            clear_button,
            remove_button,
            process_button,
            mode_select,
            encoding_select,
        )
    }

    /// Builds the window and its callbacks.
    fn build() -> Rc<RefCell<Self>> {
        let app = App::default().with_scheme(Scheme::Gleam);
        ColorTheme::new(BLACK_THEME).apply();
        let (audio_sender, audio_receiver) = app::channel();

        let mut window = Window::default()
            .with_size(WINDOW_WIDTH, WINDOW_HEIGHT)
            .with_label("RPGMDec");
        // SAFETY: `LOGO_32PX` is a `'static` include, so the data outlives the image. fltk checks its length.
        window.set_icon(unsafe {
            RgbImage::from_data(LOGO_32PX, 32, 32, ColorDepth::Rgba8).ok()
        });
        window.make_resizable(true);

        let mut window_layout = Flex::default_fill().column();
        let menu_bar = MenuBar::default().with_size(WINDOW_WIDTH, 30);
        window_layout.fixed(&menu_bar, 24);

        let main_layout = Flex::default().row();
        let (
            select_output_dir_button,
            output_dir_input,
            output_engine_select,
            file_list,
            select_all_button,
            deselect_all_button,
            button_layout,
            clear_button,
            remove_button,
            process_button,
            mode_select,
            encoding_select,
        ) = Self::build_left_pane();
        let (
            right_layout,
            image_frame,
            audio_controls,
            play_button,
            pause_button,
            stop_button,
            progress_label,
            progress_slider,
        ) = Self::build_right_pane();

        main_layout.end();
        window_layout.end();
        window.end();
        window.show();

        let translatable = Self::translatable_widgets(
            &select_output_dir_button,
            &select_all_button,
            &deselect_all_button,
            &clear_button,
            &remove_button,
            &play_button,
            &pause_button,
            &stop_button,
        );
        let app = Rc::new_cyclic(|weak| {
            RefCell::new(Self {
                weak_self: weak.clone(),
                translatable,
                archive: None,
                archive_files: Vec::new(),
                removed_archive_entries: HashSet::default(),
                archive_path: None,
                archive_encoding: UTF_8,
                mode: Mode::Decrypt,
                state: State::None,
                file_list_map: IndexMapGx::default(),
                audio_player: None,
                opened_track: None,
                next_player_id: 0,
                image_view: Rc::default(),
                progress_slider_locked: false,
                output_dir_drop: false,
                output_dir_snapshot: None,
                app,
                window,
                audio_sender,
                audio_receiver,
                menu_bar,
                pending_language: None,
                select_output_dir_button,
                output_dir_input,
                output_engine_select,
                mode_select,
                encoding_select,
                file_list,
                select_all_button,
                deselect_all_button,
                button_layout,
                clear_button,
                remove_button,
                process_button,
                right_layout,
                image_frame,
                audio_controls,
                play_button,
                pause_button,
                stop_button,
                progress_label,
                progress_slider,
                about_window: None,
            })
        });

        app.borrow_mut().retranslate(None);
        app.borrow_mut().set_callbacks();
        app
    }

    #[allow(clippy::too_many_arguments)]
    fn translatable_widgets(
        select_output_dir: &Button,
        select_all: &Button,
        deselect_all: &Button,
        clear: &Button,
        remove: &Button,
        play: &Button,
        pause: &Button,
        stop: &Button,
    ) -> Vec<(Widget, &'static str)> {
        vec![
            (
                select_output_dir.as_base_widget(),
                "Select Output Directory",
            ),
            (select_all.as_base_widget(), "Select All"),
            (deselect_all.as_base_widget(), "Deselect All"),
            (clear.as_base_widget(), "Clear"),
            (remove.as_base_widget(), "Remove"),
            (play.as_base_widget(), "Play"),
            (pause.as_base_widget(), "Pause"),
            (stop.as_base_widget(), "Stop"),
        ]
    }

    fn run() {
        let app = Self::build();
        let event_loop = app.borrow().app;

        // `wait` also returns on audio thread messages (`Sender::send` wakes it). An idle callback would keep one core at 100%.
        while event_loop.wait() {
            app.borrow_mut().poll_events();
        }
    }

    fn poll_events(&mut self) {
        // Runs after the drop's events have all been dispatched, so any text FLTK inserted into the output box is undone.
        if let Some(value) = self.output_dir_snapshot.take() {
            self.output_dir_input.set_value(&value);
        }
        if let Some(language) = self.pending_language.take() {
            self.retranslate(Some(language));
        }
        self.poll_audio();
    }

    fn update_display(&mut self, mode: DisplayMode) {
        match mode {
            DisplayMode::Image(image) => {
                self.stop_playback();

                *self.image_view.borrow_mut() = ImageView {
                    image: Some(image),
                    ..ImageView::default()
                };
                self.opened_track = None;

                self.image_frame.set_label("");
                self.image_frame.show();
                self.image_frame.redraw();

                self.audio_controls.hide();
                self.audio_controls.redraw();
            }

            DisplayMode::Audio(index) => {
                self.image_view.borrow_mut().image = None;
                self.opened_track = None;

                self.image_frame.set_label("");
                self.image_frame.hide();
                self.image_frame.redraw();

                let track = match self.open_audio(index) {
                    Ok(track) => track,
                    Err(err) => {
                        self.preview_error(err);
                        return;
                    }
                };

                self.progress_label.set_label(&format!(
                    "00:00 / {}",
                    mmss(track.duration.as_secs() as u64)
                ));

                self.audio_controls.show();
                self.audio_controls.redraw();

                // Kept for Play, so that it doesn't read and probe the file again.
                self.opened_track = Some((index, track));
            }

            DisplayMode::Message(msg) => {
                self.stop_playback();

                self.image_view.borrow_mut().image = None;
                self.opened_track = None;

                self.image_frame.set_label(&msg);
                self.image_frame.show();
                self.image_frame.redraw();

                self.audio_controls.hide();
                self.audio_controls.redraw();
            }
        }

        self.right_layout.layout();
    }

    fn preview_error(&mut self, err: String) {
        alert_default(&err);
        self.update_display(DisplayMode::Message(err));
    }

    fn clear(&mut self) {
        self.state = State::None;
        self.file_list.clear();
        self.file_list_map.clear();
        self.archive_files.clear();
        self.removed_archive_entries.clear();
        self.archive = None;
        self.archive_path = None;
        self.output_engine_select.clear();
        self.output_engine_select
            .set_value(tr!("-Select engine for encryption-"));
        self.process_button.hide();
        self.process_button.redraw();
        self.button_layout.layout();
        self.update_display(DisplayMode::Message(tr!(WELCOME).to_string()));
    }

    fn mode_select_cb(&mut self, this: &mut Choice) {
        if let Some(&(_, mode)) = usize::try_from(this.value())
            .ok()
            .and_then(|index| MODE_ITEMS.get(index))
        {
            self.set_mode(mode);
        }
    }

    fn encoding_select_cb(&mut self, this: &mut Choice) {
        if let Some(&(_, encoding)) = usize::try_from(this.value())
            .ok()
            .and_then(|index| ARCHIVE_ENCODINGS.get(index))
        {
            self.set_archive_encoding(encoding);
        }
    }

    fn clear_button_cb(&mut self, _this: &mut Button) {
        self.clear();
    }

    fn remove_button_cb(&mut self, _this: &mut Button) {
        let selected = self.file_list.selected_items();

        if !selected.is_empty() {
            let keep =
                unselected_mask(self.file_list.size() as usize, &selected);

            // One pass over the entries and one over the list, however many lines are removed.
            let mut index = 0;
            let mut keep_entry = || {
                index += 1;
                keep[index - 1]
            };

            if self.state.is_decrypt_archive() {
                let removed = &mut self.removed_archive_entries;
                self.archive_files.retain(|entry| {
                    let keep = keep_entry();
                    if !keep {
                        removed.insert(entry.index);
                    }
                    keep
                });
            } else {
                self.file_list_map.retain(|_, _| keep_entry());
            }

            self.refill_file_list();
        }

        self.update_display(DisplayMode::Message(String::new()));
    }

    /// Shows the entries in the list, one line each.
    fn refill_file_list(&mut self) {
        self.file_list.clear();

        if self.state.is_decrypt_archive() {
            for file in &self.archive_files {
                self.file_list.add(&browser_filename(Path::new(&file.path)));
            }
        } else {
            for asset in self.file_list_map.values() {
                self.file_list.add(&browser_filename(&asset.display));
            }
        }
    }

    fn add_menu_action(
        &mut self,
        label: &'static str,
        shortcut: Shortcut,
        mut action: impl FnMut(&mut Self) + 'static,
    ) {
        let weak = self.weak_self.clone();
        self.menu_bar
            .add(tr!(label), shortcut, MenuFlag::Normal, move |_| {
                with_application!(weak, |mut_self| action(&mut mut_self));
            });
    }

    fn add_menubar_entries(&mut self) {
        self.add_menu_action(MENU_BAR_ITEMS[0], Shortcut::Ctrl | 'o', |app| {
            let filter = if app.mode == Mode::Decrypt {
                tr!(
                    "Encrypted Assets/Archives \
                     (*.{rpgmvp,rpgmvo,rpgmvm,png_,ogg_,m4a_,rgssad,rgss2a,\
                     rgss3a})\t"
                )
            } else {
                "*"
            };
            let Some(file) = file_chooser(
                tr!("Select File"),
                filter,
                home_dir().unwrap_or_default().join(""),
                true,
            ) else {
                return;
            };
            app.import_paths(&[PathBuf::from(file)]);
        });

        self.add_menu_action(
            MENU_BAR_ITEMS[1],
            Shortcut::Ctrl | Shortcut::Shift | 'o',
            |app| {
                let Some(dir) = dir_chooser(
                    tr!("Select Folder"),
                    &home_dir().unwrap_or_default().join("").to_string_lossy(),
                    true,
                ) else {
                    return;
                };
                app.import_paths(&[PathBuf::from(dir)]);
            },
        );

        let fltk_app = self.app;
        self.menu_bar.add(
            tr!(MENU_BAR_ITEMS[2]),
            Shortcut::Ctrl | 'q',
            MenuFlag::Normal,
            move |_| fltk_app.quit(),
        );


        self.add_menu_action(MENU_BAR_ITEMS[3], Shortcut::None, |app| {
            app.pending_language = Some("ru");
        });
        self.add_menu_action(MENU_BAR_ITEMS[4], Shortcut::None, |app| {
            app.pending_language = Some("en");
        });

        self.menu_bar.add(
            tr!(MENU_BAR_ITEMS[5]),
            Shortcut::None,
            MenuFlag::Normal,
            |_| {
                let url = if USE_RUSSIAN.load(Ordering::Relaxed) {
                    "https://github.com/rpg-maker-translation-tools/rpgmdec/tree/master/docs/help-ru.md"
                } else {
                    "https://github.com/rpg-maker-translation-tools/rpgmdec/tree/master/docs/help.md"
                };
                let _ = open_uri(url);
            },
        );

        self.add_menu_action(
            MENU_BAR_ITEMS[6],
            Shortcut::None,
            Self::show_about,
        );
    }

    fn show_about(&mut self) {
        // Each open builds a new window: delete the previous one first.
        if let Some(old) = self.about_window.take() {
            Window::delete(old);
        }

        let mut about_window = Window::default()
            .with_label(tr!("About RPGMDec"))
            .with_size(600, 320);

        let mut layout = Flex::default_fill().column();

        let mut image_frame = Frame::default();
        // SAFETY: `LOGO_256PX` is a `'static` include, so the data outlives the image. fltk checks its length.
        image_frame.set_image(unsafe {
            RgbImage::from_data(LOGO_256PX, 256, 256, ColorDepth::Rgba8).ok()
        });

        let _frame = Frame::default().with_label(&fmt2(tr!("RPGMDec {}\nLicensed under WTFPL\nRepository: https://github.com/rpg-maker-translation-tools/rpgmdec\nFLTK {}"), env!("CARGO_PKG_VERSION"), &version_str()));

        let mut ok_button = Button::default().with_label(tr!("OK"));

        layout.fixed(&ok_button, 32);
        layout.end();
        about_window.end();
        about_window.make_modal(true);
        about_window.show();

        self.about_window = Some(about_window.clone());
        ok_button.set_callback(move |_| {
            about_window.hide();
        });
    }

    /// Switches the direction. What is listed belongs to the old direction, so the list is cleared.
    fn set_mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.clear();
    }

    fn set_archive_encoding(&mut self, encoding: &'static Encoding) {
        self.archive_encoding = encoding;

        if let Some(archive) = &self.archive {
            let selected: HashSet<_> = self
                .file_list
                .selected_items()
                .into_iter()
                .map(|line| self.archive_files[line as usize - 1].index)
                .collect();
            let window = self.window.clone();
            let (mut files, skipped) = Self::busy(window, || {
                file_task(|| index_archive(archive, encoding))
            });
            files.retain(|file| {
                !self.removed_archive_entries.contains(&file.index)
            });
            self.install_archive_index(files, skipped);
            for (index, file) in self.archive_files.iter().enumerate() {
                if selected.contains(&file.index) {
                    self.file_list.select(index as i32 + 1);
                }
            }
            self.update_display(DisplayMode::Message(String::new()));
        }
    }

    fn set_callbacks(&mut self) {
        let weak = self.weak_self.clone();
        self.clear_button.set_callback(move |this| {
            with_application!(weak, |mut_self| mut_self.clear_button_cb(this));
        });

        let weak = self.weak_self.clone();
        self.mode_select.set_callback(move |this| {
            with_application!(weak, |mut_self| mut_self.mode_select_cb(this));
        });

        let weak = self.weak_self.clone();
        self.encoding_select.set_callback(move |this| {
            with_application!(weak, |mut_self| {
                mut_self.encoding_select_cb(this);
            });
        });

        let weak = self.weak_self.clone();
        self.remove_button.set_callback(move |this| {
            with_application!(weak, |mut_self| mut_self.remove_button_cb(this));
        });

        let weak = self.weak_self.clone();
        self.process_button.set_callback(move |_| {
            with_application!(weak, |mut_self| mut_self.process());
        });

        let weak = self.weak_self.clone();
        self.window.handle(move |_, event| {
            with_application!(weak, event == Event::Paste, |mut_self| mut_self
                .window_handle(event))
        });

        let weak = self.weak_self.clone();
        self.file_list.set_callback(move |this| {
            with_application!(weak, |mut_self| mut_self.file_list_cb(this));
        });

        let weak = self.weak_self.clone();
        self.play_button.set_callback(move |this| {
            with_application!(weak, |mut_self| mut_self.play_button_cb(this));
        });

        let weak = self.weak_self.clone();
        self.pause_button.set_callback(move |this| {
            with_application!(weak, |mut_self| mut_self.pause_button_cb(this));
        });

        let weak = self.weak_self.clone();
        self.stop_button.set_callback(move |this| {
            with_application!(weak, |mut_self| mut_self.stop_button_cb(this));
        });

        let weak = self.weak_self.clone();
        self.select_output_dir_button.set_callback(move |this| {
            with_application!(weak, |mut_self| {
                mut_self.select_output_dir_button_cb(this);
            });
        });

        let weak = self.weak_self.clone();
        self.progress_slider.handle(move |this, event| {
            with_application!(weak, false, |mut_self| mut_self
                .progress_slider_handle(this, event))
        });

        let weak = self.weak_self.clone();
        self.select_all_button.set_callback(move |this| {
            with_application!(weak, |mut_self| {
                mut_self.select_all_button_cb(this);
            });
        });

        let weak = self.weak_self.clone();
        self.deselect_all_button.set_callback(move |this| {
            with_application!(weak, |mut_self| {
                mut_self.deselect_all_button_cb(this);
            });
        });

        let weak = self.weak_self.clone();
        self.output_dir_input.handle(move |this, event| {
            // While the app is busy, a drop must still be swallowed rather than left to FLTK's input, which would insert its text.
            with_application!(weak, matches!(event, Event::Paste | Event::DndEnter | Event::DndDrag | Event::DndRelease), |mut_self| mut_self
                .output_dir_input_handle(this, event))
        });

        let image_view = self.image_view.clone();
        self.image_frame
            .draw(move |this| Self::draw_image_frame(this, &image_view));

        let weak = self.weak_self.clone();
        self.image_frame.handle(move |this, event| {
            with_application!(weak, false, |mut_self| mut_self
                .image_frame_handle(this, event))
        });
    }

    fn process(&mut self) {
        let output_dir = self.output_dir_input.value();
        if let Some(err) = output_dir_error(&output_dir) {
            alert_default(&err);
            return;
        }
        let selected = self.file_list.selected_items();
        if selected.is_empty() {
            alert_default(tr!("No files selected."));
            return;
        }

        let decrypt = self.state.is_decrypt();
        let engine = if decrypt {
            String::new()
        } else if self.output_engine_select.menu_button().value() >= 0
            && let Some(engine) = self.output_engine_select.value()
        {
            engine
        } else {
            alert_default(tr!("Output engine not specified."));
            return;
        };
        let archive_ext = self
            .archive_path
            .as_deref()
            .and_then(Path::extension)
            .and_then(OsStr::to_str)
            .unwrap_or("www");
        let output_dir = Path::new(&output_dir).join(output_dir_name(
            archive_ext,
            decrypt,
            Local::now(),
        ));

        let result = publish_output(&output_dir, |staging| {
            let result = match self.state {
                State::DecryptArchive => {
                    self.decrypt_archive(&selected, staging).map(|()| true)
                }
                State::EncryptArchive => self
                    .encrypt_archive(&selected, staging, &engine)
                    .map(|()| true),
                State::DecryptAsset | State::EncryptAsset => {
                    self.process_assets(&selected, staging, &engine)
                }
                State::None => return false,
            };
            match result {
                Ok(done) => done,
                Err(err) => {
                    if self.window.shown() {
                        alert_default(&fmt1(
                            if decrypt {
                                tr!("Aborting decryption: {}")
                            } else {
                                tr!("Aborting encryption: {}")
                            },
                            &err,
                        ));
                    }
                    false
                }
            }
        });
        if !self.window.shown() {
            return;
        }
        match result {
            Ok(Some(path)) => message_default(&fmt1(
                if decrypt {
                    tr!("Decryption ended. Decrypted entries are put to the {}")
                } else {
                    tr!("Encryption ended. Encrypted entries are put to the {}")
                },
                &path.to_string_lossy(),
            )),
            Ok(None) => {}
            Err(err) => alert_default(&err),
        }
    }

    fn decrypt_archive(
        &mut self,
        selected: &[i32],
        output: &Path,
    ) -> Result<(), String> {
        let entries = &self.archive_files;
        let archive = self
            .archive
            .as_mut()
            .expect("selected entries belong to an open archive");
        let window = self.window.clone();
        Self::busy(window, || {
            file_task(|| {
                check_duplicate_outputs(selected.iter().map(|&item| {
                    PathBuf::from(&entries[item as usize - 1].path)
                }))?;
                write_archive_entries(entries, archive, selected, output)
            })
        })
    }

    fn encrypt_archive(
        &self,
        selected: &[i32],
        output: &Path,
        engine: &str,
    ) -> Result<(), String> {
        let (engine, extension) = archive_target(engine);
        let files = &self.file_list_map;
        let encoding = self.archive_encoding;
        Self::busy(self.window.clone(), || {
            file_task(|| {
                let sources =
                    selected_archive_sources(selected, files, encoding)?;
                write_archive(
                    &output.join("Game").with_extension(extension),
                    &sources,
                    engine,
                )
            })
        })
    }

    fn process_assets(
        &self,
        selected: &[i32],
        output: &Path,
        engine: &str,
    ) -> Result<bool, String> {
        let decrypt = self.state.is_decrypt();
        let jobs: Result<Vec<_>, _> = selected
            .iter()
            .filter_map(|&item| {
                let (path, asset) =
                    self.file_list_map.get_index(item as usize - 1).unwrap();
                let (extension, file_type) = if decrypt {
                    let file_type = asset.file_type?;
                    (file_type.decrypted_extension(), file_type)
                } else {
                    encrypted_asset_kind(path, engine)?
                };
                Some(
                    checked_asset_output(&asset.relative, extension)
                        .map(|relative| (path.as_path(), file_type, relative)),
                )
            })
            .collect();
        let jobs = jobs?;
        check_duplicate_outputs(jobs.iter().map(|(_, _, path)| path.clone()))?;
        let key = if decrypt {
            if jobs.iter().any(|(_, kind, _)| *kind == FileType::M4a) {
                match choice2_default(
                    tr!("M4A decryption without the game key reconstructs \
                         part of the header. Enter the game key for exact \
                         output."),
                    tr!("Enter Key"),
                    tr!("Reconstruct Header"),
                    "",
                ) {
                    Some(0) => {
                        let Some(key) =
                            input_default(tr!("Enter the encryption key"), "")
                        else {
                            return Ok(false);
                        };
                        Some(key_from_text(&key)?)
                    }
                    Some(1) => None,
                    _ => return Ok(false),
                }
            } else {
                None
            }
        } else {
            let Some(key) = self.choose_encryption_key()? else {
                return Ok(false);
            };
            Some(key)
        };

        Self::busy(self.window.clone(), || {
            file_task(|| {
                for (path, file_type, relative) in jobs {
                    let target = output.join(relative);
                    if decrypt {
                        let key =
                            key.as_ref().filter(|_| file_type == FileType::M4a);
                        decrypt_asset_to(path, file_type, &target, key)?;
                    } else {
                        encrypt_asset_to(
                            path,
                            file_type,
                            key.as_ref().expect("encryption requires a key"),
                            &target,
                        )?;
                    }
                }
                Ok(true)
            })
        })
    }

    fn choose_encryption_key(&self) -> Result<Option<AssetDecrypter>, String> {
        let choice = choice2_default(
            tr!("Asset encryption requires a key. Set it manually or from \
                 file?"),
            tr!("Manually"),
            tr!("From File"),
            "",
        );
        match choice {
            None => Ok(None),
            Some(0) => {
                let key = input_default(tr!("Enter the encryption key"), "")
                    .ok_or_else(|| {
                        tr!("No encryption key entered.").to_owned()
                    })?;
                key_from_text(&key).map(Some)
            }
            Some(_) => {
                let Some(path) = file_chooser(
                    tr!("Select Encrypted File"),
                    "*",
                    home_dir().unwrap_or_default(),
                    true,
                ) else {
                    return Ok(None);
                };
                let path = Path::new(&path);
                let extension = path.extension().ok_or_else(|| {
                    tr!("Passed path is not a file.").to_owned()
                })?;
                let file_type = FileType::try_from(extension)
                    .map_err(|err| err.to_string())?;
                validate_key_source(file_type)?;
                Self::busy(self.window.clone(), || {
                    file_task(|| {
                        let mut data = Vec::new();
                        File::open(path)
                            .and_then(|file| {
                                file.take(KEY_PREFIX_BYTES as u64)
                                    .read_to_end(&mut data)
                            })
                            .map_err(|err| {
                                path_error(
                                    tr!("Reading file {} failed: {}"),
                                    path,
                                    &err,
                                )
                            })?;
                        key_from_text(&key_from_file(&data, file_type)?)
                            .map(Some)
                    })
                })
            }
        }
    }

    fn busy<T>(mut window: Window, work: impl FnOnce() -> T) -> T {
        window.set_cursor(MouseCursor::Wait);
        window.deactivate();
        app::flush();
        let result = work();
        if window.shown() {
            window.activate();
            window.set_cursor(MouseCursor::Default);
        }
        result
    }

    fn parse_archive(&mut self, path: &Path) -> bool {
        let archive_path = path.to_path_buf();
        let encoding = self.archive_encoding;
        let result = Self::busy(self.window.clone(), || {
            file_task(move || {
                let file = File::open(&archive_path).map_err(|err| {
                    path_error(
                        tr!("Reading file {} failed: {}"),
                        &archive_path,
                        &err,
                    )
                })?;
                let archive = decrypt_from_reader(BufReader::new(file))
                    .map_err(|err| {
                        path_error(
                            tr!("Decrypting file {} failed: {}"),
                            &archive_path,
                            &err,
                        )
                    })?;
                let (files, skipped) = index_archive(&archive, encoding);
                Ok::<_, String>((archive, files, skipped))
            })
        });

        match result {
            Ok((archive, files, skipped)) => {
                self.clear();
                self.state = State::DecryptArchive;
                self.archive = Some(archive);
                self.archive_path = Some(path.to_path_buf());
                self.install_archive_index(files, skipped);
                true
            }
            Err(err) => {
                alert_default(&err);
                false
            }
        }
    }

    fn install_archive_index(
        &mut self,
        files: Vec<ArchiveFile>,
        skipped: usize,
    ) {
        self.archive_files = files;
        self.refill_file_list();

        if skipped > 0 {
            alert_default(&fmt2(
                tr!("{} entries were skipped, their names aren't valid {}. \
                     Pick another encoding in the encoding selector."),
                &skipped.to_string(),
                self.archive_encoding.name(),
            ));
        }
    }

    fn add_asset(
        &mut self,
        path: PathBuf,
        relative: PathBuf,
        display: PathBuf,
    ) {
        let Some(entry) =
            asset_entry(&path, self.file_list_map.contains_key(&path))
        else {
            return;
        };
        self.file_list.add(&browser_filename(&display));
        self.file_list_map.insert(
            path,
            AssetFile {
                file_type: entry.file_type(),
                relative,
                display,
            },
        );
    }

    fn import_paths(&mut self, paths: &[PathBuf]) {
        let files = match Self::busy(self.window.clone(), || {
            file_task(|| collect_files(paths))
        }) {
            Ok(files) => files,
            Err(err) => {
                alert_default(&err);
                return;
            }
        };
        let decrypt = self.mode == Mode::Decrypt;
        let files: Vec<_> = files
            .into_iter()
            .filter(|file| file.state.is_decrypt() == decrypt)
            .collect();
        let Some((state, archive)) = choose_import(&files) else {
            return;
        };

        if let Some(archive) = archive {
            if !self.parse_archive(archive) {
                return;
            }
        } else {
            self.clear();
            self.state = state;
            for file in files.into_iter().filter(|file| file.state == state) {
                self.add_asset(file.path, file.relative, file.display);
            }
        }

        match self.state {
            State::EncryptAsset => {
                self.output_engine_select.clear();
                self.output_engine_select.add(MV_ENGINE_LABEL);
                self.output_engine_select.add(MZ_ENGINE_LABEL);
            }

            State::EncryptArchive => {
                self.output_engine_select.clear();
                self.output_engine_select.add(XP_ENGINE_LABEL);
                self.output_engine_select.add(VX_ENGINE_LABEL);
                self.output_engine_select.add(VXACE_ENGINE_LABEL);
            }

            State::DecryptArchive | State::DecryptAsset | State::None => {}
        }

        self.process_button.set_label(self.process_label());

        self.process_button.show();
        self.process_button.redraw();
        self.button_layout.layout();
    }

    fn window_handle(&mut self, event: Event) -> bool {
        match event {
            Event::DndEnter | Event::DndDrag | Event::DndRelease => true,
            Event::Paste => {
                if let Some(paths) = dropped_paths(&event_text())
                    .filter(|paths| !paths.is_empty())
                {
                    self.import_paths(&paths);
                } else {
                    alert_default(tr!(
                        "The drop does not contain valid local paths."
                    ));
                }
                true
            }
            _ => false,
        }
    }

    /// Index of the current line when it is selected, matching the archive's or map's entries.
    fn selected_index(&self) -> Option<usize> {
        let line = self.file_list.value();
        (line >= 1 && self.file_list.selected(line)).then(|| line as usize - 1)
    }

    fn file_data(&mut self, index: usize) -> Result<Vec<u8>, String> {
        let window = self.window.clone();
        if let Some(archive) = &mut self.archive {
            let entry = &self.archive_files[index];
            Self::busy(window, || {
                file_task(|| {
                    let reader =
                        archive.read_entry(entry.index).map_err(|err| {
                            path_error(
                                tr!("Reading file {} failed: {}"),
                                Path::new(&entry.path),
                                &err,
                            )
                        })?;
                    read_preview(
                        reader,
                        0,
                        tr!("This archive entry is too large to preview. \
                             Extract it to open it."),
                    )
                })
            })
        } else {
            Self::busy(window, || {
                file_task(|| entry_data(&self.file_list_map, index))
            })
        }
    }

    fn file_list_cb(&mut self, _: &mut MultiBrowser) {
        let Some(index) = self.selected_index() else {
            self.update_display(DisplayMode::Message(String::new()));
            return;
        };
        let path = if self.state.is_decrypt_archive() {
            Path::new(&self.archive_files[index].path)
        } else {
            self.file_list_map.get_index(index).unwrap().0.as_path()
        };
        let extension = path
            .extension()
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_ascii_lowercase();

        self.stop_playback();

        match extension.as_str() {
            MV_PNG_EXT | MZ_PNG_EXT | PNG_EXT => {
                let png_data = match self.file_data(index) {
                    Ok(png_data) => png_data,
                    Err(err) => {
                        self.preview_error(err);
                        return;
                    }
                };

                let image = png_preview(&png_data);

                let image = match image {
                    Ok(image) => image,
                    Err(err) => {
                        self.preview_error(fmt1(
                            tr!("Unable to parse PNG data from the file: {}"),
                            &err,
                        ));
                        return;
                    }
                };

                self.update_display(DisplayMode::Image(image));
            }
            MV_OGG_EXT | MZ_OGG_EXT | MV_M4A_EXT | MZ_M4A_EXT | OGG_EXT
            | M4A_EXT => {
                self.update_display(DisplayMode::Audio(index));
            }
            "rxdata" | "rvdata" | "rvdata2" => {
                self.update_display(DisplayMode::Message(fmt1(
                    tr!("{}: Binary file contents can't be displayed."),
                    &extension,
                )));
            }
            "ttf" | "otf" => {
                let font_data = match self.file_data(index) {
                    Ok(font_data) => font_data,
                    Err(err) => {
                        self.preview_error(err);
                        return;
                    }
                };

                let image = Self::busy(self.window.clone(), || {
                    file_task(move || {
                        let font = Font::from_bytes(
                            &*font_data,
                            FontSettings::default(),
                        )
                        .map_err(str::to_owned)?;
                        compose_text_rgb(
                            &font,
                            "The quick brown fox jumps over the lazy dog",
                            24.0,
                        )
                        .ok_or_else(|| "invalid text layout".to_owned())
                    })
                })
                .and_then(|(width, height, pixels)| {
                    RgbImage::new(&pixels, width, height, ColorDepth::Rgb8)
                        .map(PreviewImage::Rgb)
                        .map_err(|err| err.to_string())
                });
                match image {
                    Ok(image) => self.update_display(DisplayMode::Image(image)),
                    Err(err) => self.preview_error(fmt1(
                        tr!("Font parsing failed: {}"),
                        &err,
                    )),
                }
            }
            _ => {
                self.update_display(DisplayMode::Message(fmt1(
                    tr!("{}: Unsupported file extension. If it's something \
                         that can be displayed, open an issue in our GitHub \
                         repository."),
                    &extension,
                )));
            }
        }
    }

    fn select_output_dir_button_cb(&mut self, _: &mut Button) {
        let Some(dir) = dir_chooser(
            tr!("Select Output Directory"),
            &home_dir().unwrap_or_default().join("").to_string_lossy(),
            true,
        ) else {
            return;
        };

        self.output_dir_input.set_value(&dir);
    }

    fn select_all_button_cb(&mut self, _: &mut Button) {
        for item in 1..=self.file_list.size() {
            self.file_list.select(item);
        }
    }

    fn deselect_all_button_cb(&mut self, _: &mut Button) {
        for item in self.file_list.selected_items() {
            self.file_list.deselect(item);
        }
    }

    fn output_dir_input_handle(
        &mut self,
        this: &mut FileInput,
        event: Event,
    ) -> bool {
        // Handling the drag events here keeps FLTK's input from taking focus during the drag and from inserting the dropped text. Dropped paths then arrive as `DndRelease` followed by `Paste`. Keyboard `Paste` goes to the focused widget only, so an unfocused input's `Paste` is a drop too.
        match event {
            Event::DndEnter => {
                self.output_dir_drop = false;
                true
            }
            Event::DndDrag => true,
            Event::DndRelease => {
                self.output_dir_drop = true;
                self.output_dir_snapshot = Some(this.value());
                true
            }
            Event::DndLeave => {
                self.output_dir_drop = false;
                false
            }
            Event::Paste
                if std::mem::replace(&mut self.output_dir_drop, false)
                    || !this.has_focus() =>
            {
                let Some(paths) = dropped_paths(&event_text())
                    .filter(|paths| !paths.is_empty())
                else {
                    alert_default(tr!(
                        "The drop does not contain valid local paths."
                    ));
                    return true;
                };
                if let [path] = paths.as_slice()
                    && path.is_dir()
                    && let Some(path) = path.to_str()
                {
                    this.set_value(path);
                    self.output_dir_snapshot = None;
                } else {
                    self.import_paths(&paths);
                }
                true
            }
            _ => false,
        }
    }

    fn draw_image_frame(this: &Frame, image_view: &RefCell<ImageView>) {
        if !this.label().is_empty() {
            // A labelled frame is drawn by FLTK.
            return;
        }

        draw_box(
            this.frame(),
            this.x(),
            this.y(),
            this.w(),
            this.h(),
            this.color(),
        );

        let Ok(mut view) = image_view.try_borrow_mut() else {
            return;
        };
        let ImageView {
            image: Some(ref mut image),
            scale,
            offset_x,
            offset_y,
            ..
        } = *view
        else {
            return;
        };

        push_clip(this.x(), this.y(), this.width(), this.height());

        // Zoom is a factor of the picture's own size, so 100% is its real size. `draw` only clips: the image has to be scaled itself.
        // `data_w`/`data_h` stay the real size, so repeated scaling doesn't compound.
        let (data_w, data_h) = image.data_size();
        let (zoomed_width, zoomed_height) = zoomed_size(data_w, data_h, scale);

        image.draw_scaled(
            this.x() + offset_x,
            this.y() + offset_y,
            zoomed_width,
            zoomed_height,
        );

        pop_clip();
    }

    fn image_frame_handle(&self, this: &mut Frame, event: Event) -> bool {
        let mut view = self.image_view.borrow_mut();
        match event {
            Event::MouseWheel => {
                let (mouse_x, mouse_y) = app::event_coords();
                let mouse = (mouse_x - this.x(), mouse_y - this.y());

                let max_scale = view.image.as_ref().map_or(MAX_ZOOM, |image| {
                    let (width, height) = image.data_size();
                    max_zoom(width, height)
                });
                (view.scale, view.offset_x, view.offset_y) = zoom_at(
                    view.scale,
                    (view.offset_x, view.offset_y),
                    mouse,
                    app::event_dy(),
                    max_scale,
                );

                drop(view);
                this.redraw();
                true
            }
            Event::Push => {
                if view.image.is_some() {
                    view.last_mouse_pos = Some(app::event_coords());
                    true
                } else {
                    false
                }
            }
            Event::Drag => {
                if view.image.is_some() {
                    if let Some((last_x, last_y)) = view.last_mouse_pos {
                        let (event_x, event_y) = app::event_coords();
                        view.offset_x += event_x - last_x;
                        view.offset_y += event_y - last_y;
                        view.last_mouse_pos = Some((event_x, event_y));
                        drop(view);
                        this.redraw();
                        return true;
                    }
                    true
                } else {
                    false
                }
            }
            Event::Released => {
                view.last_mouse_pos = None;
                true
            }
            _ => false,
        }
    }
}

fn main() {
    Application::run();
}

#[cfg(test)]
mod tests;
