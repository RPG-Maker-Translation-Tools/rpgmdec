#include "App.hpp"
#include "I18n.hpp"
#include "ImageView.hpp"
#include "Utils.hpp"
#include "stb_image.h"

namespace {
constexpr f32 FONT_PREVIEW_SIZE = 24.0F;
constexpr string_view FONT_SAMPLE = "The quick brown fox jumps over the lazy dog";
constexpr usize MAX_PREVIEW_BYTES = usize{ 256 } * 1024 * 1024;
static_assert(MAX_PREVIEW_BYTES <= INT_MAX, "stb_image takes lengths as i32.");

struct PictureFree {
    void operator()(u8* const pixels) const { stbi_image_free(pixels); }
};

struct Picture {
    unique_ptr<u8, PictureFree> pixels;
    u32 width;
    u32 height;
};

using Loaded = variant<Picture, unique_ptr<AudioTrack>, vector<u8>>;

enum class Content : u8 {
    Png,
    Audio,
    Font
};

struct Source {
    fs::path path;
    const RawArchive* archive;
    usize entry;
};

auto readSource(const Source& source) -> Result<vector<u8>> {
    vector<u8> data;

    if (source.archive != nullptr) {
        if (source.archive->entries[source.entry].dataLength > MAX_PREVIEW_BYTES) {
            return Err(translate("This archive entry is too large to preview. Extract it to open it."));
        }

        auto entry = readArchiveEntry(source.archive, source.entry);

        if (!entry) {
            return Err(entry.error());
        }

        data = std::move(*entry);
    } else {
        auto file = readFile(source.path, MAX_PREVIEW_BYTES, "This file is too large to preview.");

        if (!file) {
            return Err(file.error());
        }

        data = std::move(*file);
    }

    // Archive entries and files alike: an encrypted asset is decoded the same way wherever it is read from.
    if (const auto type = encryptedFileType(lowerExtension(source.path))) {
        if (const auto stripped = stripAssetHeader(data, *type); !stripped) {
            return Err(pathError("Decryption of file {} failed: {}", source.path, stripped.error()));
        }
    }

    return data;
}

auto decodePng(const span<const u8> data) -> Result<Picture> {
    static constexpr array<u8, 16> HEADER = { 0x89, 'P', 'N', 'G', '\r', '\n', 0x1A, '\n',
                                              0,    0,   0,   13,  'I',  'H',  'D',  'R' };
    const auto invalid = [](const string_view reason) -> Err<string> {
        return Err(translated("Unable to parse PNG data from the file: {}", { reason }));
    };

    if (data.size() < HEADER.size() + 8 || !ranges::equal(data.first(HEADER.size()), HEADER)) {
        return invalid(translate("Invalid PNG header."));
    }

    const i32 length = static_cast<i32>(data.size());
    i32 width = 0;
    i32 height = 0;
    i32 channels = 0;

    if (stbi_info_from_memory(data.data(), length, &width, &height, &channels) == 0) {
        return invalid(stbi_failure_reason());
    }

    if (static_cast<u64>(width) * static_cast<u64>(height) > MAX_PREVIEW_BYTES / 4) {
        return invalid(translate("This image is too large to preview."));
    }

    i32 decodedWidth = 0;
    i32 decodedHeight = 0;
    unique_ptr<u8, PictureFree> pixels{
        stbi_load_from_memory(data.data(), length, &decodedWidth, &decodedHeight, &channels, 4)
    };

    if (!pixels) {
        return invalid(stbi_failure_reason());
    }

    return Picture{ .pixels = std::move(pixels), .width = static_cast<u32>(width), .height = static_cast<u32>(height) };
}

auto load(const Source& source, const Content content) -> Result<Loaded> {
    auto data = readSource(source);

    if (!data) {
        return Err(data.error());
    }

    switch (content) {
        case Content::Audio: {
            auto track = AudioTrack::open(std::move(*data));

            if (!track) {
                return Err(track.error());
            }

            return Loaded{ std::move(*track) };
        }
        case Content::Png: {
            auto decoded = decodePng(*data);

            if (!decoded) {
                return Err(decoded.error());
            }

            return Loaded{ std::move(*decoded) };
        }
        case Content::Font:
            if (data->size() <= 100) {
                return Err(translated("Font parsing failed: {}", { translate("The file is not a font.") }));
            }

            return Loaded{ std::move(*data) };
    }

    std::unreachable();
}

auto mmss(const u64 seconds) -> string {
    array<char, 16> buf{};
    std::snprintf(
        buf.data(),
        buf.size(),
        "%02llu:%02llu",
        static_cast<unsigned long long>(seconds / 60),
        static_cast<unsigned long long>(seconds % 60)
    );
    return buf.data();
}
}  // namespace

