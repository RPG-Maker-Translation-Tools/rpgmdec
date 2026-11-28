use crate::{
    ARCHIVE_DIRS, EXTRA_ASSET_EXTS, State,
    dialog::{alert_default, input_default, message_default},
    i18n::{fmt1, path_error, tr},
};
use rpgmad_lib::{VX_RGSS2A_EXT, VXACE_RGSS3A_EXT, XP_RGSSAD_EXT};
use rpgmasd::{DECRYPTED_ASSET_EXTS, ENCRYPTED_ASSET_EXTS};
use std::{
    ffi::OsStr,
    fs::{metadata, read_dir},
    path::{Component, Path, PathBuf},
};

pub fn first_anchor_path(
    candidate: &Path,
    anchors: &[&str],
) -> Option<PathBuf> {
    let mut components = candidate.components();
    let anchor = components.find(|component| {
        matches!(
            component,
            Component::Normal(name)
                if anchors.iter().any(|anchor| *name == *anchor)
        )
    })?;
    Some(Path::new(anchor.as_os_str()).join(components.as_path()))
}

pub fn relative_within_root(
    path: &Path,
    anchors: &[&str],
    root: &Path,
) -> Option<PathBuf> {
    let suffix = path.strip_prefix(root).ok()?;
    if let Some(name) = root.file_name()
        && anchors.iter().any(|anchor| name == *anchor)
    {
        return Some(Path::new(name).join(suffix));
    }
    first_anchor_path(suffix, anchors)
}

