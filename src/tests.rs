use super::*;
use rpgmasd::encrypt;
use std::fs;
use symphonia::core::codecs::CodecParameters;

/// A directory under the system temp dir, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir()
            .join(format!("rpgmdec-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A file of an archive, pointing into `data` at `range`.
fn archive_file(path: &str, index: usize) -> ArchiveFile {
    ArchiveFile {
        path: path.to_owned(),
        index,
    }
}

fn read_archive_entry(
    archive: &mut StreamArchive<impl Read + Seek>,
    index: usize,
) -> Vec<u8> {
    let mut data = Vec::new();
    archive
        .read_entry(index)
        .unwrap()
        .read_to_end(&mut data)
        .unwrap();
    data
}

/// An in-memory entry, to build archives from.
struct MemEntry {
    path: Vec<u8>,
    data: Vec<u8>,
}

impl EntrySource for MemEntry {
    fn path(&self) -> &[u8] {
        &self.path
    }

    fn size(&self) -> usize {
        self.data.len()
    }

    fn open(&self) -> io::Result<impl Read> {
        Ok(self.data.as_slice())
    }
}

fn build_archive(entries: Vec<(Vec<u8>, Vec<u8>)>, engine: Engine) -> Vec<u8> {
    let sources: Vec<MemEntry> = entries
        .into_iter()
        .map(|(path, data)| MemEntry { path, data })
        .collect();
    let mut archive = Vec::new();
    encrypt_to_writer(&sources, engine, &mut archive).unwrap();
    archive
}

/// Plain PNG content: a signature and a 1x1 IHDR, which the library checks when it derives a key, then a payload.
const PLAIN_PNG: &[u8] = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x06\x00\x00\x00asset payload bytes";

#[test]
fn is_contained_accepts_plain_relative_paths() {
    for path in ["a/b", "a/./b", "Data/Map001.rxdata"] {
        assert!(is_contained(path), "{path}");
    }
}

#[test]
fn is_contained_rejects_paths_that_can_escape() {
    for path in ["", "../x", "a/../../b", "/abs", "C:x", "a:b"] {
        assert!(!is_contained(path), "{path}");
    }
}

#[test]
fn is_contained_splits_on_backslash_only_on_windows() {
    assert_eq!(is_contained("..\\x"), !cfg!(windows));
}

#[test]
fn asset_relative_path_preserves_nested_directories_below_a_source_root() {
    let path = Path::new("/x/www/a/www/b.png");

    assert_eq!(
        asset_relative_path(path, None),
        PathBuf::from("www/a/www/b.png")
    );
    assert_eq!(
        asset_relative_path(path, Some(Path::new("/x/www/a"))),
        PathBuf::from("www/b.png")
    );
    assert_eq!(
        asset_relative_path(Path::new("www/b.png"), None),
        PathBuf::from("www/b.png")
    );
}

#[test]
fn asset_relative_path_starts_at_www_or_falls_back_to_the_file_name() {
    assert_eq!(
        asset_relative_path(Path::new("/x/www/a/b.png"), None),
        PathBuf::from("www/a/b.png")
    );
    assert_eq!(
        asset_relative_path(Path::new("/x/Data/b.png"), None),
        PathBuf::from("b.png")
    );
    assert_eq!(
        asset_relative_path(Path::new("b.png"), None),
        PathBuf::from("b.png")
    );
}

#[test]
fn relative_path_matches_whole_components_only() {
    assert!(first_anchor_path(Path::new("Data/x"), &["Data"]).is_some());
    assert!(first_anchor_path(Path::new("Data2/x"), &["Data"]).is_none());
}

#[test]
fn detect_state_from_path_classifies_by_extension_and_directory() {
    let cases = [
        ("Game.rgss3a", Some(State::DecryptArchive)),
        ("Game.rgssad", Some(State::DecryptArchive)),
        ("Game.rgss2a", Some(State::DecryptArchive)),
        ("www/img/x.rpgmvp", Some(State::DecryptAsset)),
        ("x.png_", Some(State::DecryptAsset)),
        ("www/img/x.png", Some(State::EncryptAsset)),
        ("www/img/X.PNG", Some(State::EncryptAsset)),
        ("Graphics/x.png", Some(State::EncryptArchive)),
        ("Fonts/x.ttf", Some(State::EncryptArchive)),
        ("x.png", None),
        ("Data/x", None),
    ];

    for (path, expected) in cases {
        let state =
            imported_file(PathBuf::from(path), None).map(|file| file.state);
        assert!(state == expected, "{path}");
    }
}

#[test]
fn should_include_file_admits_only_what_the_state_processes() {
    let cases = [
        ("www/a.png", State::EncryptAsset, true),
        ("www/a.ttf", State::EncryptAsset, false),
        ("Fonts/a.ttf", State::EncryptArchive, true),
        ("Data/a.png", State::EncryptArchive, true),
        ("a/a.png", State::EncryptArchive, false),
        ("Data/a.txt", State::EncryptArchive, false),
        ("Data/a.rgss3a", State::DecryptArchive, true),
        ("Data/a.rpgmvp", State::DecryptArchive, false),
        ("www/a.rpgmvp", State::DecryptAsset, true),
        ("Data/a.rgss3a", State::DecryptAsset, false),
        ("www/a", State::EncryptAsset, false),
        ("Data/a.rgss3a", State::None, false),
        ("www/a.png", State::None, false),
    ];

    for (path, state, expected) in cases {
        let included = imported_file(PathBuf::from(path), None)
            .is_some_and(|file| file.state == state);
        assert_eq!(included, expected, "{path}");
    }
}

#[test]
fn encrypted_asset_kind_maps_engine_and_extension() {
    assert_eq!(
        encrypted_asset_kind(Path::new("a.png"), "MV"),
        Some((MV_PNG_EXT, FileType::Png))
    );
    assert_eq!(
        encrypted_asset_kind(Path::new("a.png"), "MZ"),
        Some((MZ_PNG_EXT, FileType::Png))
    );
    assert_eq!(
        encrypted_asset_kind(Path::new("a.ogg"), "MV"),
        Some((MV_OGG_EXT, FileType::Ogg))
    );
    assert_eq!(
        encrypted_asset_kind(Path::new("a.ogg"), "MZ"),
        Some((MZ_OGG_EXT, FileType::Ogg))
    );
    assert_eq!(
        encrypted_asset_kind(Path::new("a.m4a"), "MV"),
        Some((MV_M4A_EXT, FileType::M4a))
    );
    assert_eq!(
        encrypted_asset_kind(Path::new("a.m4a"), "MZ"),
        Some((MZ_M4A_EXT, FileType::M4a))
    );
    assert_eq!(
        encrypted_asset_kind(Path::new("A.PNG"), "MV"),
        Some((MV_PNG_EXT, FileType::Png))
    );
}

#[test]
fn encrypted_asset_kind_is_none_for_other_engines_and_extensions() {
    for engine in ["XP", "VX", "VX Ace", "Unknown"] {
        assert_eq!(encrypted_asset_kind(Path::new("a.png"), engine), None);
    }
    assert_eq!(encrypted_asset_kind(Path::new("a.jpg"), "MV"), None);
    assert_eq!(encrypted_asset_kind(Path::new("a"), "MV"), None);
}

#[test]
fn fmt_helpers_fill_placeholders_in_order() {
    assert_eq!(fmt1("a {} b {}", "X"), "a X b {}");
    assert_eq!(fmt1("no slots", "X"), "no slots");
    assert_eq!(fmt2("{} and {}", "A", "B"), "A and B");
}

#[test]
fn path_error_fills_the_path_and_the_error() {
    assert_eq!(
        path_error("Reading {} failed: {}", Path::new("/p/f"), &"boom"),
        "Reading /p/f failed: boom"
    );
}

#[test]
fn write_error_names_the_path_and_the_cause() {
    let msg = write_error(Path::new("out/f.bin"), &io::Error::other("denied"));

    assert!(msg.contains("out/f.bin") && msg.contains("denied"), "{msg}");
}

#[test]
fn russian_translations_keep_their_placeholders() {
    assert_ne!(RUSSIAN.len(), 0);
    assert!(RUSSIAN.is_sorted_by_key(|&(key, _)| key));
    assert!(RUSSIAN.windows(2).all(|pair| pair[0].0 < pair[1].0));

    for &(key, value) in RUSSIAN {
        assert_eq!(
            key.matches("{}").count(),
            value.matches("{}").count(),
            "{key}"
        );
    }
}

#[test]
fn russian_translations_cover_the_static_labels() {
    let labels = MENU_BAR_ITEMS
        .iter()
        .chain(MODE_ITEMS.iter().map(|(label, _)| label))
        .chain(std::iter::once(&WELCOME));

    for label in labels {
        assert!(lookup_russian(label).is_some(), "{label}");
    }
}

#[test]
fn create_and_write_with_parents_make_missing_directories() {
    let dir = TempDir::new("write-parents");
    let path = dir.path().join("a/b/c.bin");

    write_with_parents(&path, b"payload").unwrap();

    assert_eq!(fs::read(&path).unwrap(), b"payload");
}

#[test]
fn write_with_parents_reports_the_stage_that_failed() {
    let dir = TempDir::new("write-failures");

    let blocker = dir.path().join("file");
    fs::write(&blocker, b"").unwrap();
    let err = write_with_parents(&blocker.join("x.bin"), b"").unwrap_err();
    assert!(matches!(err, WriteError::CreateDirectory(..)), "{err}");

    let target = dir.path().join("dir");
    fs::create_dir(&target).unwrap();
    let err = write_with_parents(&target, b"").unwrap_err();
    assert!(matches!(err, WriteError::WriteFile(..)), "{err}");
}

#[test]
fn first_duplicate_output_reports_the_first_repeat() {
    let outputs = |names: &[&str]| {
        names
            .iter()
            .map(|name| PathBuf::from(*name))
            .collect::<Vec<_>>()
    };

    assert_eq!(
        first_duplicate_output(outputs(&["a", "b", "c"]).into_iter()),
        None
    );
    assert_eq!(
        first_duplicate_output(outputs(&["a", "b", "a", "b"]).into_iter()),
        Some(PathBuf::from("a"))
    );
    assert_eq!(
        first_duplicate_output(outputs(&["a", "b", "b", "a"]).into_iter()),
        Some(PathBuf::from("b"))
    );
}

#[test]
fn duplicate_check_name_lowercases_only_on_windows() {
    let expected = if cfg!(windows) {
        "data/map.rxdata"
    } else {
        "Data/Map.rxdata"
    };

    assert_eq!(
        duplicate_check_name(PathBuf::from("Data/Map.rxdata")),
        PathBuf::from(expected)
    );
}

#[test]
fn index_archive_round_trips_names_and_contents() {
    for engine in [Engine::Older, Engine::Vxace] {
        let mut archive = decrypt_from_reader(Cursor::new(build_archive(
            vec![
                (b"Data\\A.bin".to_vec(), b"alpha".to_vec()),
                (b"Graphics\\b.bin".to_vec(), b"beta!".to_vec()),
            ],
            engine,
        )))
        .unwrap();
        let (files, skipped) = index_archive(&archive, UTF_8);

        assert_eq!(skipped, 0);
        let names: Vec<_> =
            files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(names, ["Data/A.bin", "Graphics/b.bin"]);
        assert_eq!(read_archive_entry(&mut archive, files[0].index), b"alpha");
        assert_eq!(read_archive_entry(&mut archive, files[1].index), b"beta!");
    }
}

#[test]
fn index_archive_decodes_names_with_the_given_encoding() {
    let (name, _, unmappable) = SHIFT_JIS.encode("Map\\あ.bin");
    assert!(!unmappable);
    let archive = decrypt_from_reader(Cursor::new(build_archive(
        vec![(name.into_owned(), b"x".to_vec())],
        Engine::Older,
    )))
    .unwrap();
    let (files, skipped) = index_archive(&archive, SHIFT_JIS);

    assert_eq!(skipped, 0);
    assert_eq!(files[0].path, "Map/あ.bin");
}

#[test]
fn index_archive_skips_names_the_encoding_cannot_decode() {
    let archive = decrypt_from_reader(Cursor::new(build_archive(
        vec![
            (vec![0xFF, b'.', b'b'], b"x".to_vec()),
            (b"ok.bin".to_vec(), b"y".to_vec()),
        ],
        Engine::Older,
    )))
    .unwrap();
    let (files, skipped) = index_archive(&archive, UTF_8);

    assert_eq!(skipped, 1);
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "ok.bin");
}

#[test]
fn write_archive_entries_writes_nested_entries() {
    let dir = TempDir::new("archive-nested");
    let files = [archive_file("Data/a/b.bin", 0)];
    let mut archive = decrypt_from_reader(Cursor::new(build_archive(
        vec![(b"a".to_vec(), b"bc".to_vec())],
        Engine::Older,
    )))
    .unwrap();

    write_archive_entries(&files, &mut archive, &[1], dir.path()).unwrap();

    assert_eq!(fs::read(dir.path().join("Data/a/b.bin")).unwrap(), b"bc");
}

#[test]
fn write_archive_entries_refuses_paths_outside_the_output() {
    let dir = TempDir::new("archive-escape");
    let out = dir.path().join("out");
    let files = [archive_file("../escape.bin", 0)];
    let mut archive = decrypt_from_reader(Cursor::new(build_archive(
        vec![(b"a".to_vec(), b"x".to_vec())],
        Engine::Older,
    )))
    .unwrap();

    write_archive_entries(&files, &mut archive, &[1], &out).unwrap_err();

    assert!(!dir.path().join("escape.bin").exists());
}

#[test]
fn write_archive_entries_with_nothing_selected_writes_nothing() {
    let dir = TempDir::new("archive-empty");
    let files = [archive_file("a.bin", 0)];
    let mut archive = decrypt_from_reader(Cursor::new(build_archive(
        vec![(b"a".to_vec(), b"x".to_vec())],
        Engine::Older,
    )))
    .unwrap();

    write_archive_entries(&files, &mut archive, &[], dir.path()).unwrap();

    assert!(fs::read_dir(dir.path()).unwrap().next().is_none());
}

#[test]
fn archive_entry_name_preserves_the_imported_relative_path() {
    assert_eq!(
        archive_entry_name(Path::new("Data/Map001.rxdata"), UTF_8),
        Ok(b"Data\\Map001.rxdata".to_vec())
    );
    assert_eq!(
        archive_entry_name(Path::new("Graphics/Data/a.rxdata"), UTF_8),
        Ok(b"Graphics\\Data\\a.rxdata".to_vec())
    );
}

#[test]
fn archive_entry_name_rejects_names_the_encoding_cannot_hold() {
    let emoji = Path::new("Data/😀.rxdata");
    assert_eq!(
        archive_entry_name(emoji, UTF_8),
        Ok("Data\\😀.rxdata".as_bytes().to_vec())
    );

    let err = archive_entry_name(emoji, SHIFT_JIS).unwrap_err();
    assert!(err.contains("Shift_JIS"), "{err}");
}

#[test]
fn archive_entry_name_rejects_absolute_paths() {
    let err =
        archive_entry_name(Path::new("/x/y/a.rxdata"), UTF_8).unwrap_err();
    assert!(err.contains("/x/y/a.rxdata"), "{err}");
}

#[test]
fn write_archive_writes_sources_that_read_back() {
    let dir = TempDir::new("archive-write");
    let source = dir.path().join("src.bin");
    fs::write(&source, b"hello").unwrap();
    let sources = [ArchiveSource {
        path: b"Data\\src.bin".to_vec(),
        file: source,
        size: 5,
    }];
    let out = dir.path().join("out/Game.rgss3a");

    write_archive(&out, &sources, Engine::Vxace).unwrap();

    let mut archive = decrypt_from_reader(File::open(&out).unwrap()).unwrap();
    let (files, _) = index_archive(&archive, UTF_8);
    assert_eq!(files[0].path, "Data/src.bin");
    assert_eq!(read_archive_entry(&mut archive, files[0].index), b"hello");
}

#[test]
fn write_archive_removes_the_archive_when_a_source_is_missing() {
    let dir = TempDir::new("archive-fail");
    let present = dir.path().join("present.bin");
    write_with_parents(&present, b"abcd").unwrap();
    // The first source is written before the missing one fails.
    let sources = [
        ArchiveSource {
            path: b"Data\\present.bin".to_vec(),
            file: present,
            size: 4,
        },
        ArchiveSource {
            path: b"Data\\gone.bin".to_vec(),
            file: dir.path().join("gone.bin"),
            size: 4,
        },
    ];
    let out = dir.path().join("Game.rgss3a");
    write_archive(&out, &sources, Engine::Vxace).unwrap_err();
    assert!(!out.exists());

    write_with_parents(&out, b"earlier run").unwrap();
    write_archive(&out, &sources, Engine::Vxace).unwrap_err();
    assert_eq!(fs::read(&out).unwrap(), b"earlier run");
}

#[test]
fn strip_asset_header_returns_the_decrypted_payload() {
    let encrypted =
        encrypt(PLAIN_PNG, FileType::Png, rpgmasd::DEFAULT_KEY).unwrap();

    assert_eq!(
        strip_asset_header(encrypted, FileType::Png).unwrap(),
        PLAIN_PNG
    );
}

#[test]
fn decrypt_asset_to_writes_the_payload_under_its_decrypted_name() {
    let dir = TempDir::new("asset-decrypt");
    let input = dir.path().join("in/www/img/x.rpgmvp");
    let encrypted =
        encrypt(PLAIN_PNG, FileType::Png, rpgmasd::DEFAULT_KEY).unwrap();
    write_with_parents(&input, &encrypted).unwrap();
    let out = dir.path().join("out");

    decrypt_asset_to(&input, FileType::Png, &out.join("www/img/x.png"), None)
        .unwrap();

    assert_eq!(fs::read(out.join("www/img/x.png")).unwrap(), PLAIN_PNG);
}

#[test]
fn decrypt_asset_to_rejects_truncated_input_without_writing() {
    let dir = TempDir::new("asset-short");
    let input = dir.path().join("www/x.rpgmvp");
    write_with_parents(&input, b"RPGM").unwrap();
    let out = dir.path().join("out");

    decrypt_asset_to(&input, FileType::Png, &out, None).unwrap_err();

    assert!(!out.exists());
}

#[test]
fn encrypt_asset_to_writes_the_engine_extension_and_round_trips() {
    for (engine, output_name) in [("MV", "x.rpgmvp"), ("MZ", "x.png_")] {
        let dir = TempDir::new(&format!("asset-encrypt-{engine}"));
        let input = dir.path().join("www/x.png");
        write_with_parents(&input, PLAIN_PNG).unwrap();
        let out = dir.path().join("out");

        let (extension, file_type) =
            encrypted_asset_kind(&input, engine).unwrap();
        let key = key_from_text(rpgmasd::DEFAULT_KEY).unwrap();
        encrypt_asset_to(
            &input,
            file_type,
            &key,
            &out.join("www/x").with_extension(extension),
        )
        .unwrap();

        let encrypted = out.join("www").join(output_name);
        let back = dir.path().join("back");
        decrypt_asset_to(
            &encrypted,
            FileType::Png,
            &back.join("www/x.png"),
            None,
        )
        .unwrap();
        assert_eq!(fs::read(back.join("www/x.png")).unwrap(), PLAIN_PNG);
    }
}

#[test]
fn asset_output_requires_a_contained_path() {
    assert_eq!(
        checked_asset_output(Path::new("www/img/x.png"), "png_").unwrap(),
        Path::new("www/img/x.png_")
    );
    assert!(checked_asset_output(Path::new("/www/img/x.png"), "png_").is_err());
}

#[test]
fn copy_pcm_copies_what_both_sides_hold() {
    let pcm = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];

    let mut offset = 0;
    let mut out = [0.0; 4];
    assert_eq!(copy_pcm(&pcm, &mut offset, &mut out, 2), 2);
    assert_eq!(out, [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(offset, 4);

    // Only two samples are left in `pcm`, so `out` keeps its tail.
    let mut out = [9.0; 6];
    assert_eq!(copy_pcm(&pcm, &mut offset, &mut out, 2), 1);
    assert_eq!(out, [5.0, 6.0, 9.0, 9.0, 9.0, 9.0]);
    assert_eq!(offset, 6);
}

#[test]
fn copy_pcm_copies_a_partial_frame_and_counts_whole_frames() {
    let pcm = [1.0, 2.0, 3.0];
    let mut offset = 0;
    let mut out = [0.0; 4];

    assert_eq!(copy_pcm(&pcm, &mut offset, &mut out, 2), 1);
    assert_eq!(offset, 3);
    assert_eq!(out, [1.0, 2.0, 3.0, 0.0]);
}

#[test]
fn font_preview_preserves_glyph_ink_and_uses_the_layout_bounds() {
    let font = Font::from_bytes(
        include_bytes!("../tests/fixtures/Lato-Regular.ttf").as_slice(),
        FontSettings::default(),
    )
    .unwrap();
    let (_, bitmap) = font.rasterize('j', 24.0);
    let (width, height, rgb) = compose_text_rgb(&font, "j", 24.0).unwrap();
    assert_eq!(rgb.len(), width as usize * height as usize * 3);
    assert_eq!(
        rgb.as_chunks::<3>()
            .0
            .iter()
            .filter(|pixel| pixel[0] != 0)
            .count(),
        bitmap.iter().filter(|&&alpha| alpha != 0).count(),
    );
    assert!(compose_text_rgb(&font, "", 24.0).is_none());
}

#[test]
fn browser_filename_treats_an_at_sign_as_part_of_the_name() {
    assert_eq!(browser_filename(Path::new("@btitle.png")), "@.@btitle.png");
}

#[cfg(unix)]
#[test]
fn collect_files_reports_an_unreadable_subfolder() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new("unreadable-import");
    write_with_parents(&dir.path().join("Graphics/a.png"), b"").unwrap();
    let blocked = dir.path().join("Graphics/blocked");
    fs::create_dir(&blocked).unwrap();
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o000)).unwrap();
    let inaccessible = fs::read_dir(&blocked).is_err();
    let result = collect_files(&[dir.path().to_path_buf()]);
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o700)).unwrap();

    // A privileged test runner can walk this directory despite its permissions.
    if inaccessible {
        assert!(matches!(result, Err(err) if err.contains("blocked")));
    }
}

