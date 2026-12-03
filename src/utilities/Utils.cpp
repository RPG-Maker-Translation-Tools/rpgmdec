#include "Utils.hpp"

#include "I18n.hpp"
#include "imgui.h"

#ifdef _WIN32
#include <share.h>
#endif

#ifdef RPGMDEC_WINDOWS_ICU
// The ICU shim, which is the only place that includes the Windows SDK's ICU header.
extern "C" {
auto rpgmdec_icu_open(const char* from, const char* to, i32* status) -> void*;
auto rpgmdec_icu_convert(void* handle, const u8* input, usize inputLength, u8* out, usize outCapacity, usize* outLength)
    -> i32;
auto rpgmdec_icu_close(void* handle) -> void;
auto rpgmdec_icu_error_name(i32 status) -> const char*;
}
#else
#include <iconv.h>
#endif

#ifdef _WIN32
#include <windows.h>
#endif

auto lowerExtension(const fs::path& path) -> string {
    string extension = path.extension().generic_string();

    if (!extension.empty()) {
        extension.erase(0, 1);
    }

    ranges::transform(extension, extension.begin(), [](const char chr) -> char {
        return chr >= 'A' && chr <= 'Z' ? static_cast<char>(chr + ('a' - 'A')) : chr;
    });
    return extension;
}

auto pathError(const char* const key, const fs::path& path, const string_view reason) -> string {
    return translated(key, { pathToUtf8(path), reason });
}

namespace {
auto ioErr() -> string {
    return errno == 0 ? string{ "unknown I/O error" } : std::generic_category().message(errno);
}
}  // namespace

auto openFile(const fs::path& path, const bool writeNew) -> Result<FilePtr> {
    errno = 0;
#ifdef _WIN32
    FILE* const stream = _wfsopen(path.c_str(), writeNew ? L"wbx" : L"rb", _SH_DENYNO);
#else
    FILE* const stream = std::fopen(path.c_str(), writeNew ? "wbx" : "rb");
#endif

    if (stream == nullptr) {
        return Err(ioErr());
    }

#ifndef _WIN32
    if (error_code error; fs::is_directory(path, error)) {
        std::fclose(stream);
        return Err(std::error_code(EISDIR, std::generic_category()).message());
    }
#endif

    return FilePtr{ stream };
}

auto readChunk(FILE* const file, const span<u8> buffer) -> Result<usize> {
    for (;;) {
        errno = 0;
        const usize got = std::fread(buffer.data(), 1, buffer.size(), file);

        if (std::ferror(file) == 0) {
            return got;
        }

        if (got > 0 || errno != EINTR) {
            return Err(ioErr());
        }

        std::clearerr(file);
    }
}

auto writeChunk(FILE* const file, const span<const u8> data) -> Result<void> {
    if (data.empty()) {
        return {};
    }

    errno = 0;

    if (std::fwrite(data.data(), 1, data.size(), file) != data.size()) {
        return Err(ioErr());
    }

    return {};
}

auto readFile(const fs::path& path, const usize maxBytes, const char* const tooLargeKey) -> Result<vector<u8>> {
    error_code sizeError;
    const u64 size = fs::file_size(path, sizeError);

    if (sizeError) {
        return Err(pathError("Reading file {} failed: {}", path, sizeError.message()));
    }

    if (tooLargeKey != nullptr && size > maxBytes) {
        return Err(translate(tooLargeKey));
    }

    auto file = openFile(path);

    if (!file) {
        return Err(pathError("Reading file {} failed: {}", path, file.error()));
    }

    vector<u8> data(static_cast<usize>(min<u64>(size, maxBytes)));
    const auto got = readChunk(file->get(), data);

    if (!got) {
        return Err(pathError("Reading file {} failed: {}", path, got.error()));
    }

    data.resize(*got);
    return data;
}

auto closeFile(FilePtr file) -> Result<void> {
    errno = 0;

    if (std::fclose(file.release()) != 0) {
        return Err(ioErr());
    }

    return {};
}