pub fn relative_from_ancestor(
    suffix: &Path,
    anchors: &[&str],
    root: &Path,
) -> Option<PathBuf> {
    let normal: Vec<&OsStr> = root
        .components()
        .filter_map(|component| match component {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect();
    let mut pos = normal
        .iter()
        .rposition(|name| anchors.iter().any(|anchor| *name == *anchor))?;
    if matches!(normal[pos].to_str(), Some("img" | "audio"))
        && pos > 0
        && normal[pos - 1] == "www"
        && anchors.contains(&"www")
    {
        pos -= 1;
    }
    let mut relative = PathBuf::new();
    for name in &normal[pos..] {
        relative.push(name);
    }
    relative.push(suffix);
    Some(relative)
}

pub fn asset_relative_path(path: &Path, root: Option<&Path>) -> PathBuf {
    let rooted = root.and_then(|root| {
        let suffix = path.strip_prefix(root).ok()?;
        relative_within_root(path, &["www"], root)
            .or_else(|| relative_within_root(path, &["img", "audio"], root))
            .or_else(|| {
                relative_from_ancestor(suffix, &["www", "img", "audio"], root)
            })
            .or_else(|| Some(suffix.to_path_buf()))
    });
    rooted
        .or_else(|| first_anchor_path(path, &["www"]))
        .or_else(|| first_anchor_path(path, &["img", "audio"]))
        .or_else(|| path.file_name().map(PathBuf::from))
        .unwrap_or_default()
}

pub struct ImportedFile {
    pub path: PathBuf,
    pub relative: PathBuf,
    pub display: PathBuf,
    pub state: State,
}

pub fn classify_encryption_path(
    path: &Path,
    ext: &str,
    root: Option<&Path>,
) -> Option<(State, PathBuf)> {
    const ALL_ANCHORS: &[&str] =
        &["www", "Audio", "Graphics", "Data", "Fonts", "img", "audio"];
    let decrypted = DECRYPTED_ASSET_EXTS.contains(&ext);
    let archive_allowed = decrypted || EXTRA_ASSET_EXTS.contains(&ext);

    let Some(root) = root else {
        if let Some(relative) = first_anchor_path(path, &["www"]) {
            return decrypted.then_some((State::EncryptAsset, relative));
        }
        if archive_allowed
            && let Some(relative) = first_anchor_path(path, &ARCHIVE_DIRS)
        {
            return Some((State::EncryptArchive, relative));
        }
        if decrypted
            && let Some(relative) = first_anchor_path(path, &["img", "audio"])
        {
            return Some((State::EncryptAsset, relative));
        }
        return None;
    };

    if let Some(relative) = relative_within_root(path, &["www"], root) {
        return decrypted.then_some((State::EncryptAsset, relative));
    }
    if archive_allowed
        && let Some(relative) = relative_within_root(path, &ARCHIVE_DIRS, root)
    {
        return Some((State::EncryptArchive, relative));
    }
    if decrypted
        && let Some(relative) =
            relative_within_root(path, &["img", "audio"], root)
    {
        return Some((State::EncryptAsset, relative));
    }

    let suffix = path.strip_prefix(root).ok()?;
    let relative = relative_from_ancestor(suffix, ALL_ANCHORS, root)?;
    let anchor = relative.components().next()?.as_os_str().to_str()?;
    if matches!(anchor, "www" | "img" | "audio") {
        decrypted.then_some((State::EncryptAsset, relative))
    } else {
        archive_allowed.then_some((State::EncryptArchive, relative))
    }
}

pub fn imported_file(
    path: PathBuf,
    root: Option<&Path>,
) -> Option<ImportedFile> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    let ext = extension.as_str();
    let filename = path.file_name()?;
    let (state, relative) =
        if matches!(ext, XP_RGSSAD_EXT | VX_RGSS2A_EXT | VXACE_RGSS3A_EXT) {
            (State::DecryptArchive, PathBuf::from(filename))
        } else if ENCRYPTED_ASSET_EXTS.contains(&ext) {
            (State::DecryptAsset, asset_relative_path(&path, root))
        } else {
            classify_encryption_path(&path, ext, root)?
        };
    let display = root
        .and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(&path)
        .to_path_buf();
    Some(ImportedFile {
        path,
        relative,
        display,
        state,
    })
}

/// Every file under `dir`, recursively. Symlinks are neither followed nor listed.
fn walk_files(dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let read_error = |err: std::io::Error| {
        path_error(tr!("Reading file {} failed: {}"), dir, &err)
    };
    for entry in read_dir(dir).map_err(read_error)? {
        let entry = entry.map_err(read_error)?;
        let file_type = entry.file_type().map_err(read_error)?;
        if file_type.is_dir() {
            walk_files(&entry.path(), files)?;
        } else if file_type.is_file() {
            files.push(entry.path());
        }
    }
    Ok(())
}

pub fn collect_files(paths: &[PathBuf]) -> Result<Vec<ImportedFile>, String> {
    let mut files = Vec::new();
    for path in paths {
        let info = metadata(path).map_err(|err| {
            path_error(tr!("Reading file {} failed: {}"), path, &err)
        })?;
        if info.is_dir() {
            let mut found = Vec::new();
            walk_files(path, &mut found)?;
            for file_path in found {
                if let Some(mut file) = imported_file(file_path, Some(path)) {
                    if paths.len() > 1 {
                        file.display.clone_from(&file.path);
                    }
                    files.push(file);
                }
            }
        } else if info.is_file()
            && let Some(file) = imported_file(path.clone(), None)
        {
            files.push(file);
        }
    }
    Ok(files)
}

pub fn choose_import(files: &[ImportedFile]) -> Option<(State, Option<&Path>)> {
    let mut options = Vec::new();
    for file in files {
        if file.state.is_decrypt_archive() {
            options.push((file.state, Some(file.path.as_path())));
        } else if !options.contains(&(file.state, None)) {
            options.push((file.state, None));
        }
    }
    match options.as_slice() {
        [] => {
            message_default(tr!("No eligible files were found."));
            None
        }
        [option] => Some(*option),
        _ => {
            let mut list = String::new();
            for (index, (state, path)) in options.iter().enumerate() {
                use std::fmt::Write as _;
                let label = match state {
                    State::DecryptArchive => fmt1(
                        tr!("Decrypt archive {}"),
                        &path
                            .expect("archive choice includes a path")
                            .to_string_lossy(),
                    ),
                    State::EncryptArchive => tr!("Pack archive").to_owned(),
                    State::EncryptAsset => tr!("Encrypt assets").to_owned(),
                    State::DecryptAsset => tr!("Decrypt assets").to_owned(),
                    State::None => unreachable!(),
                };
                let _ = writeln!(list, "{}. {label}", index + 1);
            }
            let answer = input_default(
                &fmt1(
                    tr!("Choose an operation by entering its number:\n{}"),
                    &list,
                ),
                "1",
            )?;
            answer
                .trim()
                .parse::<usize>()
                .ok()
                .and_then(|index| index.checked_sub(1))
                .and_then(|index| options.get(index))
                .map_or_else(
                    || {
                        alert_default(tr!("Invalid operation number."));
                        None
                    },
                    |option| Some(*option),
                )
        }
    }
}
