#include "Crypto.hpp"

#include "I18n.hpp"
#include "Utils.hpp"

#include "rpgmard/rpgmard.h"

#ifdef _WIN32
#include <windows.h>
#endif

namespace {
constexpr usize KEY_PREFIX_BYTES = (usize{ 2 } * (27 + (255 * 256))) + RPGMASD_HEADER_LENGTH;

auto assetError(const u32 status) -> string {
    switch (status) {
        case RPGMASD_STATUS_KEY_NOT_SET:
            return translate("No key is set.");
        case RPGMASD_STATUS_INVALID_KEY_LENGTH:
            return translate("The key is not 32 characters long.");
        case RPGMASD_STATUS_INVALID_HEADER:
            return translate("The file doesn't start with the RPG Maker header.");
        case RPGMASD_STATUS_UNEXPECTED_EOF:
            return translate("The file ends unexpectedly.");
        case RPGMASD_STATUS_INVALID_UTF8:
            return translate("The key is not valid UTF-8.");
        case RPGMASD_STATUS_INVALID_KEY:
            return translate("The key is not hexadecimal.");
        case RPGMASD_STATUS_INVALID_FILE_TYPE:
            return translate("Unsupported asset type.");
        case RPGMASD_STATUS_INVALID_CONTENT:
            return translate("The file isn't an asset of its type.");
        case RPGMASD_STATUS_BUFFER_TOO_SMALL:
            return translate("An output buffer is too small.");
        default:
            return translated("Asset library error {}.", { std::to_string(status) });
    }
}

auto rpgHeader() -> const array<u8, RPGMASD_HEADER_LENGTH>& {
    static const auto header = [] -> array<u8, RPGMASD_HEADER_LENGTH> {
        array<u8, RPGMASD_HEADER_LENGTH> out{};
        std::ignore = rpgmasd_header(out.data());
        return out;
    }();
    return header;
}

auto decryptInPlace(const span<u8> data, const RpgFileType type, const AssetKey* const key) -> Result<void> {
    const u32 kind = static_cast<u32>(type);
    const RpgmasdStatus status = key == nullptr
                                     ? rpgmasd_decrypt_asset_in_place(data.data(), data.size(), kind)
                                     : rpgmasd_decrypter_decrypt_in_place(key->decrypter(), data.data(), data.size());

    if (status != RPGMASD_STATUS_OK) {
        return Err(assetError(status));
    }

    return {};
}

constexpr array ENCRYPTED_ASSET_EXTS = { "rpgmvp"sv, "rpgmvo"sv, "rpgmvm"sv, "png_"sv, "ogg_"sv, "m4a_"sv };
constexpr array DECRYPTED_ASSET_EXTS = { "png"sv, "ogg"sv, "m4a"sv };
constexpr array EXTRA_ASSET_EXTS = { "ttf"sv, "otf"sv, "rxdata"sv, "rvdata"sv, "rvdata2"sv };
constexpr array ARCHIVE_EXTS = { "rgssad"sv, "rgss2a"sv, "rgss3a"sv };
constexpr array ARCHIVE_DIRS = { "Audio"sv, "Graphics"sv, "Data"sv, "Fonts"sv };
}  // namespace

auto isContained(const fs::path& path) -> bool {
#ifdef _WIN32
    try {
        const std::u8string text = path.generic_u8string();
        return rpgmard_entry_path_is_safe(reinterpret_cast<const u8*>(text.data()), text.size());
    } catch (const fs::filesystem_error&) {
        return false;
    }
#else
    const string text = path.generic_string();
    return rpgmard_entry_path_is_safe(reinterpret_cast<const u8*>(text.data()), text.size());
#endif
}

auto duplicateOutputKey(const fs::path& output) -> fs::path::string_type {
    fs::path::string_type name = output.lexically_normal().native();
#ifdef _WIN32
    CharLowerBuffW(name.data(), static_cast<DWORD>(name.size()));
#endif
    return name;
}

auto encryptedFileType(const string_view extension) -> optional<RpgFileType> {
    if (extension == "rpgmvp" || extension == "png_") {
        return RpgFileType::Png;
    }

    if (extension == "rpgmvo" || extension == "ogg_") {
        return RpgFileType::Ogg;
    }

    if (extension == "rpgmvm" || extension == "m4a_") {
        return RpgFileType::M4a;
    }

    return nullopt;
}