auto createWithParents(const fs::path& path) -> Result<FilePtr> {
    if (const fs::path parent = path.parent_path(); !parent.empty()) {
        error_code error;
        fs::create_directories(parent, error);

        if (error) {
            return Err(pathError("Creating directory {} failed: {}", parent, error.message()));
        }
    }

    // Exclusive creation: the open fails if the file already exists.
    auto file = openFile(path, true);

    if (!file) {
        return Err(pathError("Writing file {} failed: {}", path, file.error()));
    }

    return file;
}

#ifdef _WIN32
namespace {
/// Junctions report as directories to symlink_status, so only the reparse point tells them apart.
auto isLink(const fs::directory_entry& entry) -> bool {
    WIN32_FIND_DATAW data;
    const HANDLE handle = FindFirstFileW(entry.path().c_str(), &data);

    if (handle == INVALID_HANDLE_VALUE) {
        return false;
    }

    FindClose(handle);
    return (data.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT) != 0 && IsReparseTagNameSurrogate(data.dwReserved0);
}
}  // namespace
#endif

auto walkFiles(const fs::path& dir, vector<fs::path>& files) -> Result<void> {
    error_code error;
    fs::directory_iterator iter{ dir, error };

    for (; !error && iter != fs::directory_iterator{}; iter.increment(error)) {
#ifdef _WIN32
        if (isLink(*iter)) {
            continue;
        }
#endif

        const fs::file_status status = iter->symlink_status(error);

        if (error) {
            break;
        }

        if (fs::is_directory(status)) {
            if (const auto walked = walkFiles(iter->path(), files); !walked) {
                return walked;
            }
        } else if (fs::is_regular_file(status)) {
            files.push_back(iter->path());
        }
    }

    if (error) {
        return Err(pathError("Reading file {} failed: {}", dir, error.message()));
    }

    return {};
}

namespace {
constexpr bool ICU_NAMES =
#ifdef RPGMDEC_WINDOWS_ICU
    true;
#else
    false;
#endif

// The names here are the ones the selector shows. The converter names differ between ICU and iconv only in spelling
// and, for Shift_JIS, in meaning: iconv's Shift_JIS reads 0x5C and 0x7E as yen and overline, so iconv needs CP932,
// which is what Windows and the game tooling call Shift_JIS.
constexpr array ENCODING_TABLE = {
    EncodingInfo{ .name = "UTF-8", .converter = "UTF-8"sv },
    EncodingInfo{ .name = "Shift_JIS", .converter = ICU_NAMES ? "Shift_JIS"sv : "CP932"sv },
    EncodingInfo{ .name = "gb18030", .converter = "GB18030"sv },
    EncodingInfo{ .name = "Big5", .converter = ICU_NAMES ? "Big5"sv : "BIG5"sv },
    EncodingInfo{ .name = "EUC-KR", .converter = "EUC-KR"sv },
    EncodingInfo{ .name = "windows-1251", .converter = ICU_NAMES ? "windows-1251"sv : "CP1251"sv },
    EncodingInfo{ .name = "windows-1252", .converter = ICU_NAMES ? "windows-1252"sv : "CP1252"sv },
};

auto asBytes(const string_view text) -> span<const u8> {
    return { reinterpret_cast<const u8*>(text.data()), text.size() };
}

#ifdef RPGMDEC_WINDOWS_ICU
/// ICU's `U_BUFFER_OVERFLOW_ERROR`, from `utypes.h`.
constexpr i32 ICU_BUFFER_OVERFLOW = 15;
#endif
}  // namespace

auto encodings() -> span<const EncodingInfo> {
    return ENCODING_TABLE;
}

