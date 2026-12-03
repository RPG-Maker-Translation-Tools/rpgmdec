#pragma once

#include "Aliases.hpp"
#include "I18n.hpp"

/// The extension without its dot, lowercased in ASCII.
[[nodiscard]] auto lowerExtension(const fs::path& path) -> string;

[[nodiscard]] inline auto pathFromUtf8(const string_view utf8) -> fs::path {
    return fs::path{ std::u8string_view{ reinterpret_cast<const char8_t*>(utf8.data()), utf8.size() } };
}

[[nodiscard]] inline auto pathFromOsBytes(const string_view bytes) -> fs::path {
#ifdef _WIN32
    return pathFromUtf8(bytes);
#else
    return fs::path{ bytes };
#endif
}

/// "Reading file {} failed: {}" and its relatives, translated.
[[nodiscard]] auto pathError(const char* key, const fs::path& path, string_view reason) -> string;

struct FileCloser {
    void operator()(FILE* file) const noexcept { std::fclose(file); }
};

using FilePtr = unique_ptr<FILE, FileCloser>;

[[nodiscard]] auto openFile(const fs::path& path, bool writeNew = false) -> Result<FilePtr>;
[[nodiscard]] auto readChunk(FILE* file, span<u8> buffer) -> Result<usize>;
[[nodiscard]] auto readFile(const fs::path& path, usize maxBytes = SIZE_MAX, const char* tooLargeKey = nullptr)
    -> Result<vector<u8>>;
[[nodiscard]] auto writeChunk(FILE* file, span<const u8> data) -> Result<void>;
[[nodiscard]] auto closeFile(FilePtr file) -> Result<void>;

/// Creates `path` for writing, with its parent directories. Fails if the file exists.
[[nodiscard]] auto createWithParents(const fs::path& path) -> Result<FilePtr>;

/// Appends the regular files under `dir`, recursively. Links are skipped.
auto walkFiles(const fs::path& dir, vector<fs::path>& files) -> Result<void>;

/// Runs `work(output)` and removes `output` on failure only if it did not exist before this call.
template <class Work>
[[nodiscard]] auto runStagedOutput(const fs::path& output, Work&& work) -> Result<fs::path> {
    // Only a folder this run creates is removed on failure: an existing one holds an earlier run's output.
    error_code error;
    const bool created = !fs::exists(output, error) && !error;

    // A bad_alloc is an error like any other here, so the cleanup below still runs.
    const Result<void> done = [&] -> Result<void> {
        try {
            return std::forward<Work>(work)(output);
        } catch (const std::bad_alloc&) {
            return Err(translate("Out of memory."));
        }
    }();

    if (!done) {
        if (created) {
            error_code removal;
            fs::remove_all(output, removal);
        }

        return Err(done.error());
    }

    return output;
}

// Text conversion between UTF-8 and the encodings archive names use. Windows converts through ICU, everything else
// through iconv.

enum class TextEncoding : u8 {
    Utf8,
    ShiftJis,
    Gb18030,
    Big5,
    EucKr,
    Windows1251,
    Windows1252,
};

/// An encoding as the selector shows it, and the converter name it is read and written with on this platform.
struct EncodingInfo {
    const char* name;
    string_view converter;
};

/// Every encoding, indexed by TextEncoding.
[[nodiscard]] auto encodings() -> span<const EncodingInfo>;

/// Converts `path` to UTF-8, falling back to `encoding` (and lossy ASCII) on POSIX paths with raw non-UTF-8 bytes.
[[nodiscard]] auto pathToUtf8(const fs::path& path, TextEncoding encoding = TextEncoding::Utf8) -> string;

#ifndef _WIN32
[[nodiscard]] auto isValidUtf8(string_view text) -> bool;
#endif

/// Converts bytes between two converter names (`UTF-8`, ...). Opening one is the costly part, so a run of conversions
/// shares one. A converter keeps state between calls, so one thread uses it at a time.
class Converter {
   public:
    [[nodiscard]] static auto open(string_view from, string_view to) -> Result<Converter>;

    Converter(Converter&& other) noexcept : handle{ std::exchange(other.handle, nullptr) } {}

    auto operator=(Converter&& other) noexcept -> Converter& {
        std::swap(handle, other.handle);
        return *this;
    }

    Converter(const Converter&) = delete;
    auto operator=(const Converter&) -> Converter& = delete;
    ~Converter();

    /// The bytes of `input` converted. Fails on bytes the source converter doesn't have.
    [[nodiscard]] auto convert(span<const u8> input) -> Result<string>;

   private:
    explicit Converter(void* opened) : handle{ opened } {}

    void* handle = nullptr;
};

/// `encodeText` with converters the caller opened: `encoder` goes from UTF-8 to the encoding, `decoder` back.
[[nodiscard]] auto encodeText(string_view text, Converter& encoder, Converter& decoder) -> Result<string>;

/// Loads system fonts into the current ImGui context: Latin and Cyrillic first, then the CJK scripts file names may
/// use.
void loadFonts();