auto decryptedExtension(const RpgFileType type) -> string_view {
    return DECRYPTED_ASSET_EXTS[static_cast<usize>(type)];
}

auto encryptedAssetKind(const fs::path& path, const bool isMZ) -> optional<AssetKind> {
    const auto found = ranges::find(DECRYPTED_ASSET_EXTS, lowerExtension(path));  // NOLINT(*-qualified-auto)

    if (found == DECRYPTED_ASSET_EXTS.end()) {
        return nullopt;
    }

    const auto index = static_cast<usize>(found - DECRYPTED_ASSET_EXTS.begin());
    return AssetKind{ .extension = ENCRYPTED_ASSET_EXTS[index + (isMZ ? DECRYPTED_ASSET_EXTS.size() : 0)],
                      .type = static_cast<RpgFileType>(index) };
}

namespace {
constexpr usize STREAM_BUFFER_BYTES = usize{ 64 } * 1024;
constexpr usize INITIAL_PATH_WORKSPACE = usize{ 64 } * 1024;
constexpr usize INITIAL_RECORD_WORKSPACE = 1024;
constexpr usize MAX_RECORD_WORKSPACE = 1048576;

struct StreamReaderState {
    FILE* file = nullptr;
    string error;
};

auto readFromFile(void* const context, u8* const buffer, const usize length) -> usize {
    auto* const state = static_cast<StreamReaderState*>(context);
    const auto got = readChunk(state->file, { buffer, length });

    if (!got) {
        state->error = got.error();
        return SIZE_MAX;
    }

    return *got;
}

template <typename Sink>
auto streamPayload(const RpgmardReader reader, Sink&& sink) -> bool {
    array<u8, STREAM_BUFFER_BYTES> buffer{};

    for (;;) {
        const usize got = reader.read(reader.context, buffer.data(), buffer.size());

        if (got == SIZE_MAX) {
            return false;
        }

        if (got == 0) {
            return true;
        }

        if (!sink(span<const u8>{ buffer.data(), got })) {
            return false;
        }
    }
}

template <typename OnEntry>
auto streamArchive(const fs::path& path, const span<u8> paths, const span<RpgmardRecord> records, OnEntry&& onEntry)
    -> Result<RpgmardStatus> {
    auto file = openFile(path);

    if (!file) {
        return Err(pathError("Reading file {} failed: {}", path, file.error()));
    }

    StreamReaderState readerState{ .file = file->get() };

    struct Context {
        OnEntry* onEntry;
        string error;
        bool done = false;
    } ctx{ .onEntry = &onEntry };

    const auto visit = [](void* const rawCtx,
                          const u8* const entryPath,
                          const size_t pathLen,
                          const u32 size,
                          const RpgmardReader payload) -> bool {
        auto* const state = static_cast<Context*>(rawCtx);
        return (*state->onEntry)(span<const u8>{ entryPath, pathLen }, size, payload, state->error, state->done);
    };

    const RpgmardStatus status = rpgmard_decrypt_stream(
        RpgmardReader{ .context = &readerState, .read = readFromFile },
        paths.data(),
        paths.size(),
        records.data(),
        records.size(),
        &ctx,
        visit
    );

    if (ctx.done && ctx.error.empty() && status == RPGMARD_STATUS_IO_ERROR) {
        return RPGMARD_STATUS_OK;
    }

    if (!ctx.error.empty()) {
        return Err(ctx.error);
    }

    if (!readerState.error.empty()) {
        return Err(pathError("Reading file {} failed: {}", path, readerState.error));
    }

    return status;
}

template <typename OnEntry>
auto streamOpenedArchive(const RawArchive* const archive, OnEntry&& onEntry) -> Result<void> {
    vector<u8> paths(max<usize>(archive->pathBytes.size(), 1));
    vector<RpgmardRecord> records(max<usize>(archive->entries.size(), 1));
    const auto status = streamArchive(archive->file, paths, records, std::forward<OnEntry>(onEntry));

    if (!status) {
        return Err(status.error());
    }

    if (*status != RPGMARD_STATUS_OK) {
        return Err(pathError("Decrypting file {} failed: {}", archive->file, rpgmard_status_message(*status)));
    }

    return {};
}
}  // namespace