auto Converter::open(const string_view from, const string_view to) -> Result<Converter> {
    const string fromName{ from };
    const string toName{ to };
#ifdef RPGMDEC_WINDOWS_ICU
    i32 status = 0;
    void* const handle = rpgmdec_icu_open(fromName.c_str(), toName.c_str(), &status);

    if (handle == nullptr) {
        return Err(
            translated("Unsupported conversion from {} to {}: {}", { from, to, rpgmdec_icu_error_name(status) })
        );
    }

    return Converter{ handle };
#else
    const iconv_t cd = iconv_open(toName.c_str(), fromName.c_str());

    if (cd == reinterpret_cast<iconv_t>(-1)) {
        return Err(translated("Unsupported conversion from {} to {}.", { from, to }));
    }

    return Converter{ cd };
#endif
}

Converter::~Converter() {
    if (handle == nullptr) {
        return;
    }

#ifdef RPGMDEC_WINDOWS_ICU
    rpgmdec_icu_close(handle);
#else
    iconv_close(static_cast<iconv_t>(handle));
#endif
}

auto Converter::convert(const span<const u8> input) -> Result<string> {
    // UTF-8 takes at most 4 bytes per character, and no encoding here takes more than 4 bytes per output byte.
    usize capacity = (input.size() * 4) + 16;

#ifdef RPGMDEC_WINDOWS_ICU
    while (true) {
        string out(capacity, '\0');
        usize length = 0;
        const i32 status = rpgmdec_icu_convert(
            handle,
            input.data(),
            input.size(),
            reinterpret_cast<u8*>(out.data()),
            out.size(),
            &length
        );

        if (status == ICU_BUFFER_OVERFLOW) {
            capacity *= 2;
            continue;
        }

        // ICU reports warnings as negative values, which are fine.
        if (status > 0) {
            return Err(translated("Conversion failed: {}", { rpgmdec_icu_error_name(status) }));
        }

        out.resize(length);
        return out;
    }
#else
    const auto cd = static_cast<iconv_t>(handle);

    // A null input resets the shift state, which a call that failed partway can leave behind.
    iconv(cd, nullptr, nullptr, nullptr, nullptr);

    string out(capacity, '\0');
    char* inPointer = const_cast<char*>(reinterpret_cast<const char*>(input.data()));
    usize inLeft = input.size();
    char* outPointer = out.data();
    usize outLeft = out.size();
    usize result = iconv(cd, &inPointer, &inLeft, &outPointer, &outLeft);

    // A null input flushes the shift state, which stateful encodings hold back until the next character.
    if (result != static_cast<usize>(-1)) {
        result = iconv(cd, nullptr, nullptr, &outPointer, &outLeft);
    }

    if (result == static_cast<usize>(-1)) {
        return Err(translated("Conversion failed: {}", { std::generic_category().message(errno) }));
    }

    out.resize(out.size() - outLeft);
    return out;
#endif
}

auto encodeText(const string_view text, Converter& encoder, Converter& decoder) -> Result<string> {
    auto encoded = encoder.convert(asBytes(text));

    if (!encoded) {
        return Err(encoded.error());
    }

    // Some characters have no counterpart, or several encodings map them to a different character.
    const auto decoded = decoder.convert(asBytes(*encoded));

    if (!decoded || *decoded != text) {
        return Err(translate("Text can't be represented in the encoding."));
    }

    return encoded;
}

#ifndef _WIN32
auto isValidUtf8(const string_view text) -> bool {
    const auto* const bytes = reinterpret_cast<const u8*>(text.data());
    const usize size = text.size();

    for (usize i = 0; i < size;) {
        const u8 b0 = bytes[i];

        if (b0 < 0x80) {
            i++;
            continue;
        }

        usize len = 0;
        u32 cp = 0;

        if (b0 >= 0xC2 && b0 <= 0xDF) {
            len = 2;
            cp = b0 & 0x1F;
        } else if (b0 >= 0xE0 && b0 <= 0xEF) {
            len = 3;
            cp = b0 & 0x0F;
        } else if (b0 >= 0xF0 && b0 <= 0xF4) {
            len = 4;
            cp = b0 & 0x07;
        } else {
            return false;
        }

        if (i + len > size) {
            return false;
        }

        for (usize j = 1; j < len; j++) {
            const u8 bj = bytes[i + j];

            if ((bj & 0xC0) != 0x80) {
                return false;
            }

            cp = (cp << 6) | (bj & 0x3F);
        }

        if ((len == 3 && (cp < 0x800 || (cp >= 0xD800 && cp <= 0xDFFF))) ||
            (len == 4 && (cp < 0x10000 || cp > 0x10FFFF))) {
            return false;
        }

        i += len;
    }

    return true;
}