void App::preview(const usize row, const bool autoplay) {
    resetPreview();

    Source source{ .path = {}, .archive = nullptr, .entry = 0 };

    if (state == State::DecryptArchive) {
        source = { .path = fs::path{ archiveFiles[row].path },
                   .archive = archive.get(),
                   .entry = archiveFiles[row].index };
    } else {
        source.path = assets[row].path;
    }

    const string extension = lowerExtension(source.path);
    static constexpr array BINARIES = { "rxdata"sv, "rvdata"sv, "rvdata2"sv };
    const optional<RpgFileType> encrypted = encryptedFileType(extension);

    Content content;

    if (extension == "png" || encrypted == RpgFileType::Png) {
        content = Content::Png;
    } else if (extension == "ogg" || extension == "m4a" || encrypted) {
        content = Content::Audio;
    } else if (extension == "ttf" || extension == "otf") {
        content = Content::Font;
    } else if (ranges::contains(BINARIES, extension)) {
        showMessage(translated("{}: Binary file contents can't be displayed.", { extension }));
        return;
    } else {
        showMessage(translated(
            "{}: Unsupported file extension. If it's something that can be displayed, open an issue in our GitHub "
            "repository.",
            { extension }
        ));
        return;
    }

    tasks.run([source = std::move(source), content] -> Result<Loaded> {
        return load(source, content);
    }, [this, autoplay](Result<Loaded> loaded) -> void {
        if (!loaded) {
            previewError(std::move(loaded.error()));
            return;
        }

        if (auto* const track = get_if<unique_ptr<AudioTrack>>(&*loaded)) {
            pane = Pane::Audio;
            sliderSecond = 0;
            openedTrack = std::move(*track);

            if (autoplay) {
                startPlayback();
            }

            return;
        }

        if (auto* const font = get_if<vector<u8>>(&*loaded)) {
            showFont(std::move(*font));
            return;
        }

        const Picture& picture = get<Picture>(*loaded);
        const span<const u8> pixels{ picture.pixels.get(), usize{ picture.width } * picture.height * 4 };

        if (const auto shown = image.set(pixels, picture.width, picture.height); !shown) {
            previewError(shown.error());
            return;
        }

        pane = Pane::Image;
    });
}

void App::resetPreview() {
    stopPlayback();
    openedTrack.reset();
    image.clear();
}

void App::showMessage(string text) {
    resetPreview();
    pane = Pane::Message;
    paneMessage = std::move(text);
}

void App::previewError(string text) {
    dialogs.message(text);
    showMessage(std::move(text));
}

void App::showFont(vector<u8> bytes) {
    ImFontAtlas& atlas = *ImGui::GetIO().Fonts;

    // The atlas frees the data it is given with IM_FREE, so it gets a copy allocated with IM_ALLOC. The previous
    // preview font goes first, so that the atlas keeps one at a time.
    if (fontPreview != nullptr) {
        atlas.RemoveFont(fontPreview);
        fontPreview = nullptr;
    }

    void* const copy = IM_ALLOC(bytes.size());
    memcpy(copy, bytes.data(), bytes.size());
    fontPreview = atlas.AddFontFromMemoryTTF(copy, static_cast<i32>(bytes.size()), FONT_PREVIEW_SIZE);

    if (fontPreview == nullptr) {
        previewError(translated("Font parsing failed: {}", { translate("The file is not a font.") }));
        return;
    }

    pane = Pane::Font;
}

void App::stopPlayback() {
    player.reset();
    sliderSecond = 0;
}

void App::startPlayback() {
    auto started = AudioPlayer::start(*openedTrack, static_cast<f32>(volumePercent) / 100.0F);

    if (!started) {
        dialogs.message(started.error());
        return;
    }

    player = std::move(*started);
}

void App::play() {
    if (player) {
        player->setPaused(false);
        return;
    }

    if (openedTrack) {
        openedTrack->seek(0);
        startPlayback();
        return;
    }

    if (const auto row = currentSelection()) {
        preview(*row, true);
    }
}

void App::drawPreview() {
    switch (pane) {
        case Pane::Message: {
            const string_view text = paneMessage ? string_view{ *paneMessage }
                                                 : translate(isDecrypt(state) ? WELCOME_DECRYPT : WELCOME_ENCRYPT);
            ImGui::PushTextWrapPos(0.0F);
            ImGui::TextUnformatted(text.data(), text.data() + text.size());
            ImGui::PopTextWrapPos();
            break;
        }
        case Pane::Image:
            image.draw();
            break;
        case Pane::Audio:
            drawAudioControls();
            break;
        case Pane::Font:
            if (fontPreview != nullptr) {
                ImGui::PushFont(fontPreview, 0.0F);
                ImGui::PushTextWrapPos(0.0F);
                ImGui::TextUnformatted(FONT_SAMPLE.data(), FONT_SAMPLE.data() + FONT_SAMPLE.size());
                ImGui::PopTextWrapPos();
                ImGui::PopFont();
            }
            break;
    }
}

void App::drawAudioControls() {
    const ImVec2 wide{ -1.0F, 0.0F };

    const bool playing = player && !player->isPaused();

    if (ImGui::Button(label(playing ? "Pause" : "Play").c_str(), wide)) {
        if (playing) {
            player->setPaused(true);
        } else {
            play();
        }
    }

    const u64 duration = openedTrack ? openedTrack->durationSeconds() : 0;
    const u64 position = player ? player->position() : 0;
    ImGui::TextUnformatted((mmss(position) + " / " + mmss(duration)).c_str());

    ImGui::BeginDisabled(!player);
    ImGui::SetNextItemWidth(-1.0F);
    ImGui::SliderInt("##progress", &sliderSecond, 0, static_cast<i32>(duration), "");
    const bool held = ImGui::IsItemActive();

    if (ImGui::IsItemDeactivatedAfterEdit() && player) {
        player->seek(static_cast<u64>(sliderSecond));
    } else if (!held) {
        sliderSecond = static_cast<i32>(position);
    }

    ImGui::EndDisabled();

    ImGui::AlignTextToFramePadding();
    ImGui::TextUnformatted(translate("Volume"));
    ImGui::SameLine();
    ImGui::SetNextItemWidth(-1.0F);

    if (ImGui::SliderInt("##volume", &volumePercent, 0, 100, "%d%%") && player) {
        player->setVolume(static_cast<f32>(volumePercent) / 100.0F);
    }
}