auto openArchiveFile(const fs::path& path) -> Result<ArchivePtr> {
    ArchivePtr archive = make_unique<RawArchive>();
    archive->file = path;

    vector<u8> paths(INITIAL_PATH_WORKSPACE);
    vector<RpgmardRecord> records(INITIAL_RECORD_WORKSPACE);

    for (;;) {
        archive->pathBytes.clear();
        archive->entries.clear();

        const auto status = streamArchive(
            path,
            paths,
            records,
            [&](const span<const u8> entryPath, const u32 size, const RpgmardReader, string&, bool&) -> bool {
            const usize offset = archive->pathBytes.size();
            archive->pathBytes.insert(archive->pathBytes.end(), entryPath.begin(), entryPath.end());
            archive->entries.push_back({ .pathOffset = offset, .pathLength = entryPath.size(), .dataLength = size });
            return true;
        }
        );

        if (!status) {
            return Err(status.error());
        }

        if (*status == RPGMARD_STATUS_OK) {
            return archive;
        }

        if (*status != RPGMARD_STATUS_WORKSPACE_TOO_SMALL) {
            return Err(pathError("Decrypting file {} failed: {}", path, rpgmard_status_message(*status)));
        }

        if (records.size() >= MAX_RECORD_WORKSPACE && paths.size() >= usize{ 256 } * 1024 * 1024) {
            return Err(pathError("Decrypting file {} failed: {}", path, rpgmard_status_message(*status)));
        }

        paths.resize(min(paths.size() * 2, usize{ 256 } * 1024 * 1024));
        records.resize(min(records.size() * 2, MAX_RECORD_WORKSPACE));
    }
}

auto indexArchive(const RawArchive* const archive, const TextEncoding encoding) -> ArchiveIndex {
    const usize count = archive->entries.size();
    vector<ArchiveFile> files;
    files.reserve(count);

    // One converter for the whole archive. If it can't be opened, every name is skipped.
    auto decoder = Converter::open(encodings()[static_cast<usize>(encoding)].converter, "UTF-8");

    for (usize index = 0; decoder && index < count; index++) {
        if (auto name = decoder->convert(archive->path(index))) {
            ranges::replace(*name, '\\', '/');
            files.push_back({ .path = std::move(*name), .index = index });
        }
    }

    const usize skipped = count - files.size();
    return { .files = std::move(files), .skipped = skipped };
}

auto writeArchiveEntries(
    const RawArchive* const archive,
    const span<const ArchiveFile> entries,
    const fs::path& directory
) -> Result<void> {
    // The archive is untrusted: an absolute or `..` path would write outside of `directory`.
    for (const ArchiveFile& entry : entries) {
        if (!isContained(pathFromUtf8(entry.path))) {
            return Err(translated("Archive entry {} points outside of the output directory.", { entry.path }));
        }
    }

    if (entries.empty()) {
        return {};
    }

    vector<const ArchiveFile*> wanted(archive->entries.size(), nullptr);

    for (const ArchiveFile& entry : entries) {
        wanted[entry.index] = &entry;
    }

    usize currentIndex = 0;
    usize remaining = entries.size();

    return streamOpenedArchive(
        archive,
        [&](const span<const u8>, const u32, const RpgmardReader payload, string& error, bool& done) -> bool {
        const usize index = currentIndex++;

        if (index >= wanted.size() || wanted[index] == nullptr) {
            return true;
        }

        const fs::path path = directory / pathFromUtf8(wanted[index]->path);
        auto file = createWithParents(path);

        if (!file) {
            error = file.error();
            return false;
        }

        string writeErr;
        const bool ok = streamPayload(payload, [&](const span<const u8> chunk) -> bool {
            if (const auto written = writeChunk(file->get(), chunk); !written) {
                writeErr = written.error();
                return false;
            }
            return true;
        });

        const auto closed = closeFile(std::move(*file));

        if (!ok) {
            if (!writeErr.empty()) {
                error = pathError("Writing file {} failed: {}", path, writeErr);
            }
            return false;
        }

        if (!closed) {
            error = pathError("Writing file {} failed: {}", path, closed.error());
            return false;
        }

        if (--remaining == 0) {
            done = true;
            return false;
        }

        return true;
    }
    );
}

