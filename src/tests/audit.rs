use super::*;

#[test]
fn decode_drop_path_preserves_plain_paths_and_decodes_local_file_uris() {
    let plain = "Audio/theme%20song+mix.ogg";
    assert_eq!(decode_drop_path(plain), Some(PathBuf::from(plain)));

    #[cfg(unix)]
    let (uri, path) = (
        "file:///game/Audio/theme%20song+mix%23demo.ogg",
        "/game/Audio/theme song+mix#demo.ogg",
    );
    #[cfg(windows)]
    let (uri, path) = (
        "file:///C:/game/Audio/theme%20song+mix%23demo.ogg",
        "C:/game/Audio/theme song+mix#demo.ogg",
    );
    assert_eq!(decode_drop_path(uri), Some(PathBuf::from(path)));
}

#[test]
fn decode_drop_path_rejects_unsupported_and_malformed_uris() {
    for uri in [
        "https://example.com/theme.ogg",
        "file://example.com/theme.ogg",
        "file:///C:/game/Audio/theme%2G.ogg",
    ] {
        assert_eq!(decode_drop_path(uri), None, "{uri}");
    }
}

#[test]
fn key_from_file_rejects_an_encrypted_m4a() {
    let encrypted = encrypt(
        include_bytes!("../../tests/fixtures/tone.m4a"),
        FileType::M4a,
        rpgmasd::DEFAULT_KEY,
    )
    .unwrap();

    assert!(key_from_file(&encrypted, FileType::M4a).is_err());
}

#[test]
fn import_keeps_the_first_archive_anchor_under_the_import_root() {
    let root = Path::new("/outer/Data/Game");
    let path = root.join("Graphics/Data/title.png");
    let file = imported_file(path, Some(root)).unwrap();

    assert_eq!(file.relative, PathBuf::from("Graphics/Data/title.png"));
    assert_eq!(file.state, State::EncryptArchive);
}

#[test]
fn oversized_png_is_rejected_before_decoding() {
    let mut header = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    header.extend(10_000u32.to_be_bytes());
    header.extend(10_000u32.to_be_bytes());
    assert_eq!(
        png_preview(&header).unwrap_err(),
        "This image is too large to preview."
    );
}

#[test]
fn mz_import_keeps_distinct_asset_paths_in_both_modes() {
    let root = Path::new("Game");
    for relative in ["img/characters/Hero.png", "img/faces/Hero.png"] {
        let plain = imported_file(root.join(relative), Some(root)).unwrap();
        assert_eq!(plain.state, State::EncryptAsset);
        assert_eq!(plain.relative, Path::new(relative));

        let encrypted_path = Path::new(relative).with_extension("png_");
        let encrypted =
            imported_file(root.join(&encrypted_path), Some(root)).unwrap();
        assert_eq!(encrypted.state, State::DecryptAsset);
        assert_eq!(encrypted.relative, encrypted_path);
    }
}

#[test]
fn streamed_m4a_decryption_uses_the_real_key_or_reconstructs_the_header() {
    let dir = TempDir::new("m4a-round-trip");
    let source = dir.path().join("track.m4a");
    let encrypted = dir.path().join("track.rpgmvm");
    let exact = dir.path().join("exact.m4a");
    let recovered = dir.path().join("recovered.m4a");

    let mut plain = include_bytes!("../../tests/fixtures/tone.m4a").to_vec();
    plain[8..12].copy_from_slice(b"isom");
    fs::write(&source, &plain).unwrap();

    let key = key_from_text(rpgmasd::DEFAULT_KEY).unwrap();
    encrypt_asset_to(&source, FileType::M4a, &key, &encrypted).unwrap();
    decrypt_asset_to(&encrypted, FileType::M4a, &exact, Some(&key)).unwrap();
    decrypt_asset_to(&encrypted, FileType::M4a, &recovered, None).unwrap();

    assert_eq!(fs::read(exact).unwrap(), plain);
    plain[8..12].copy_from_slice(b"M4A ");
    assert_eq!(fs::read(recovered).unwrap(), plain);
}

#[test]
fn shift_jis_rejects_a_name_that_decodes_to_another_path() {
    let name = Path::new("Data/Price¥100.rxdata");
    assert!(archive_entry_name(name, SHIFT_JIS).is_err());
    assert!(archive_entry_name(name, UTF_8).is_ok());
}

#[test]
fn publishing_tries_a_suffix_if_an_empty_directory_appears() {
    let dir = TempDir::new("publish-collision");
    let requested = dir.path().join("run");
    let published = publish_output(&requested, |staging| {
        fs::create_dir(&requested).unwrap();
        fs::write(staging.join("asset"), b"complete").unwrap();
        true
    })
    .unwrap()
    .unwrap();

    assert_eq!(published, dir.path().join("run_1"));
    assert_eq!(fs::read(published.join("asset")).unwrap(), b"complete");
    assert_eq!(fs::read_dir(requested).unwrap().count(), 0);
}