#[test]
fn collect_files_reports_a_missing_source() {
    let dir = TempDir::new("missing-import");
    let path = dir.path().join("missing");
    let result = collect_files(&[path]);
    assert!(matches!(result, Err(err) if err.contains("missing")));
}

#[test]
fn open_track_reports_bytes_that_are_not_media() {
    assert!(
        Application::open_track(b"not media".to_vec()).is_err(),
        "bytes that are not media must not open"
    );
}

/// The default audio track of a fixture, and the format it was probed from.
fn probed_audio(data: &[u8]) -> (Track, Box<dyn FormatReader>) {
    let format = Application::open_track(data.to_vec()).unwrap();
    let track = format.default_track(TrackType::Audio).unwrap().clone();

    (track, format)
}

#[test]
fn playable_audio_builds_a_decoder_for_the_fixtures() {
    let fixtures: [&[u8]; 2] = [
        include_bytes!("../tests/fixtures/tone.ogg"),
        include_bytes!("../tests/fixtures/tone.m4a"),
    ];

    for data in fixtures {
        let (track, format) = probed_audio(data);
        let audio = Application::playable_audio(&track, format).unwrap();

        assert_eq!((audio.channels, audio.sample_rate), (1, 8000));
        assert!(audio.duration > Time::ZERO);
        assert_eq!(audio.track_id, track.id);
    }
}