auto readArchiveEntry(const RawArchive* const archive, const usize index) -> Result<vector<u8>> {
    vector<u8> data;
    data.reserve(archive->entries[index].dataLength);
    usize currentIndex = 0;

    const auto streamed = streamOpenedArchive(
        archive,
        [&](const span<const u8>, const u32, const RpgmardReader payload, string& /* error */, bool& done) -> bool {
        if (currentIndex++ != index) {
            return true;
        }

        if (!streamPayload(payload, [&](const span<const u8> chunk) -> bool {
            data.insert(data.end(), chunk.begin(), chunk.end());
            return true;
        })) {
            return false;
        }

        done = true;
        return false;
    }
    );

    if (!streamed) {
        return Err(streamed.error());
    }

    return data;
}

auto checkedAssetOutput(const fs::path& relative, const string_view extension) -> Result<fs::path> {
    fs::path output = relative;
    output.replace_extension(fs::path{ extension });

    if (!isContained(output)) {
        return Err(translated("Asset output path {} is invalid.", { pathToUtf8(output) }));
    }

    return output;
}

namespace {
auto decryptPrefixLimit(const RpgFileType type, const AssetKey* const key) -> usize {
    if (key != nullptr || type == RpgFileType::Png) {
        return 2ULL * RPGMASD_HEADER_LENGTH;
    }

    return KEY_PREFIX_BYTES;
}

auto copyRemaining(FILE* const input, const fs::path& inputPath, FilePtr output, const fs::path& outputPath)
    -> Result<void> {
    array<u8, STREAM_BUFFER_BYTES> buffer{};

    for (;;) {
        const auto got = readChunk(input, buffer);

        if (!got) {
            return Err(pathError("Reading file {} failed: {}", inputPath, got.error()));
        }

        if (*got == 0) {
            break;
        }

        if (const auto written = writeChunk(output.get(), span<const u8>{ buffer.data(), *got }); !written) {
            return Err(pathError("Writing file {} failed: {}", outputPath, written.error()));
        }
    }

    return closeFile(std::move(output)).transform_error([&](const string& reason) {
        return pathError("Writing file {} failed: {}", outputPath, reason);
    });
}
}  // namespace

auto decryptAssetTo(const fs::path& path, const RpgFileType type, const fs::path& output, const AssetKey* const key)
    -> Result<void> {
    error_code sizeError;
    const u64 totalSize = fs::file_size(path, sizeError);

    if (sizeError) {
        return Err(pathError("Reading file {} failed: {}", path, sizeError.message()));
    }

    auto input = openFile(path);

    if (!input) {
        return Err(pathError("Reading file {} failed: {}", path, input.error()));
    }

    vector<u8> prefix(static_cast<usize>(min<u64>(totalSize, decryptPrefixLimit(type, key))));
    const auto got = readChunk(input->get(), prefix);

    if (!got) {
        return Err(pathError("Reading file {} failed: {}", path, got.error()));
    }

    prefix.resize(*got);

    if (const auto decrypted = decryptInPlace(prefix, type, key); !decrypted) {
        return Err(pathError("Decryption of file {} failed: {}", path, decrypted.error()));
    }

    auto outFile = createWithParents(output);

    if (!outFile) {
        return Err(outFile.error());
    }

    if (const auto written = writeChunk(outFile->get(), span{ prefix }.subspan(RPGMASD_HEADER_LENGTH)); !written) {
        return Err(pathError("Writing file {} failed: {}", output, written.error()));
    }

    return copyRemaining(input->get(), path, std::move(*outFile), output);
}

