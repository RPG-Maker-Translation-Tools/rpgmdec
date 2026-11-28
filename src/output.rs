use crate::i18n::{fmt1, fmt2, path_error, tr, write_error};
use crate::{
    IndexMapGx, MV_ENGINE_LABEL, MZ_ENGINE_LABEL, VX_ENGINE_LABEL,
    VXACE_ENGINE_LABEL, XP_ENGINE_LABEL,
};
use chrono::{DateTime, Local};
use encoding_rs::Encoding;
use rpgmad_lib::{
    Engine, EntrySource, StreamArchive, VX_RGSS2A_EXT, VXACE_RGSS3A_EXT,
    XP_RGSSAD_EXT, encrypt_to_writer,
};
use rpgmasd::{
    Decrypter as AssetDecrypter, FileType, HEADER_LENGTH, M4A_EXT, OGG_EXT,
    PNG_EXT, RPGM_HEADER, decrypt_in_place,
};
use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    ffi::OsStr,
    fs::{
        File, create_dir, create_dir_all, metadata, remove_dir_all, remove_file,
    },
    io::{self, BufWriter, Read, Seek, Write},
    path::{Component, Path, PathBuf},
};

/// A listed file and its position in the archive index.
pub struct ArchiveFile {
    /// Decoded, with `/` separators.
    pub path: String,
    pub index: usize,
}

/// A file to pack into an archive. Content is read only while writing, so the archive never sits in memory.
pub struct ArchiveSource {
    /// The path as the archive stores it, already in the archive's encoding.
    pub path: Vec<u8>,
    pub file: PathBuf,
    pub size: usize,
}

impl EntrySource for ArchiveSource {
    fn path(&self) -> &[u8] {
        &self.path
    }

    fn size(&self) -> usize {
        self.size
    }

    fn open(&self) -> io::Result<impl Read> {
        File::open(&self.file)
    }
}

/// Whether `path` stays inside whatever directory it is joined to.
pub fn is_contained(path: impl AsRef<Path>) -> bool {
    let path = path.as_ref();
    let bytes = path.as_os_str().as_encoded_bytes();
    // `:` would name an NTFS alternate data stream, or a drive.
    !bytes.is_empty()
        && !bytes.contains(&b':')
        && !bytes.contains(&0)
        && path.components().all(|component| match component {
            Component::Normal(name) => valid_output_component(name),
            _ => false,
        })
}

pub fn valid_output_component(name: &OsStr) -> bool {
    if !cfg!(windows) {
        return true;
    }

    let name = name.to_string_lossy();
    if name.ends_with(['.', ' '])
        || name.contains(['<', '>', '"', '|', '?', '*'])
        || name.bytes().any(|byte| byte < 32)
    {
        return false;
    }

    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end_matches(' ');
    let stem = stem.to_ascii_uppercase();
    if matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return false;
    }

    !stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "0" | "1"
                    | "2"
                    | "3"
                    | "4"
                    | "5"
                    | "6"
                    | "7"
                    | "8"
                    | "9"
                    | "¹"
                    | "²"
                    | "³"
            )
        })
}

/// Why a write failed, kept apart so callers and tests can tell the stages. The message is made only when shown.
#[derive(Debug)]
pub enum WriteError {
    /// The parent directory `path` could not be created.
    CreateDirectory(PathBuf, io::Error),
    /// The file `path` could not be created or written.
    WriteFile(PathBuf, io::Error),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CreateDirectory(parent, err) => f.write_str(&path_error(
                tr!("Creating directory {} failed: {}"),
                parent,
                err,
            )),
            Self::WriteFile(path, err) => f.write_str(&write_error(path, err)),
        }
    }
}

impl From<WriteError> for String {
    fn from(err: WriteError) -> Self {
        err.to_string()
    }
}