#[test]
fn playable_audio_rejects_a_track_without_timing_or_format() {
    let mutations: [fn(&mut Track); 5] = [
        |track| track.time_base = None,
        |track| track.duration = None,
        |track| {
            if let Some(CodecParameters::Audio(parameters)) =
                &mut track.codec_params
            {
                parameters.sample_rate = Some(0);
            }
        },
        |track| {
            if let Some(CodecParameters::Audio(parameters)) =
                &mut track.codec_params
            {
                parameters.sample_rate = None;
            }
        },
        |track| {
            if let Some(CodecParameters::Audio(parameters)) =
                &mut track.codec_params
            {
                parameters.channels = None;
            }
        },
    ];

    for mutate in mutations {
        let (mut track, format) =
            probed_audio(include_bytes!("../tests/fixtures/tone.ogg"));
        mutate(&mut track);

        let err = Application::playable_audio(&track, format)
            .err()
            .expect("a track missing its timing or format must not play");
        assert!(matches!(err, PlayableError::Unplayable), "{err}");
    }
}

#[test]
fn decrypt_asset_to_reports_an_unreadable_input() {
    let dir = TempDir::new("asset-missing");
    let out = dir.path().join("out");

    decrypt_asset_to(
        &dir.path().join("missing.rpgmvp"),
        FileType::Png,
        &out,
        None,
    )
    .unwrap_err();

    assert!(!out.exists());
}