auto encryptAssetTo(const fs::path& path, const AssetKey* const key, const fs::path& output) -> Result<void> {
    if (key == nullptr) {
        return Err(translate("No encryption key entered."));
    }

    auto input = openFile(path);

    if (!input) {
        return Err(pathError("Reading file {} failed: {}", path, input.error()));
    }

    array<u8, RPGMASD_HEADER_LENGTH> prefix{};
    const auto got = readChunk(input->get(), prefix);

    if (!got) {
        return Err(pathError("Reading file {} failed: {}", path, got.error()));
    }

    const RpgmasdStatus status = rpgmasd_decrypter_encrypt_in_place(key->decrypter(), prefix.data(), *got);

    if (status != RPGMASD_STATUS_OK) {
        return Err(pathError("Encryption of file {} failed: {}", path, assetError(status)));
    }

    auto outFile = createWithParents(output);

    if (!outFile) {
        return Err(outFile.error());
    }

    if (const auto written = writeChunk(outFile->get(), rpgHeader()); !written) {
        return Err(pathError("Writing file {} failed: {}", output, written.error()));
    }

    if (const auto written = writeChunk(outFile->get(), span<const u8>{ prefix.data(), *got }); !written) {
        return Err(pathError("Writing file {} failed: {}", output, written.error()));
    }

    return copyRemaining(input->get(), path, std::move(*outFile), output);
}

auto stripAssetHeader(vector<u8>& data, const RpgFileType type) -> Result<void> {
    if (const auto decrypted = decryptInPlace(data, type, nullptr); !decrypted) {
        return Err(decrypted.error());
    }

    data.erase(data.begin(), data.begin() + RPGMASD_HEADER_LENGTH);
    return {};
}

namespace {
/// archiveEntryName with converters the caller has opened, so that a run of entries shares them.
auto entryName(const fs::path& path, Converter& encoder, Converter& decoder, const string_view encodingName)
    -> Result<string> {
    string text;

#ifdef _WIN32
    try {
        const std::u8string u8 = path.generic_u8string();
        text.assign(reinterpret_cast<const char*>(u8.data()), u8.size());
    } catch (const fs::filesystem_error&) {
        return Err(translated("Asset output path {} is invalid.", { pathToUtf8(path) }));
    }
#else
    string raw = path.generic_string();

    if (isValidUtf8(raw)) {
        text = std::move(raw);
    } else {
        auto decoded = decoder.convert({ reinterpret_cast<const u8*>(raw.data()), raw.size() });

        if (!decoded) {
            return Err(translated(
                "{} can't be represented in {}. Pick another encoding in the encoding selector.",
                { pathToUtf8(path), encodingName }
            ));
        }

        text = std::move(*decoded);
    }
#endif

    if (!isContained(path) || text.contains('\\')) {
        return Err(translated("Asset output path {} is invalid.", { text }));
    }

    ranges::replace(text, '/', '\\');
    auto encoded = encodeText(text, encoder, decoder);

    if (!encoded) {
        return Err(translated(
            "{} can't be represented in {}. Pick another encoding in the encoding selector.",
            { text, encodingName }
        ));
    }

    return encoded;
}

/// UTF-8 to `encoding` and back, which is what archive names need.
auto entryConverters(const TextEncoding encoding) -> Result<pair<Converter, Converter>> {
    const string_view converter = encodings()[static_cast<usize>(encoding)].converter;
    auto encoder = Converter::open("UTF-8", converter);

    if (!encoder) {
        return Err(encoder.error());
    }

    auto decoder = Converter::open(converter, "UTF-8");

    if (!decoder) {
        return Err(decoder.error());
    }

    return pair<Converter, Converter>{ std::move(*encoder), std::move(*decoder) };
}
}  // namespace

auto archiveSources(const span<const ArchiveInput> inputs, const TextEncoding encoding, const string_view encodingName)
    -> Result<vector<ArchiveSource>> {
    auto converters = entryConverters(encoding);

    if (!converters) {
        return Err(converters.error());
    }

    vector<ArchiveSource> sources;
    sources.reserve(inputs.size());

    for (const ArchiveInput& input : inputs) {
        auto name = entryName(input.relative, converters->first, converters->second, encodingName);

        if (!name) {
            return Err(name.error());
        }

        sources.push_back({ .name = std::move(*name), .file = input.file });
    }

    return sources;
}

auto archiveTarget(const usize engine) -> ArchiveTarget {
    return { .extension = ARCHIVE_EXTS[engine], .vxace = engine == 2 };
}