/// Output extension and type of an asset encrypted for `engine`. `None` for assets that stay as they are.
pub fn encrypted_asset_kind(
    path: &Path,
    engine: &str,
) -> Option<(&'static str, FileType)> {
    let extension = path.extension()?.to_str()?;
    let file_type = if extension.eq_ignore_ascii_case(PNG_EXT) {
        FileType::Png
    } else if extension.eq_ignore_ascii_case(OGG_EXT) {
        FileType::Ogg
    } else if extension.eq_ignore_ascii_case(M4A_EXT) {
        FileType::M4a
    } else {
        return None;
    };
    let mz = match engine {
        MV_ENGINE_LABEL => false,
        MZ_ENGINE_LABEL => true,
        _ => return None,
    };
    Some((file_type.encrypted_extension(mz), file_type))
}

/// The first output path that was already used by another entry.
pub fn first_duplicate_output(
    mut outputs: impl Iterator<Item = PathBuf>,
) -> Option<PathBuf> {
    let mut seen = HashSet::<PathBuf>::default();
    outputs.find(|output| !seen.insert(duplicate_check_name(output.clone())))
}

pub fn check_duplicate_outputs(
    outputs: impl IntoIterator<Item = PathBuf>,
) -> Result<(), String> {
    if let Some(output) = first_duplicate_output(outputs.into_iter()) {
        return Err(fmt1(
            tr!("Several files would be written to {}."),
            &output.to_string_lossy(),
        ));
    }
    Ok(())
}

/// Windows names ignore case, so duplicates are looked for among lowercased names there.
pub fn duplicate_check_name(output: PathBuf) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(output.to_string_lossy().to_lowercase())
    } else {
        output
    }
}

/// Creates `path` for writing, with its parent directories. The error is ready to show.
pub fn create_with_parents(path: &Path) -> Result<File, WriteError> {
    if let Some(parent) = path.parent()
        && let Err(err) = create_dir_all(parent)
    {
        return Err(WriteError::CreateDirectory(parent.to_path_buf(), err));
    }

    File::create_new(path)
        .map_err(|err| WriteError::WriteFile(path.to_path_buf(), err))
}

/// Writes `data` to `path`, with its parent directories.
#[cfg(test)]
pub fn write_with_parents(path: &Path, data: &[u8]) -> Result<(), WriteError> {
    let mut file = create_with_parents(path)?;
    file.write_all(data)
        .map_err(|err| WriteError::WriteFile(path.to_path_buf(), err))
}

/// Writes the `selected` entries (1-based, as the list shows them) into `decrypted_dir`. The error is ready to show.
pub fn write_archive_entries(
    entries: &[ArchiveFile],
    archive: &mut StreamArchive<impl Read + Seek>,
    selected: &[i32],
    decrypted_dir: &Path,
) -> Result<(), String> {
    for &item in selected {
        let entry = &entries[item as usize - 1];

        // The archive is untrusted: an absolute or `..` path would write outside of `decrypted_dir`.
        if !is_contained(&entry.path) {
            return Err(fmt1(
                tr!("Archive entry {} points outside of the output directory."),
                &entry.path,
            ));
        }
    }

    for &item in selected {
        let entry = &entries[item as usize - 1];
        let path = decrypted_dir.join(&entry.path);
        let mut reader = archive.read_entry(entry.index).map_err(|err| {
            path_error(tr!("Reading file {} failed: {}"), &path, &err)
        })?;
        let mut output = create_with_parents(&path).map_err(String::from)?;
        io::copy(&mut reader, &mut output)
            .map_err(|err| write_error(&path, &err))?;
    }
    Ok(())
}

pub fn checked_asset_output(
    relative: &Path,
    extension: &str,
) -> Result<PathBuf, String> {
    let output = relative.with_extension(extension);
    if !is_contained(&output) {
        return Err(fmt1(
            tr!("Asset output path {} is invalid."),
            &output.to_string_lossy(),
        ));
    }
    Ok(output)
}

// The first two Ogg pages are enough to recover an Ogg asset key.
pub const KEY_PREFIX_BYTES: usize = 2 * (27 + 255 * 256) + HEADER_LENGTH;
pub const M4A_PREFIX_BYTES: usize = 2 * HEADER_LENGTH + 256;