#[test]
fn encrypt_asset_to_reports_content_that_is_not_of_its_type() {
    let dir = TempDir::new("asset-not-png");
    let input = dir.path().join("www/x.png");
    write_with_parents(&input, b"not a png").unwrap();
    let out = dir.path().join("out");

    encrypt_asset_to(
        &input,
        FileType::Png,
        &key_from_text(rpgmasd::DEFAULT_KEY).unwrap(),
        &out,
    )
    .unwrap_err();

    assert!(!out.exists());
}

#[cfg(unix)]
#[test]
fn archive_entry_name_rejects_paths_that_are_not_unicode() {
    use std::os::unix::ffi::OsStrExt;

    let path = Path::new(OsStr::from_bytes(b"Data/\xFF.bin"));

    archive_entry_name(path, UTF_8).unwrap_err();
}

#[cfg(windows)]
#[test]
fn archive_entry_name_rejects_paths_that_are_not_unicode() {
    use std::os::windows::ffi::OsStringExt;

    // A lone surrogate is a valid Windows file name but not Unicode.
    let wide: Vec<u16> = "Data/"
        .encode_utf16()
        .chain([0xD800])
        .chain(".bin".encode_utf16())
        .collect();
    let path = PathBuf::from(std::ffi::OsString::from_wide(&wide));

    archive_entry_name(&path, UTF_8).unwrap_err();
}