auto writeArchive(const fs::path& output, const span<const ArchiveSource> sources, const bool vxace) -> Result<void> {
    std::unordered_map<string_view, const fs::path*> names;
    names.reserve(sources.size());

    for (const ArchiveSource& source : sources) {
        const auto [previous, inserted] = names.try_emplace(source.name, &source.file);

        if (!inserted) {
            return Err(translated(
                "Files {} and {} have the same archive path.",
                { pathToUtf8(*previous->second), pathToUtf8(source.file) }
            ));
        }
    }

    struct SourceReader {
        const fs::path* path = nullptr;
        FilePtr file;
        string error;
    };

    vector<SourceReader> readers(sources.size());
    vector<RpgmardStreamEntry> raw;
    raw.reserve(sources.size());

    const auto readEntry = [](void* const context, u8* const buffer, const usize length) -> usize {
        auto* const state = static_cast<SourceReader*>(context);

        if (!state->file) {
            auto opened = openFile(*state->path);

            if (!opened) {
                state->error = opened.error();
                return SIZE_MAX;
            }

            state->file = std::move(*opened);
        }

        const auto got = readChunk(state->file.get(), { buffer, length });

        if (!got) {
            state->error = got.error();
            state->file.reset();
            return SIZE_MAX;
        }

        if (*got == 0) {
            state->file.reset();
        }

        return *got;
    };

    for (usize index = 0; index < sources.size(); index++) {
        error_code sizeError;
        const u64 size = fs::file_size(sources[index].file, sizeError);

        if (sizeError) {
            return Err(pathError("Reading file {} failed: {}", sources[index].file, sizeError.message()));
        }

        if (size > UINT32_MAX) {
            return Err(
                pathError("Writing file {} failed: {}", output, "The archive is too large or has too many entries.")
            );
        }

        readers[index].path = &sources[index].file;
        raw.push_back(
            { .path = bytesOf(sources[index].name),
              .path_len = sources[index].name.size(),
              .size = static_cast<u32>(size),
              .reader = { .context = &readers[index], .read = readEntry } }
        );
    }

    auto file = createWithParents(output);

    if (!file) {
        return Err(file.error());
    }

    struct WriterState {
        FILE* file = nullptr;
        string error;
    } writerState{ .file = file->get() };

    const auto writeChunkCb = [](void* const context, const u8* const buffer, const usize length) -> usize {
        auto* const state = static_cast<WriterState*>(context);

        if (const auto written = writeChunk(state->file, { buffer, length }); !written) {
            state->error = written.error();
            return SIZE_MAX;
        }

        return length;
    };

    const u32 engine = vxace ? RPGMARD_ENGINE_VXACE : RPGMARD_ENGINE_OLDER;
    const RpgmardStatus status = rpgmard_encrypt_stream(
        raw.data(),
        raw.size(),
        engine,
        RpgmardWriter{ .context = &writerState, .write = writeChunkCb }
    );

    if (status == RPGMARD_STATUS_OK) {
        if (const auto closed = closeFile(std::move(*file)); !closed) {
            error_code error;
            fs::remove(output, error);
            return Err(pathError("Writing file {} failed: {}", output, closed.error()));
        }
        return {};
    }

    // Closed before removal: an open file can't be removed on Windows.
    file->reset();
    error_code error;
    fs::remove(output, error);

    for (const SourceReader& reader : readers) {
        if (!reader.error.empty()) {
            return Err(pathError("Reading file {} failed: {}", *reader.path, reader.error));
        }
    }

    if (!writerState.error.empty()) {
        return Err(pathError("Writing file {} failed: {}", output, writerState.error));
    }

    return Err(pathError("Writing file {} failed: {}", output, rpgmard_status_message(status)));
}

auto keyFromText(const string_view text) -> Result<KeyPtr> {
    if (text.contains('\0')) {
        return Err(translated("Parsing key from string failed: {}", { assetError(RPGMASD_STATUS_INVALID_KEY) }));
    }

    const string key{ text };
    KeyPtr result = make_unique<AssetKey>();
    std::ignore = rpgmasd_decrypter_init(result->decrypter());
    const RpgmasdStatus status = rpgmasd_decrypter_set_key_from_str(result->decrypter(), key.c_str());

    if (status != RPGMASD_STATUS_OK) {
        return Err(translated("Parsing key from string failed: {}", { assetError(status) }));
    }

    return result;
}