pub fn decrypt_asset_prefix<'a>(
    prefix: &'a mut [u8],
    encrypted_len: u64,
    file_type: FileType,
    key: Option<&AssetDecrypter>,
) -> Result<&'a [u8], rpgmasd::Error> {
    if let Some(key) = key {
        return key.decrypt_in_place_keyed(prefix, file_type);
    }
    if file_type != FileType::M4a {
        return decrypt_in_place(prefix, file_type);
    }

    // The first unencrypted box locates the end of ftyp. Its size can extend
    // past the buffered prefix, so validate against the actual file length.
    if !prefix.starts_with(RPGM_HEADER) {
        return Err(rpgmasd::Error::InvalidHeader);
    }
    let rest = prefix
        .get(2 * HEADER_LENGTH..prefix.len().min(M4A_PREFIX_BYTES))
        .ok_or(rpgmasd::Error::UnexpectedEOF)?;
    let ftyp_size = rest
        .windows(8)
        .step_by(4)
        .enumerate()
        .find_map(|(index, box_header)| {
            let offset = (HEADER_LENGTH + 4 * index) as u32;
            let size = u32::from_be_bytes(box_header[..4].try_into().unwrap());
            (matches!(
                &box_header[4..],
                b"moov" | b"mdat" | b"free" | b"skip" | b"wide" | b"pnot"
            ) && size >= 8
                && u64::from(offset) + u64::from(size) + HEADER_LENGTH as u64
                    <= encrypted_len)
                .then_some(offset)
        })
        .ok_or(rpgmasd::Error::InvalidContent)?;
    let payload = &mut prefix[HEADER_LENGTH..];
    payload[..4].copy_from_slice(&ftyp_size.to_be_bytes());
    payload[4..HEADER_LENGTH].copy_from_slice(b"ftypM4A \0\0\x02\0");
    Ok(payload)
}

pub fn decrypt_asset_to(
    path: &Path,
    file_type: FileType,
    output: &Path,
    key: Option<&AssetDecrypter>,
) -> Result<(), String> {
    let read_error =
        |err| path_error(tr!("Reading file {} failed: {}"), path, &err);
    let mut input = File::open(path).map_err(read_error)?;
    let len = input.metadata().map_err(read_error)?.len();
    let limit = match (file_type, key) {
        (_, Some(_)) => 2 * HEADER_LENGTH,
        (FileType::M4a, None) => M4A_PREFIX_BYTES,
        (FileType::Ogg, None) => KEY_PREFIX_BYTES,
        _ => 2 * HEADER_LENGTH + 13,
    };
    let mut prefix = Vec::with_capacity(
        limit.min(usize::try_from(len).unwrap_or(usize::MAX)),
    );
    (&mut input)
        .take(limit as u64)
        .read_to_end(&mut prefix)
        .map_err(read_error)?;
    let data = decrypt_asset_prefix(&mut prefix, len, file_type, key).map_err(
        |err| path_error(tr!("Decryption of file {} failed: {}"), path, &err),
    )?;

    let mut file = create_with_parents(output)?;
    file.write_all(data)
        .and_then(|()| io::copy(&mut input, &mut file).map(|_| ()))
        .map_err(|err| write_error(output, &err))
}

pub fn encrypt_asset_to(
    path: &Path,
    file_type: FileType,
    decrypter: &AssetDecrypter,
    output: &Path,
) -> Result<(), String> {
    let read_error =
        |err| path_error(tr!("Reading file {} failed: {}"), path, &err);
    let mut input = File::open(path).map_err(read_error)?;
    let mut prefix = Vec::with_capacity(HEADER_LENGTH);
    (&mut input)
        .take(HEADER_LENGTH as u64)
        .read_to_end(&mut prefix)
        .map_err(read_error)?;
    let data = prefix.as_mut_slice();
    decrypter.encrypt_in_place(data, file_type).map_err(|err| {
        path_error(tr!("Encryption of file {} failed: {}"), path, &err)
    })?;

    let mut file = create_with_parents(output)?;
    file.write_all(RPGM_HEADER)
        .and_then(|()| file.write_all(data))
        .and_then(|()| io::copy(&mut input, &mut file).map(|_| ()))
        .map_err(|err| write_error(output, &err))
}