#[test]
fn encrypt_asset_to_reports_an_unreadable_input() {
    let dir = TempDir::new("asset-encrypt-missing");
    let out = dir.path().join("out");

    encrypt_asset_to(
        &dir.path().join("www/missing.png"),
        FileType::Png,
        &key_from_text(rpgmasd::DEFAULT_KEY).unwrap(),
        &out,
    )
    .unwrap_err();

    assert!(!out.exists());
}

/// The tone fixture, opened and ready to decode.
fn fixture_audio() -> AudioTrack {
    let (track, format) =
        probed_audio(include_bytes!("../tests/fixtures/tone.ogg"));
    Application::playable_audio(&track, format).unwrap()
}

/// Every sample of the tone fixture, decoded by symphonia directly rather than through `fill`.
fn decoded_fixture() -> Vec<f32> {
    let mut hint = Hint::new();
    hint.with_extension("ogg");
    let src = Box::new(Cursor::new(
        include_bytes!("../tests/fixtures/tone.ogg").as_slice(),
    ));
    let mss = MediaSourceStream::new(src, MediaSourceStreamOptions::default());
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            mss,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .unwrap();
    let track = format.default_track(TrackType::Audio).unwrap().clone();
    let parameters = track
        .codec_params
        .as_ref()
        .and_then(|parameters| parameters.audio())
        .unwrap();
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(parameters, &AudioDecoderOptions::default())
        .unwrap();

    // `copy_to_vec_interleaved` replaces its vector, so each packet goes through `chunk`.
    let mut pcm = Vec::new();
    let mut chunk = Vec::new();
    while let Some(packet) = format.next_packet().unwrap() {
        decoder
            .decode(&packet)
            .unwrap()
            .copy_to_vec_interleaved(&mut chunk);
        pcm.extend_from_slice(&chunk);
    }

    pcm
}