auto keyFromFile(const fs::path& path) -> Result<KeyPtr> {
    const auto type = encryptedFileType(lowerExtension(path));

    if (!type) {
        return Err(translate("File extension is not one of the supported RPG Maker encrypted asset extensions."));
    }

    if (*type == RpgFileType::M4a) {
        return Err(translate(
            "An M4A file cannot supply the full encryption key. Enter the game key or choose an encrypted PNG."
        ));
    }

    const auto data = readFile(path, KEY_PREFIX_BYTES);

    if (!data) {
        return Err(data.error());
    }

    KeyPtr key = make_unique<AssetKey>();
    std::ignore = rpgmasd_decrypter_init(key->decrypter());
    array<char, RPGMASD_KEY_BUFFER_LENGTH> ignored{};
    const RpgmasdStatus status = rpgmasd_decrypter_set_key_from_content(
        key->decrypter(),
        data->data(),
        data->size(),
        static_cast<u32>(*type),
        ignored.data(),
        ignored.size()
    );

    if (status != RPGMASD_STATUS_OK) {
        return Err(assetError(status));
    }

    return key;
}

auto outputDirName(const string_view archiveExtension, const bool decrypt) -> string {
    const time_t now = time(nullptr);
    tm local{};
#ifdef _WIN32
    localtime_s(&local, &now);
#else
    localtime_r(&now, &local);
#endif
    array<char, 32> stamp{};
    strftime(stamp.data(), stamp.size(), "%Y-%m-%d_%H-%M-%S", &local);
    return string{ archiveExtension } + (decrypt ? "-decrypted_" : "-encrypted_") + stamp.data();
}

namespace {
auto stripPrefix(const fs::path& path, const fs::path& root) -> optional<fs::path> {
    auto part = path.begin();

    for (const fs::path& expected : root) {
        if (expected.empty()) {
            continue;
        }

        if (part == path.end() || *part != expected) {
            return nullopt;
        }

        ++part;
    }

    fs::path rest;

    for (; part != path.end(); part++) {
        rest /= *part;
    }

    return rest;
}

auto archiveRelativePath(const fs::path& path, const optional<fs::path>& root) -> optional<fs::path> {
    if (!root) {
        return nullopt;
    }

    const auto suffix = stripPrefix(path, *root);

    if (!suffix || suffix->empty()) {
        return nullopt;
    }

    fs::path cleanRoot = *root;

    while (!cleanRoot.empty() && !cleanRoot.has_filename()) {
        cleanRoot = cleanRoot.parent_path();
    }

    const fs::path rootName = cleanRoot.filename();

    if (ranges::contains(ARCHIVE_DIRS, rootName.generic_string())) {
        return rootName / *suffix;
    }

    if (ranges::contains(ARCHIVE_DIRS, suffix->begin()->generic_string())) {
        return *suffix;
    }

    return nullopt;
}

auto assetRelativePath(const fs::path& path, const optional<fs::path>& root) -> fs::path {
    if (root) {
        if (auto suffix = stripPrefix(path, *root); suffix && !suffix->empty()) {
            return *suffix;
        }
    }

    return path.filename();
}

auto hexDigit(const char chr) -> i32 {
    if (chr >= '0' && chr <= '9') {
        return chr - '0';
    }

    const char lower = static_cast<char>(chr | 0x20);  // ASCII letters differ from their capitals by this bit.
    return lower >= 'a' && lower <= 'f' ? lower - 'a' + 10 : -1;
}
}  // namespace