#[test]
fn message_arguments_are_never_interpreted_as_placeholders() {
    assert_eq!(
        path_error(
            "Reading {} failed: {}",
            Path::new("Data/item{}.png"),
            &"denied"
        ),
        "Reading Data/item{}.png failed: denied",
    );
}

#[test]
fn a_failed_audio_seek_preserves_the_buffered_samples() {
    let mut reference = long_fixture_audio();
    let mut seeking = long_fixture_audio();
    let mut expected = [0.0; 16];
    let mut actual = [0.0; 16];
    reference.fill(&mut expected, None, |_| {}, |_| {}).unwrap();
    seeking.fill(&mut actual, None, |_| {}, |_| {}).unwrap();

    reference.fill(&mut expected, None, |_| {}, |_| {}).unwrap();
    seeking.fill(&mut actual, Some(60), |_| {}, |_| {}).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn parent_anchor_names_do_not_hijack_game_mode_or_paths() {
    let mz_root = Path::new("/outer/Data/MyMZGame");
    let mz =
        imported_file(mz_root.join("img/characters/Hero.png"), Some(mz_root))
            .unwrap();
    assert_eq!(mz.state, State::EncryptAsset);
    assert_eq!(mz.relative, Path::new("img/characters/Hero.png"));

    let mz_dec = imported_file(
        PathBuf::from("/outer/www/MyMZGame/img/characters/Hero.png_"),
        Some(Path::new("/outer/www/MyMZGame")),
    )
    .unwrap();
    assert_eq!(mz_dec.state, State::DecryptAsset);
    assert_eq!(mz_dec.relative, Path::new("img/characters/Hero.png_"));

    let xp_root = Path::new("/outer/www/XPGame");
    let xp = imported_file(xp_root.join("Graphics/Title.png"), Some(xp_root))
        .unwrap();
    assert_eq!(xp.state, State::EncryptArchive);
    assert_eq!(xp.relative, Path::new("Graphics/Title.png"));

    let sub_root = Path::new("/outer/Data/XPGame/Graphics/Pictures");
    let sub =
        imported_file(sub_root.join("Title.png"), Some(sub_root)).unwrap();
    assert_eq!(sub.state, State::EncryptArchive);
    assert_eq!(sub.relative, Path::new("Graphics/Pictures/Title.png"));

    let mv_sub = Path::new("/outer/Data/MVGame/www/img/characters");
    let mv = imported_file(mv_sub.join("Hero.png"), Some(mv_sub)).unwrap();
    assert_eq!(mv.state, State::EncryptAsset);
    assert_eq!(mv.relative, Path::new("www/img/characters/Hero.png"));
}

#[test]
fn opening_mz_subfolder_preserves_img_and_audio_prefix() {
    for root in [Path::new("Game/img"), Path::new("Game/img/characters")] {
        let plain = imported_file(
            PathBuf::from("Game/img/characters/Hero.png"),
            Some(root),
        )
        .unwrap();
        assert_eq!(plain.state, State::EncryptAsset);
        assert_eq!(plain.relative, Path::new("img/characters/Hero.png"));

        let encrypted = imported_file(
            PathBuf::from("Game/img/characters/Hero.png_"),
            Some(root),
        )
        .unwrap();
        assert_eq!(encrypted.state, State::DecryptAsset);
        assert_eq!(encrypted.relative, Path::new("img/characters/Hero.png_"));
    }
}

#[test]
fn real_audio_device_streams_ogg_and_m4a_when_available() {
    let Some(device) = cpal::default_host().default_output_device() else {
        return;
    };
    let (sender, receiver) = app::channel();
    for data in [
        include_bytes!("../../tests/fixtures/tone.ogg").as_slice(),
        include_bytes!("../../tests/fixtures/tone.m4a").as_slice(),
    ] {
        let (probed, format) = probed_audio(data);
        let track = Application::playable_audio(&probed, format).unwrap();
        let config = cpal::StreamConfig {
            channels: track.channels,
            sample_rate: track.sample_rate,
            buffer_size: cpal::BufferSize::Default,
        };
        let paused = Arc::new(AtomicBool::new(false));
        let seek_pos = Arc::new(AtomicU64::new(u64::MAX));
        let Ok(stream) = device.build_output_stream(
            config,
            output_callback::<cpal::OutputCallbackInfo>(
                track,
                paused,
                seek_pos,
                sender,
                1,
                cpal::OutputCallbackInfo::timestamp,
            ),
            |_| {},
            None,
        ) else {
            return;
        };
        stream.play().unwrap();
        std::thread::sleep(Duration::from_millis(50));
        drop(stream);
        while let Some(report) = receiver.recv() {
            assert!(!matches!(report, AudioReport::Error { .. }), "{report:?}");
        }
    }
}
