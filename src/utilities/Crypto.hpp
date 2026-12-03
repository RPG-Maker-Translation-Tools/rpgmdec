#pragma once

#include "I18n.hpp"
#include "Utils.hpp"

#include "rpgmasd/rpgmasd.h"

enum class State : u8 {
    DecryptArchive,
    EncryptArchive,
    DecryptAsset,
    EncryptAsset
};

[[nodiscard]] constexpr auto isDecrypt(const State state) -> bool {
    return state == State::DecryptAsset || state == State::DecryptArchive;
}

enum class RpgFileType : u8 {
    Png = RPGMASD_FILE_TYPE_PNG,
    Ogg = RPGMASD_FILE_TYPE_OGG,
    M4a = RPGMASD_FILE_TYPE_M4A,
};

class AssetKey {
   public:
    AssetKey() = default;
    AssetKey(const AssetKey&) = delete;
    auto operator=(const AssetKey&) -> AssetKey& = delete;

    [[nodiscard]] auto decrypter() -> RpgmasdDecrypter* { return reinterpret_cast<RpgmasdDecrypter*>(storage.data()); }

    [[nodiscard]] auto decrypter() const -> const RpgmasdDecrypter* {
        return reinterpret_cast<const RpgmasdDecrypter*>(storage.data());
    }

   private:
    static_assert(RPGMASD_DECRYPTER_ALIGN == 1, "The storage below is only aligned to a byte.");
    array<u8, RPGMASD_DECRYPTER_SIZE> storage{};
};

using KeyPtr = unique_ptr<AssetKey>;

struct RawArchive {
    struct Entry {
        usize pathOffset;
        usize pathLength;
        u32 dataLength;
    };

    fs::path file;
    vector<u8> pathBytes;
    vector<Entry> entries;

    [[nodiscard]] auto path(const usize index) const -> span<const u8> {
        const Entry& entry = entries[index];
        return { pathBytes.data() + entry.pathOffset, entry.pathLength };
    }
};

using ArchivePtr = unique_ptr<RawArchive>;

[[nodiscard]] inline auto bytesOf(const string_view text) -> const u8* {
    return reinterpret_cast<const u8*>(text.data());
}

struct ArchiveFile {
    string path;
    usize index;
};

struct ArchiveIndex {
    vector<ArchiveFile> files;
    usize skipped;
};

struct ArchiveSource {
    string name;
    fs::path file;
};

struct ArchiveInput {
    fs::path file;
    fs::path relative;
};

struct ArchiveTarget {
    string_view extension;
    /// Only VX Ace has a format of its own.
    bool vxace;
};

struct AssetKind {
    string_view extension;
    RpgFileType type;
};

[[nodiscard]] auto isContained(const fs::path& path) -> bool;

[[nodiscard]] auto duplicateOutputKey(const fs::path& output) -> fs::path::string_type;

template <ranges::input_range Range, typename Proj = std::identity>
[[nodiscard]] auto checkDuplicateOutputs(const Range& outputs, Proj proj = {}) -> Result<void> {
    unordered_set<fs::path::string_type> seen;

    if constexpr (ranges::sized_range<Range>) {
        seen.reserve(ranges::size(outputs));
    }

    for (const auto& item : outputs) {
        const fs::path output{ std::invoke(proj, item) };

        if (!seen.insert(duplicateOutputKey(output)).second) {
            return Err(translated("Several files would be written to {}.", { pathToUtf8(output) }));
        }
    }

    return {};
}

[[nodiscard]] auto encryptedFileType(string_view extension) -> optional<RpgFileType>;
[[nodiscard]] auto decryptedExtension(RpgFileType type) -> string_view;
[[nodiscard]] auto encryptedAssetKind(const fs::path& path, bool isMZ) -> optional<AssetKind>;

[[nodiscard]] auto openArchiveFile(const fs::path& path) -> Result<ArchivePtr>;

[[nodiscard]] auto indexArchive(const RawArchive* archive, TextEncoding encoding) -> ArchiveIndex;

[[nodiscard]] auto
writeArchiveEntries(const RawArchive* archive, span<const ArchiveFile> entries, const fs::path& directory)
    -> Result<void>;

[[nodiscard]] auto readArchiveEntry(const RawArchive* archive, usize index) -> Result<vector<u8>>;

[[nodiscard]] auto checkedAssetOutput(const fs::path& relative, string_view extension) -> Result<fs::path>;

[[nodiscard]] auto decryptAssetTo(const fs::path& path, RpgFileType type, const fs::path& output, const AssetKey* key)
    -> Result<void>;

[[nodiscard]] auto encryptAssetTo(const fs::path& path, const AssetKey* key, const fs::path& output) -> Result<void>;

[[nodiscard]] auto stripAssetHeader(vector<u8>& data, RpgFileType type) -> Result<void>;

[[nodiscard]] auto archiveSources(span<const ArchiveInput> inputs, TextEncoding encoding, string_view encodingName)
    -> Result<vector<ArchiveSource>>;

[[nodiscard]] auto archiveTarget(usize engine) -> ArchiveTarget;

[[nodiscard]] auto writeArchive(const fs::path& output, span<const ArchiveSource> sources, bool vxace) -> Result<void>;

[[nodiscard]] auto keyFromText(string_view text) -> Result<KeyPtr>;
[[nodiscard]] auto keyFromFile(const fs::path& path) -> Result<KeyPtr>;

[[nodiscard]] auto outputDirName(string_view archiveExtension, bool decrypt) -> string;

struct ImportedFile {
    fs::path path;
    fs::path relative;
    fs::path display;
};

[[nodiscard]] auto decodeDropPath(string_view line) -> optional<fs::path>;

[[nodiscard]] auto droppedPaths(string_view text) -> optional<vector<fs::path>>;

[[nodiscard]] auto importedFile(const fs::path& path, const optional<fs::path>& root, State state)
    -> optional<ImportedFile>;

[[nodiscard]] auto collectFiles(span<const fs::path> paths, State state) -> Result<vector<ImportedFile>>;