#[test]
fn audio_fill_ends_once_and_silences_the_rest() {
    let decoded = decoded_fixture();
    assert_ne!(decoded.len(), 0);
    let mut audio = fixture_audio();
    let mut out = vec![1f32; 1 << 20];
    let mut ends = 0;

    audio.fill(&mut out, None, |_| {}, |_| ends += 1).unwrap();

    assert_eq!(ends, 1);
    assert_eq!(out[..decoded.len()], decoded[..]);
    assert!(out[decoded.len()..].iter().all(|&sample| sample == 0.0));
}

/// The 3.5 s tone fixture, opened and ready to decode.
fn long_fixture_audio() -> AudioTrack {
    let (track, format) =
        probed_audio(include_bytes!("../tests/fixtures/tone_3s.ogg"));
    Application::playable_audio(&track, format).unwrap()
}

/// Plays `audio` to its end in `chunk`-sample calls, moving it to `seek` first. Returns the seconds reported and how many times it ended.
fn play_out(
    audio: &mut AudioTrack,
    seek: Option<u64>,
    chunk: usize,
) -> (Vec<u64>, usize) {
    let mut seconds = Vec::new();
    let mut ends = 0;
    let mut out = vec![0f32; chunk];
    let mut seek = seek;

    for _ in 0..1000 {
        audio
            .fill(
                &mut out,
                seek.take(),
                |second| seconds.push(second),
                |_| ends += 1,
            )
            .unwrap();

        if ends > 0 {
            break;
        }
    }

    (seconds, ends)
}

#[test]
fn audio_fill_reports_each_new_second_once() {
    let (seconds, ends) = play_out(&mut long_fixture_audio(), None, 1024);

    assert_eq!(ends, 1);
    // The caller reports second 0 itself, so only the seconds after it show up here.
    assert_eq!(seconds, [1, 2, 3]);
}

#[test]
fn audio_seek_moves_the_reports_to_the_seek_second() {
    let mut audio = long_fixture_audio();
    assert!(
        audio.duration.as_secs() >= 3,
        "the fixture must run past second 3"
    );

    let mut out = vec![0f32; 1024];
    audio.fill(&mut out, None, |_| {}, |_| {}).unwrap();

    // Playback from the start would report second 1 first. A coarse seek lands at or just before second 3.
    let (seconds, ends) = play_out(&mut audio, Some(3), 1024);

    assert_eq!(ends, 1);
    assert!(
        matches!(seconds.first(), Some(&first) if (2..=3).contains(&first)),
        "{seconds:?}"
    );
}

#[test]
fn playable_audio_reports_a_codec_without_a_decoder() {
    use symphonia::core::codecs::audio::AudioCodecId;
    use symphonia::core::common::FourCc;

    let (mut track, format) =
        probed_audio(include_bytes!("../tests/fixtures/tone.ogg"));
    if let Some(CodecParameters::Audio(parameters)) = &mut track.codec_params {
        parameters.codec = AudioCodecId::new(FourCc::new(*b"zzzz"));
    }

    assert!(
        matches!(
            Application::playable_audio(&track, format),
            Err(PlayableError::Decoder(_))
        ),
        "a codec without a decoder must not play"
    );
}

#[test]
fn collect_files_keeps_explicit_inputs_and_expands_folders() {
    let dir = TempDir::new("collect-plain");
    let first = dir.path().join("a.rgss3a");
    let second = dir.path().join("b.png_");
    let folder = dir.path().join("folder");
    fs::write(&first, b"").unwrap();
    fs::write(&second, b"").unwrap();
    write_with_parents(&folder.join("www/c.ogg"), b"").unwrap();

    let files = collect_files(&[first.clone(), second.clone(), folder.clone()])
        .unwrap();
    assert_eq!(
        files.into_iter().map(|file| file.path).collect::<Vec<_>>(),
        [first, second, folder.join("www/c.ogg")]
    );
}

#[test]
fn state_decrypt_flags_match_only_the_decrypt_states() {
    let cases = [
        (State::None, false, false),
        (State::EncryptAsset, false, false),
        (State::EncryptArchive, false, false),
        (State::DecryptAsset, false, true),
        (State::DecryptArchive, true, true),
    ];

    for (state, archive, decrypt) in cases {
        assert_eq!(state.is_decrypt_archive(), archive);
        assert_eq!(state.is_decrypt(), decrypt);
    }
}