auto decodeDropPath(const string_view line) -> optional<fs::path> {
    if (line.empty()) {
        return nullopt;
    }

    const usize separator = line.find("://");

    if (separator == string_view::npos) {
        return pathFromOsBytes(line);
    }

    const auto equalsIgnoringCase = [](const string_view text, const string_view lower) -> bool {
        return ranges::equal(text, lower, {}, [](const char chr) -> char {
            return chr >= 'A' && chr <= 'Z' ? static_cast<char>(chr + ('a' - 'A')) : chr;
        });
    };

    if (!equalsIgnoringCase(line.substr(0, separator), "file")) {
        return nullopt;
    }

    const string_view address = line.substr(separator + 3);
    const usize slash = address.find('/');

    if (slash == string_view::npos) {
        return nullopt;
    }

    if (const string_view host = address.substr(0, slash); !host.empty() && !equalsIgnoringCase(host, "localhost")) {
        return nullopt;
    }

    const string_view path = address.substr(slash);
    string decoded;
    decoded.reserve(path.size());

    for (usize index = 0; index < path.size(); index++) {
        char byte = path[index];

        if (byte == '%') {
            if (path.size() - index < 3) {
                return nullopt;
            }

            const i32 high = hexDigit(path[index + 1]);
            const i32 low = hexDigit(path[index + 2]);

            if (high < 0 || low < 0) {
                return nullopt;
            }

            byte = static_cast<char>((high << 4) | low);
            index += 2;
        }

        if (byte == '\0') {
            return nullopt;
        }

        decoded.push_back(byte);
    }

#ifdef _WIN32
    if (!decoded.empty() && MultiByteToWideChar(
                                CP_UTF8,
                                MB_ERR_INVALID_CHARS,
                                decoded.data(),
                                static_cast<i32>(decoded.size()),
                                nullptr,
                                0
                            ) == 0) {
        return nullopt;
    }

    if (decoded.size() > 2 && decoded[2] == ':') {
        decoded.erase(0, 1);
    }
#endif

    return pathFromOsBytes(decoded);
}

auto droppedPaths(const string_view text) -> optional<vector<fs::path>> {
    vector<fs::path> paths;

    for (usize start = 0; start < text.size();) {
        const usize end = min(text.find('\n', start), text.size());
        string_view line = text.substr(start, end - start);

        if (line.ends_with('\r')) {
            line.remove_suffix(1);
        }

        auto path = decodeDropPath(line);

        if (!path) {
            return nullopt;
        }

        paths.push_back(std::move(*path));
        start = end + 1;
    }

    if (paths.empty()) {
        return nullopt;
    }

    return paths;
}

auto importedFile(const fs::path& path, const optional<fs::path>& root, const State state) -> optional<ImportedFile> {
    const string extension = lowerExtension(path);

    if (extension.empty()) {
        return nullopt;
    }

    fs::path relative;

    switch (state) {
        case State::DecryptArchive:
            if (!ranges::contains(ARCHIVE_EXTS, extension)) {
                return nullopt;
            }

            relative = path.filename();
            break;

        case State::DecryptAsset:
            if (!ranges::contains(ENCRYPTED_ASSET_EXTS, extension)) {
                return nullopt;
            }

            relative = assetRelativePath(path, root);
            break;

        case State::EncryptAsset:
            if (!ranges::contains(DECRYPTED_ASSET_EXTS, extension)) {
                return nullopt;
            }

            relative = assetRelativePath(path, root);
            break;

        case State::EncryptArchive: {
            if (!ranges::contains(DECRYPTED_ASSET_EXTS, extension) && !ranges::contains(EXTRA_ASSET_EXTS, extension)) {
                return nullopt;
            }

            auto archivePath = archiveRelativePath(path, root);

            if (!archivePath) {
                return nullopt;
            }

            relative = std::move(*archivePath);
            break;
        }
    }

    fs::path display = path;

    if (root) {
        if (auto suffix = stripPrefix(path, *root)) {
            display = std::move(*suffix);
        }
    }

    return ImportedFile{ .path = path, .relative = std::move(relative), .display = std::move(display) };
}

auto collectFiles(const span<const fs::path> paths, const State state) -> Result<vector<ImportedFile>> {
    vector<ImportedFile> files;

    for (const fs::path& path : paths) {
        error_code error;
        const fs::file_status status = fs::status(path, error);

        if (error) {
            return Err(pathError("Reading file {} failed: {}", path, error.message()));
        }

        if (fs::is_directory(status)) {
            vector<fs::path> found;

            if (const auto walked = walkFiles(path, found); !walked) {
                return Err(walked.error());
            }

            for (const fs::path& filePath : found) {
                if (auto file = importedFile(filePath, path, state)) {
                    if (paths.size() > 1) {
                        file->display = file->path;
                    }

                    files.push_back(std::move(*file));
                }
            }
        } else if (fs::is_regular_file(status)) {
            if (auto file = importedFile(path, nullopt, state)) {
                files.push_back(std::move(*file));
            }
        }
    }

    return files;
}