/// Decodes the archive index without reading the contents of its entries.
pub fn index_archive(
    archive: &StreamArchive<impl Read + Seek>,
    encoding: &'static Encoding,
) -> (Vec<ArchiveFile>, usize) {
    let mut files = Vec::with_capacity(archive.entry_count());

    for index in 0..archive.entry_count() {
        if let Some(name) = encoding
            .decode_without_bom_handling_and_without_replacement(
                archive.path(index),
            )
        {
            files.push(ArchiveFile {
                path: name.replace('\\', "/"),
                index,
            });
        }
    }

    let skipped = archive.entry_count() - files.len();
    (files, skipped)
}

/// The name `path` gets inside an archive written in `encoding`. The error is ready to show.
pub fn archive_entry_name(
    path: &Path,
    encoding: &'static Encoding,
) -> Result<Vec<u8>, String> {
    if !is_contained(path)
        || path.as_os_str().as_encoded_bytes().contains(&b'\\')
            && !cfg!(windows)
    {
        return Err(fmt1(
            tr!("Asset output path {} is invalid."),
            &path.to_string_lossy(),
        ));
    }

    // Archives hold the path from the top-level directory down, with backslashes.
    let Some(relative_path) = path.to_str() else {
        return Err(fmt1(
            tr!("{} is not valid Unicode."),
            &path.to_string_lossy(),
        ));
    };

    let relative_path = relative_path.replace('/', "\\");
    let (archive_path, _, unmappable) = encoding.encode(&relative_path);

    if unmappable
        || encoding
            .decode_without_bom_handling_and_without_replacement(&archive_path)
            .as_deref()
            != Some(relative_path.as_str())
    {
        return Err(fmt2(
            tr!(
                "{} can't be represented in {}. Pick another encoding in the \
                 encoding selector."
            ),
            &path.to_string_lossy(),
            encoding.name(),
        ));
    }

    Ok(archive_path.into_owned())
}

/// Writes `sources` into a new archive at `output_path`, removing it again if writing fails. The error is ready to show.
pub fn write_archive(
    output_path: &Path,
    sources: &[ArchiveSource],
    engine: Engine,
) -> Result<(), String> {
    let mut names = HashMap::<&[u8], &Path>::default();
    for source in sources {
        match names.entry(source.path.as_slice()) {
            Entry::Occupied(previous) => {
                return Err(fmt2(
                    tr!("Files {} and {} have the same archive path."),
                    &previous.get().to_string_lossy(),
                    &source.file.to_string_lossy(),
                ));
            }
            Entry::Vacant(entry) => {
                entry.insert(&source.file);
            }
        }
    }

    let mut writer = BufWriter::new(create_with_parents(output_path)?);

    let written = encrypt_to_writer(sources, engine, &mut writer)
        .map_err(|err| err.to_string())
        .and_then(|()| writer.flush().map_err(|err| err.to_string()));

    if let Err(err) = written {
        // A half-written archive must not be left behind looking complete.
        drop(writer);
        let _ = remove_file(output_path);
        return Err(fmt1(tr!("Aborting encryption: {}"), &err));
    }

    Ok(())
}