#[test]
fn zoom_at_stays_within_its_limits_and_snaps_to_full_size() {
    let zoom = |scale: f32, direction| {
        zoom_at(scale, (0, 0), (0, 0), direction, MAX_ZOOM).0
    };

    // The limits are where zooming past them stops: they are fixed points, not exact values.
    let top = zoom(1e6, MouseWheel::Up);
    let bottom = zoom(1e-6, MouseWheel::Down);
    assert!(0.0 < bottom && bottom < top && top < 1e6);
    assert_eq!(zoom(top, MouseWheel::Up), top);
    assert_eq!(zoom(bottom, MouseWheel::Down), bottom);

    // One step below full size snaps back to exactly 1.0; the step is read from the code, not assumed.
    let step = zoom(2.0, MouseWheel::Up) / 2.0;
    assert_eq!(zoom(1.0 / step, MouseWheel::Up), 1.0);
    assert_eq!(zoom(1.0, MouseWheel::None), 1.0);
}

#[test]
fn zoom_at_steps_toward_the_wheel_direction() {
    let zoom = |scale: f32, direction| {
        zoom_at(scale, (0, 0), (0, 0), direction, MAX_ZOOM).0
    };

    assert!(zoom(1.0, MouseWheel::Up) > 1.0);
    assert!(zoom(1.0, MouseWheel::Down) < 1.0);
    let round_trip = zoom(zoom(2.0, MouseWheel::Up), MouseWheel::Down);
    assert!((round_trip - 2.0).abs() < 1e-4, "{round_trip}");
}

#[test]
fn zoom_at_keeps_the_picture_point_under_the_mouse() {
    let (old_scale, offset, mouse) = (1.25, (10, 20), (100, 50));

    for direction in [MouseWheel::Up, MouseWheel::Down] {
        let (scale, x, y) =
            zoom_at(old_scale, offset, mouse, direction, MAX_ZOOM);

        // Picture point under the mouse, before and after the step. Offsets are whole pixels, so allow one pixel.
        let before = (
            (mouse.0 - offset.0) as f32 / old_scale,
            (mouse.1 - offset.1) as f32 / old_scale,
        );
        let after =
            ((mouse.0 - x) as f32 / scale, (mouse.1 - y) as f32 / scale);

        assert!((before.0 - after.0).abs() <= 1.0 / scale, "scale {scale}");
        assert!((before.1 - after.1).abs() <= 1.0 / scale, "scale {scale}");
    }
}

#[test]
fn max_zoom_keeps_the_zoomed_picture_within_the_preview_budget() {
    // 64 M pixels is the budget: 8192 x 8192 is at its limit, a 2048 x 2048 picture can zoom 4x.
    assert_eq!(max_zoom(8192, 8192), 1.0);
    assert_eq!(max_zoom(2048, 2048), 4.0);
    assert_eq!(max_zoom(1, 1), MAX_ZOOM);
    let (width, height) = (2048, 2048);
    let zoomed = zoomed_size(width, height, max_zoom(width, height));
    assert!(zoomed.0 as u64 * zoomed.1 as u64 <= MAX_PREVIEW_BYTES / 4);
}

#[test]
fn zoomed_size_scales_each_side_and_keeps_at_least_a_pixel() {
    assert_eq!(zoomed_size(100, 50, 0.5), (50, 25));
    assert_eq!(zoomed_size(1, 1, 0.1), (1, 1));
    assert_eq!(zoomed_size(10, 10, 16.0), (160, 160));
}

fn asset_record(relative: &str, file_type: Option<FileType>) -> AssetFile {
    AssetFile {
        file_type,
        relative: relative.into(),
        display: relative.into(),
    }
}

#[test]
fn selected_archive_sources_follow_the_selection() {
    let dir = TempDir::new("archive-sources");
    let present = dir.path().join("Data/a.bin");
    write_with_parents(&present, b"abc").unwrap();

    let mut map = IndexMapGx::default();
    map.insert(present, asset_record("Data/a.bin", None));

    let sources = selected_archive_sources(&[1], &map, UTF_8).unwrap();
    assert_eq!(sources[0].path, b"Data\\a.bin");
    assert_eq!(sources[0].size, 3);
}

#[test]
fn selected_archive_sources_fail_on_unreadable_files() {
    let dir = TempDir::new("archive-sources-missing");

    let mut map = IndexMapGx::default();
    map.insert(
        dir.path().join("Data/missing.bin"),
        asset_record("Data/missing.bin", None),
    );

    assert!(
        selected_archive_sources(&[1], &map, UTF_8).is_err(),
        "a missing file must fail the selection"
    );
}

#[test]
fn archive_target_maps_each_engine_to_its_format() {
    assert!(matches!(archive_target(XP_ENGINE_LABEL).0, Engine::Older));
    assert!(matches!(archive_target(VX_ENGINE_LABEL).0, Engine::Older));
    assert!(matches!(
        archive_target(VXACE_ENGINE_LABEL).0,
        Engine::Vxace
    ));

    assert_eq!(archive_target(XP_ENGINE_LABEL).1, XP_RGSSAD_EXT);
    assert_eq!(archive_target(VX_ENGINE_LABEL).1, VX_RGSS2A_EXT);
    assert_eq!(archive_target(VXACE_ENGINE_LABEL).1, VXACE_RGSS3A_EXT);
}