namespace {
auto lossyAscii(const string_view raw) -> string {
    string out;
    out.reserve(raw.size());

    for (const u8 byte : asBytes(raw)) {
        out.push_back(byte < 0x80 ? static_cast<char>(byte) : '?');
    }

    return out;
}

auto componentToUtf8(const fs::path& part, Converter* const decoder) -> string {
    const string raw = part.generic_string();

    if (isValidUtf8(raw)) {
        return raw;
    }

    if (decoder != nullptr) {
        if (auto converted = decoder->convert(asBytes(raw))) {
            return std::move(*converted);
        }
    }

    return lossyAscii(raw);
}
}  // namespace
#endif

auto pathToUtf8(const fs::path& path, const TextEncoding encoding) -> string {
#ifdef _WIN32
    (void)encoding;

    try {
        const std::u8string u8 = path.generic_u8string();
        return { reinterpret_cast<const char*>(u8.data()), u8.size() };
    } catch (const fs::filesystem_error&) {
        return {};
    }
#else
    string raw = path.generic_string();

    if (isValidUtf8(raw)) {
        return raw;
    }

    optional<Converter> decoder;

    if (encoding != TextEncoding::Utf8) {
        if (auto opened = Converter::open(encodings()[static_cast<usize>(encoding)].converter, "UTF-8")) {
            decoder = std::move(*opened);
        }
    }

    Converter* const dec = decoder ? &*decoder : nullptr;
    string out;

    for (const fs::path& part : path) {
        if (!out.empty() && out.back() != '/') {
            out.push_back('/');
        }

        out += componentToUtf8(part, dec);
    }

    return out;
#endif
}

namespace {
constexpr f32 FONT_SIZE = 18.0F;

#ifdef _WIN32
/// The Fonts folder of the Windows directory, which is not always on C:.
auto windowsFontsDir() -> fs::path {
    array<wchar_t, MAX_PATH> dir{};
    const DWORD length = GetWindowsDirectoryW(dir.data(), static_cast<DWORD>(dir.size()));

    if (length == 0 || length >= dir.size()) {
        return "C:/Windows/Fonts";
    }

    return fs::path{ wstring_view{ dir.data(), length } } / L"Fonts";
}
#endif
}  // namespace

void loadFonts() {
#ifdef _WIN32
    const fs::path fontsDir = windowsFontsDir();
    const vector<fs::path> fonts = { fontsDir / "segoeui.ttf",
                                     fontsDir / "msgothic.ttc",
                                     fontsDir / "msyh.ttc",
                                     fontsDir / "malgun.ttf" };
#else
    const vector<fs::path> fonts = { "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                                     "/usr/share/fonts/TTF/DejaVuSans.ttf",
                                     "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
                                     "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
                                     "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
                                     "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
                                     "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc" };
#endif
    ImFontAtlas& atlas = *ImGui::GetIO().Fonts;
    ImFontConfig config;

    for (const fs::path& font : fonts) {
        error_code error;
        const string file = font.generic_string();

        if (fs::exists(font, error) && atlas.AddFontFromFileTTF(file.c_str(), FONT_SIZE, &config) != nullptr) {
            config.MergeMode = true;
        }
    }

    if (!config.MergeMode) {
        atlas.AddFontDefault();
    }
}