/// The name of the output directory of a run started at `now`: `archive_ext` (`www` for assets), the mode, then the local date and time.
pub fn output_dir_name(
    archive_ext: &str,
    decrypt: bool,
    now: DateTime<Local>,
) -> String {
    let mode = if decrypt { "decrypted" } else { "encrypted" };
    format!("{archive_ext}-{mode}_{}", now.format("%Y-%m-%d_%H-%M-%S"))
}
/// A sibling staging directory reserves each candidate name until publication.
pub fn publish_output(
    requested: &Path,
    work: impl FnOnce(&Path) -> bool,
) -> Result<Option<PathBuf>, String> {
    let mut names = (0u64..).map(|suffix| {
        let mut name = requested.as_os_str().to_owned();
        if suffix != 0 {
            name.push(format!("_{suffix}"));
        }
        PathBuf::from(name)
    });
    let (output, staging) = loop {
        let output = names.next().unwrap();
        match output.symlink_metadata() {
            Ok(_) => continue,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(write_error(&output, &err)),
        }
        let mut name = output.as_os_str().to_owned();
        name.push(".partial");
        let staging = PathBuf::from(name);
        match create_dir(&staging) {
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {}
            Err(err) => return Err(write_error(&staging, &err)),
            Ok(()) => break (output, staging),
        }
    };

    let result = if work(&staging) {
        let mut candidates = std::iter::once(output).chain(names);
        loop {
            let output = candidates.next().unwrap();
            // std has no rename that refuses to replace, so the name is checked first.
            match output.symlink_metadata() {
                Ok(_) => continue,
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                Err(err) => break Err(write_error(&output, &err)),
            }
            match std::fs::rename(&staging, &output) {
                Ok(()) => return Ok(Some(output)),
                Err(err) => break Err(write_error(&output, &err)),
            }
        }
    } else {
        Ok(None)
    };
    remove_dir_all(&staging).map_err(|err| write_error(&staging, &err))?;
    result
}

/// The selected entries as archive sources, named as they are in the archive.
pub fn selected_archive_sources(
    selected: &[i32],
    file_list_map: &IndexMapGx,
    encoding: &'static Encoding,
) -> Result<Vec<ArchiveSource>, String> {
    selected
        .iter()
        .map(|&item| {
            let (path, asset) =
                file_list_map.get_index(item as usize - 1).unwrap();
            let archive_path = archive_entry_name(&asset.relative, encoding)?;
            let len = metadata(path)
                .map_err(|err| {
                    path_error(tr!("Reading file {} failed: {}"), path, &err)
                })?
                .len();

            Ok(ArchiveSource {
                path: archive_path,
                file: path.clone(),
                size: len as usize,
            })
        })
        .collect()
}

/// The engine and the output extension of an archive written for `engine`.
pub fn archive_target(engine: &str) -> (Engine, &'static str) {
    let engine_kind = match engine {
        VXACE_ENGINE_LABEL => Engine::Vxace,
        _ => Engine::Older,
    };

    let output_ext = match engine {
        XP_ENGINE_LABEL => XP_RGSSAD_EXT,
        VX_ENGINE_LABEL => VX_RGSS2A_EXT,
        VXACE_ENGINE_LABEL => VXACE_RGSS3A_EXT,
        _ => unreachable!(),
    };

    (engine_kind, output_ext)
}

/// Checks a key typed in by the user. The error is ready to show.
pub fn key_from_text(key: &str) -> Result<AssetDecrypter, String> {
    let mut decrypter = AssetDecrypter::new();
    decrypter.set_key_from_str(key).map_err(|err| {
        fmt1(tr!("Parsing key from string failed: {}"), &err.to_string())
    })?;
    Ok(decrypter)
}

pub fn validate_key_source(file_type: FileType) -> Result<(), String> {
    if file_type == FileType::M4a {
        return Err(tr!("An M4A file cannot supply the full encryption key. \
                        Enter the game key or choose an encrypted PNG.")
        .to_owned());
    }
    Ok(())
}

/// The key of the encrypted `file`, of `file_type`. The error is ready to show.
pub fn key_from_file(
    file: &[u8],
    file_type: FileType,
) -> Result<String, String> {
    validate_key_source(file_type)?;
    AssetDecrypter::new()
        .set_key_from_file(file, file_type)
        .map(str::to_owned)
        .map_err(|err| err.to_string())
}

/// The decrypted content of an asset, without its RPG Maker header.
pub fn strip_asset_header(
    mut data: Vec<u8>,
    file_type: FileType,
) -> Result<Vec<u8>, rpgmasd::Error> {
    let len = data.len() as u64;
    decrypt_asset_prefix(&mut data, len, file_type, None)?;
    data.drain(..HEADER_LENGTH);
    Ok(data)
}