#[test]
fn asset_entry_maps_each_asset_kind() {
    let unlisted = false;

    assert_eq!(
        asset_entry(Path::new("www/A.RPGMVP"), unlisted),
        Some(AssetEntry::Encrypted(FileType::Png))
    );
    assert_eq!(
        asset_entry(Path::new("www/B.RPGMVO"), unlisted),
        Some(AssetEntry::Encrypted(FileType::Ogg))
    );
    // Decrypted assets have no encrypted type: they are candidates for encryption.
    assert_eq!(
        asset_entry(Path::new("www/a.png"), unlisted),
        Some(AssetEntry::Plain)
    );
    assert_eq!(
        asset_entry(Path::new("Fonts/c.ttf"), unlisted),
        Some(AssetEntry::Plain)
    );
}

#[test]
fn asset_entry_rejects_non_assets() {
    let (listed, unlisted) = (true, false);

    // Already listed, so it is not listed again.
    assert!(asset_entry(Path::new("www/a.png"), listed).is_none());
    assert!(asset_entry(Path::new("www/a.txt"), unlisted).is_none());
    // A path with no file name has no extension either, so it is rejected before the name is read.
    assert!(asset_entry(Path::new("/"), unlisted).is_none());
}

#[test]
fn unselected_mask_keeps_what_is_not_selected() {
    assert_eq!(unselected_mask(3, &[]), [true, true, true]);
    assert_eq!(unselected_mask(3, &[1]), [false, true, true]);
    assert_eq!(unselected_mask(3, &[3]), [true, true, false]);
    assert_eq!(unselected_mask(3, &[1, 2, 3]), [false, false, false]);
    assert_eq!(unselected_mask(3, &[3, 1]), [false, true, false]);
}

#[test]
fn entry_data_reads_each_kind_of_entry() {
    let dir = TempDir::new("entry-data");
    let decrypted = dir.path().join("a.png");
    fs::write(&decrypted, PLAIN_PNG).unwrap();

    // Not the plain file's content, so each index must return its own payload.
    let mut other = PLAIN_PNG.to_vec();
    *other.last_mut().unwrap() ^= 0xff;
    let input = dir.path().join("www/x.png");
    write_with_parents(&input, &other).unwrap();
    encrypt_asset_to(
        &input,
        FileType::Png,
        &key_from_text(rpgmasd::DEFAULT_KEY).unwrap(),
        &dir.path().join("out/www/x.rpgmvp"),
    )
    .unwrap();

    let mut map = IndexMapGx::default();
    map.insert(decrypted, asset_record("a.png", None));
    map.insert(
        dir.path().join("out/www/x.rpgmvp"),
        asset_record("www/x.rpgmvp", Some(FileType::Png)),
    );

    assert_eq!(entry_data(&map, 0).unwrap(), PLAIN_PNG);
    assert_eq!(entry_data(&map, 1).unwrap(), other.as_slice());

    let mut missing = IndexMapGx::default();
    missing.insert(
        dir.path().join("missing.png"),
        asset_record("missing.png", None),
    );
    let err = entry_data(&missing, 0).unwrap_err();
    assert!(err.contains("missing.png"), "{err}");
}

#[test]
fn loose_preview_rejects_an_oversized_file_before_reading() {
    let dir = TempDir::new("oversized-preview");
    let path = dir.path().join("oversized.ogg");
    File::create(&path)
        .unwrap()
        .set_len(MAX_PREVIEW_BYTES + 1)
        .unwrap();
    let mut map = IndexMapGx::default();
    map.insert(path, asset_record("oversized.ogg", None));
    assert!(entry_data(&map, 0).is_err());
}

#[test]
fn publishing_keeps_an_earlier_run_and_discards_partial_output() {
    let dir = TempDir::new("publish-output");
    let requested = dir.path().join("run");
    let first = publish_output(&requested, |staging| {
        write_with_parents(&staging.join("asset"), b"first").unwrap();
        true
    })
    .unwrap()
    .unwrap();

    assert_eq!(
        publish_output(&requested, |staging| {
            write_with_parents(&staging.join("asset"), b"partial").unwrap();
            false
        })
        .unwrap(),
        None
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);

    let second = publish_output(&requested, |staging| {
        write_with_parents(&staging.join("asset"), b"second").unwrap();
        true
    })
    .unwrap()
    .unwrap();
    assert_eq!(first, requested);
    assert_ne!(first, second);
    assert_eq!(fs::read(first.join("asset")).unwrap(), b"first");
    assert_eq!(fs::read(second.join("asset")).unwrap(), b"second");
}

#[test]
fn duplicate_archive_names_fail_before_creating_output() {
    let dir = TempDir::new("archive-duplicates");
    let source = dir.path().join("source");
    fs::write(&source, b"x").unwrap();
    let sources = [0, 1].map(|_| ArchiveSource {
        path: b"Data\\a.bin".to_vec(),
        file: source.clone(),
        size: 1,
    });
    let output = dir.path().join("Game.rgss3a");

    assert!(write_archive(&output, &sources, Engine::Older).is_err());
    assert!(!output.exists());
}

#[cfg(windows)]
#[test]
fn extraction_rejects_windows_reserved_names_and_aliases() {
    for path in [
        "Data/CON.txt",
        "Graphics/image.png.",
        "Audio/track.ogg ",
        "LPT¹",
    ] {
        assert!(!is_contained(path), "{path}");
    }
}

mod audit;
mod ui;
