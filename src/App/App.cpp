#include "App.hpp"

#include "I18n.hpp"
#include "Logo256.hpp"
#include "version.h"

#include <GLFW/glfw3.h>

extern "C" {
#include <libavutil/avutil.h>
}

#include "imgui_internal.h"
#include "imgui_stdlib.h"
#include "stb_image.h"
#include "tinyfiledialogs.h"

namespace {
/// Simple lowercase mapping for Latin (incl. Extended-A and Vietnamese), Greek, Cyrillic, Armenian and fullwidth Latin.
constexpr auto lowerCodePoint(const char32_t cp) -> char32_t {
    if (cp < 0x80) {
        return cp >= 'A' && cp <= 'Z' ? cp + 32 : cp;
    }

    const auto inRange = [cp](const char32_t lo, const char32_t hi) { return cp >= lo && cp <= hi; };
    const bool even = (cp & 1) == 0;

    if (inRange(0xC0, 0xDE)) {
        return cp == 0xD7 ? cp : cp + 32;
    }
    if (inRange(0x100, 0x137)) {
        return even && cp != 0x130 ? cp + 1 : cp;
    }
    if (inRange(0x139, 0x148)) {
        return !even ? cp + 1 : cp;
    }
    if (inRange(0x14A, 0x177)) {
        return even ? cp + 1 : cp;
    }
    if (cp == 0x178) {
        return 0xFF;
    }
    if (inRange(0x179, 0x17E)) {
        return !even ? cp + 1 : cp;
    }
    if (inRange(0x1E00, 0x1EFF)) {
        return even && !inRange(0x1E96, 0x1E9F) ? cp + 1 : cp;
    }
    if (cp == 0x386) {
        return 0x3AC;
    }
    if (inRange(0x388, 0x38A)) {
        return cp + 37;
    }
    if (cp == 0x38C) {
        return 0x3CC;
    }
    if (cp == 0x38E || cp == 0x38F) {
        return cp + 63;
    }
    if (inRange(0x391, 0x3AB) && cp != 0x3A2) {
        return cp + 32;
    }
    if (inRange(0x400, 0x40F)) {
        return cp + 80;
    }
    if (inRange(0x410, 0x42F)) {
        return cp + 32;
    }
    if (inRange(0x460, 0x481) || inRange(0x48A, 0x4BF) || inRange(0x4D0, 0x52F)) {
        return even ? cp + 1 : cp;
    }
    if (inRange(0x531, 0x556)) {
        return cp + 48;
    }
    if (inRange(0xFF21, 0xFF3A)) {
        return cp + 32;
    }
    return cp;
}

/// Appends `text` lowercased to `out`. Bytes that aren't valid UTF-8 are copied unchanged.
void appendLowercase(string& out, const string_view text) {
    for (usize pos = 0; pos < text.size();) {
        const auto lead = static_cast<u8>(text[pos]);
        const usize len = lead < 0x80 ? 1 : lead >= 0xF0 ? 4 : lead >= 0xE0 ? 3 : lead >= 0xC0 ? 2 : 0;
        bool valid = len != 0 && pos + len <= text.size();
        char32_t cp = len == 1 ? lead : lead & (0xFF >> (len + 1));

        for (usize idx = 1; valid && idx < len; idx++) {
            const auto next = static_cast<u8>(text[pos + idx]);
            valid = (next & 0xC0) == 0x80;
            cp = (cp << 6) | (next & 0x3F);
        }

        if (!valid) {
            out += text[pos++];
            continue;
        }

        pos += len;
        const char32_t low = lowerCodePoint(cp);

        if (low < 0x80) {
            out += static_cast<char>(low);
        } else if (low < 0x800) {
            out += static_cast<char>(0xC0 | (low >> 6));
            out += static_cast<char>(0x80 | (low & 0x3F));
        } else if (low < 0x10000) {
            out += static_cast<char>(0xE0 | (low >> 12));
            out += static_cast<char>(0x80 | ((low >> 6) & 0x3F));
            out += static_cast<char>(0x80 | (low & 0x3F));
        } else {
            out += static_cast<char>(0xF0 | (low >> 18));
            out += static_cast<char>(0x80 | ((low >> 12) & 0x3F));
            out += static_cast<char>(0x80 | ((low >> 6) & 0x3F));
            out += static_cast<char>(0x80 | (low & 0x3F));
        }
    }
}

auto helpMarker(const char* const text) -> void {
    ImGui::SameLine();
    ImGui::TextDisabled("(?)");

    if (ImGui::BeginItemTooltip()) {
        ImGui::PushTextWrapPos(ImGui::GetFontSize() * 30.0F);
        ImGui::TextUnformatted(translate(text));
        ImGui::PopTextWrapPos();
        ImGui::EndTooltip();
    }
}

auto dependencyList() -> string {
    i32 glfwMajor = 0;
    i32 glfwMinor = 0;
    i32 glfwRevision = 0;
    glfwGetVersion(&glfwMajor, &glfwMinor, &glfwRevision);

    array<char, 48> glfwVer{};
    std::snprintf(glfwVer.data(), glfwVer.size(), "%d.%d.%d", glfwMajor, glfwMinor, glfwRevision);
    return fill(
        "Dear ImGui {}\nGLFW {}\nFFmpeg {}\nminiaudio 0.11.26\ntinyfiledialogs {}\nstb_image 2.34\n"
        "rpgm-archive-decrypter-lib " RPGMARD_VERSION "\nrpgm-asset-decrypter-lib " RPGMASD_VERSION,
        { IMGUI_VERSION, glfwVer.data(), av_version_info(), tinyfd_version }
    );
}

auto rowText(string text) -> string {
    ranges::replace_if(text, [](const char chr) -> bool { return chr == '\r' || chr == '\n' || chr == '\t'; }, ' ');
    return text;
}
}  // namespace

auto App::label(const char* const key) -> const string& {
    static unordered_map<const char*, string> cache[2];
    auto& labels = cache[isRussian()];
    const auto [found, inserted] = labels.try_emplace(key);

    if (inserted) {
        found->second = string{ translate(key) } + "###" + key;
    }

    return found->second;
}

App::App() {
    setRussian(systemIsRussian());
}

void App::attach(GLFWwindow* const window) {
    glfwSetWindowUserPointer(window, this);
    glfwSetDropCallback(window, [](GLFWwindow* const target, const i32 count, const char** const paths) -> void {
        vector<fs::path> dropped;
        dropped.reserve(static_cast<usize>(count));

        for (i32 index = 0; index < count; index++) {
            dropped.push_back(pathFromOsBytes(paths[index]));
        }

        f64 x = 0.0;
        f64 y = 0.0;
        glfwGetCursorPos(target, &x, &y);
        static_cast<App*>(glfwGetWindowUserPointer(target))
            ->drop(std::move(dropped), { static_cast<f32>(x), static_cast<f32>(y) });
    });
}

void App::update() {
    tasks.poll();

    if (player) {
        if (const string error = player->error(); !error.empty()) {
            stopPlayback();
            dialogs.message(translated("Audio playback failed: {}", { error }));
        } else if (player->finished()) {
            stopPlayback();
        }
    }
}

void App::drop(vector<fs::path> paths, const ImVec2 position) {
    if (tasks.busy() || dialogs.open()) {
        return;
    }

    error_code error;

    if (ImRect{ outputDirMin, outputDirMax }.Contains(position) && paths.size() == 1 &&
        fs::is_directory(paths[0], error)) {
        outputDirPath = paths[0];
        outputDir = pathToUtf8(paths[0], encoding());
    } else {
        importPaths(std::move(paths));
    }
}

void App::paste(const string_view text) {
    if (tasks.busy() || dialogs.open()) {
        return;
    }

    if (auto paths = droppedPaths(text)) {
        importPaths(std::move(*paths));
    } else {
        dialogs.message(translate("The drop does not contain valid local paths."));
    }
}

void App::draw() {
    handleShortcuts();
    drawMenu();

    const ImGuiViewport& viewport = *ImGui::GetMainViewport();
    ImGui::SetNextWindowPos(viewport.WorkPos);
    ImGui::SetNextWindowSize(viewport.WorkSize);
    ImGui::Begin(
        "##main",
        nullptr,
        ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoMove | ImGuiWindowFlags_NoSavedSettings |
            ImGuiWindowFlags_NoBringToFrontOnFocus
    );
    ImGui::BeginDisabled(tasks.busy());

    const f32 half = (ImGui::GetContentRegionAvail().x - ImGui::GetStyle().ItemSpacing.x) * 0.5F;

    if (ImGui::BeginChild("##left", { half, 0.0F })) {
        drawOptions();
        drawFileList();
        drawButtons();
    }

    ImGui::EndChild();
    ImGui::SameLine();

    if (ImGui::BeginChild("##right", { 0.0F, 0.0F }, ImGuiChildFlags_Borders)) {
        if (tasks.busy()) {
            ImGui::TextUnformatted(translate("Working..."));
        }

        drawPreview();
    }

    ImGui::EndChild();
    ImGui::EndDisabled();
    ImGui::End();

    if (tasks.busy()) {
        ImGui::SetMouseCursor(ImGuiMouseCursor_Wait);
    }

    drawAbout();
    dialogs.draw();
}

void App::handleShortcuts() {
    if (tasks.busy() || dialogs.open()) {
        return;
    }

    if (ImGui::Shortcut(ImGuiMod_Ctrl | ImGuiKey_Q, ImGuiInputFlags_RouteGlobal)) {
        quit = true;
    }

    if (!ImGui::GetIO().WantTextInput && ImGui::Shortcut(ImGuiMod_Ctrl | ImGuiKey_V, ImGuiInputFlags_RouteGlobal)) {
        const char* const text = ImGui::GetClipboardText();
        paste(text == nullptr ? "" : text);
    }
}

void App::drawMenu() {
    if (!ImGui::BeginMainMenuBar()) {
        return;
    }

    const bool idle = !tasks.busy() && !dialogs.open();

    if (ImGui::BeginMenu(label("File").c_str())) {
        if (ImGui::MenuItem(label("Exit").c_str(), "Ctrl+Q")) {
            quit = true;
        }

        ImGui::EndMenu();
    }

    if (ImGui::BeginMenu(label("Language").c_str())) {
        if (ImGui::MenuItem("Русский", nullptr, isRussian())) {
            setRussian(true);
        }

        if (ImGui::MenuItem("English", nullptr, !isRussian())) {
            setRussian(false);
        }

        ImGui::EndMenu();
    }

    if (ImGui::BeginMenu(label("Help").c_str())) {
        if (ImGui::MenuItem(label("About").c_str(), nullptr, false, idle)) {
            aboutOpen = true;
        }

        ImGui::EndMenu();
    }

    ImGui::EndMainMenuBar();
}

void App::drawAbout() {
    if (!aboutOpen) {
        return;
    }

    const string title = label("About RPGMDec");

    if (!ImGui::IsPopupOpen(title.c_str())) {
        ImGui::OpenPopup(title.c_str());
    }

    ImGui::SetNextWindowPos(ImGui::GetMainViewport()->GetCenter(), ImGuiCond_Appearing, { 0.5F, 0.5F });

    if (!ImGui::BeginPopupModal(title.c_str(), &aboutOpen, ImGuiWindowFlags_AlwaysAutoResize)) {
        return;
    }

    if (logo.empty()) {
        i32 width = 0;
        i32 height = 0;

        if (u8* const pixels =
                stbi_load_from_memory(LOGO_256PX, static_cast<i32>(sizeof(LOGO_256PX)), &width, &height, nullptr, 4)) {
            [[maybe_unused]] const auto uploaded = logo.set(
                { pixels, static_cast<usize>(width) * static_cast<usize>(height) * 4 },
                static_cast<u32>(width),
                static_cast<u32>(height)
            );
            stbi_image_free(pixels);
        }
    }

    ImGui::SetCursorPosX(max((ImGui::GetWindowWidth() - 256.0F) * 0.5F, 0.0F));

    if (!logo.empty()) {
        ImGui::Image(logo.id(), { 256.0F, 256.0F });
    }

    const string about = translated(
        "RPGMDec {}\nLicensed under WTFPL\nRepository: https://github.com/rpg-maker-translation-tools/rpgmdec",
        { APP_VERSION }
    );
    ImGui::TextUnformatted(about.c_str(), about.c_str() + about.size());

    const string dependencies = dependencyList();
    ImGui::Spacing();
    ImGui::TextUnformatted(translate("Dependencies:"));
    ImGui::TextUnformatted(dependencies.c_str(), dependencies.c_str() + dependencies.size());

    if (ImGui::Button(label("OK").c_str(), { -1.0F, 0.0F })) {
        aboutOpen = false;
        ImGui::CloseCurrentPopup();
    }

    ImGui::EndPopup();
}

void App::drawOptions() {
    const f32 width = ImGui::GetContentRegionAvail().x;
    const ImGuiStyle& style = ImGui::GetStyle();
    const f32 halfCombo = (width - style.ItemSpacing.x) * 0.5F;
    const f32 markerWidth = ImGui::CalcTextSize("(?)").x + style.ItemSpacing.x;
    const array operations = { translate("Decrypt Archive"),
                               translate("Encrypt Archive"),
                               translate("Decrypt Assets"),
                               translate("Encrypt Assets") };

    ImGui::SetNextItemWidth(halfCombo);
    i32 stateIndex = static_cast<i32>(state);

    if (ImGui::Combo("##mode", &stateIndex, operations.data(), static_cast<i32>(operations.size())) &&
        stateIndex != static_cast<i32>(state)) {
        state = static_cast<State>(stateIndex);
        clear();
    }

    ImGui::SameLine();
    ImGui::SetNextItemWidth(-markerWidth);

    if (ImGui::BeginCombo("##encoding", encodings()[static_cast<usize>(encodingIndex)].name)) {
        for (i32 index = 0; std::cmp_less(index, encodings().size()); index++) {
            if (ImGui::Selectable(encodings()[static_cast<usize>(index)].name, encodingIndex == index) &&
                index != encodingIndex) {
                changeEncoding(index);
            }
        }

        ImGui::EndCombo();
    }

    helpMarker(
        "File names are read as UTF-8 by default. Entries whose names aren't valid in the selected encoding are skipped, and a message says how many. Older Japanese games usually need Shift_JIS. The same encoding is used for names written when packing an archive, so a name must survive encoding and decoding unchanged."
    );

    if (ImGui::Button(label("Select Output Directory").c_str())) {
        if (const auto dir = pickFolder(translate("Select Output Directory"))) {
            outputDirPath = *dir;
            outputDir = pathToUtf8(*dir, encoding());
        }
    }

    ImGui::SameLine();
    ImGui::SetNextItemWidth(-markerWidth);

    if (ImGui::InputTextWithHint("##output", translate("Output directory"), &outputDir)) {
        outputDirPath.reset();
    }
    outputDirMin = ImGui::GetItemRectMin();
    outputDirMax = ImGui::GetItemRectMax();
    helpMarker(
        "Type the output directory in or pick it with `Select Output Directory`. Each successful operation creates its own timestamped folder in local time. A failed operation discards its temporary output."
    );

    const bool caseOn = matchCase;
    ImGui::PushStyleColor(ImGuiCol_Button, ImGui::GetStyleColorVec4(caseOn ? ImGuiCol_ButtonActive : ImGuiCol_Button));

    if (ImGui::Button("Aa##case")) {
        matchCase = !matchCase;
    }

    ImGui::PopStyleColor();

    if (ImGui::IsItemHovered()) {
        ImGui::SetTooltip("%s", translate("Match case"));
    }

    ImGui::SameLine();
    ImGui::SetNextItemWidth(-markerWidth);
    ImGui::InputTextWithHint("##search", translate("Search"), &searchText);

    if (state != State::EncryptAsset && state != State::EncryptArchive) {
        return;
    }

    static constexpr array ASSET_ENGINES = { "MV", "MZ" };
    static constexpr array ARCHIVE_ENGINES = { "XP", "VX", "VX Ace" };
    const span<const char* const> engines = state == State::EncryptAsset ? span<const char* const>{ ASSET_ENGINES }
                                                                         : span<const char* const>{ ARCHIVE_ENGINES };

    ImGui::SetNextItemWidth(-markerWidth);

    if (ImGui::BeginCombo(
            "##engine",
            engine < 0 ? translate("-Select engine for encryption-") : engines[static_cast<usize>(engine)]
        )) {
        for (i32 index = 0; std::cmp_less(index, engines.size()); index++) {
            if (ImGui::Selectable(engines[static_cast<usize>(index)], engine == index)) {
                engine = index;
            }
        }

        ImGui::EndCombo();
    }

    helpMarker(
        state == State::EncryptAsset
            ? "Asset engines: MV and MZ. Only images and audio are encrypted; other files stay as they are. The key can be typed in, or recovered from an encrypted PNG or Ogg asset. If your only encrypted sample is an M4A, use the game key."
            : "Archive engines: XP, VX and VX Ace."
    );
}

auto App::rowCount() const -> usize {
    return state == State::DecryptArchive ? archiveFiles.size() : assets.size();
}

auto App::rowLabel(const usize row) const -> const string& {
    return state == State::DecryptArchive ? archiveFiles[row].path : assets[row].label;
}

auto App::selectedRows() const -> vector<usize> {
    vector<usize> rows;
    rows.reserve(static_cast<usize>(selection.Size));

    for (usize row = 0; row < rowCount(); row++) {
        if (selection.Contains(static_cast<ImGuiID>(row))) {
            rows.push_back(row);
        }
    }

    return rows;
}

auto App::currentSelection() const -> optional<usize> {
    if (currentRow < 0 || static_cast<usize>(currentRow) >= rowCount() ||
        !selection.Contains(static_cast<ImGuiID>(currentRow))) {
        return nullopt;
    }

    return static_cast<usize>(currentRow);
}

void App::drawFileList() {
    const f32 buttons = ImGui::GetFrameHeightWithSpacing() * 3.0F;

    if (!ImGui::BeginChild(
            "##files",
            { 0.0F, -buttons },
            ImGuiChildFlags_Borders,
            ImGuiWindowFlags_HorizontalScrollbar
        )) {
        ImGui::EndChild();
        return;
    }

    string needle;
    string haystack;

    if (!matchCase) {
        appendLowercase(needle, searchText);
    }

    const string& query = matchCase ? searchText : needle;
    const auto matches = [&](const string& text) -> bool {
        if (matchCase) {
            return text.contains(query);
        }

        haystack.clear();
        appendLowercase(haystack, text);
        return haystack.contains(query);
    };

    visibleRows.clear();

    for (usize row = 0; row < rowCount(); row++) {
        if (searchText.empty() || matches(rowLabel(row))) {
            visibleRows.push_back(row);
        }
    }

    // Selection IDs are real row indices; the multi-select works on positions in `visibleRows`.
    selection.UserData = &visibleRows;
    selection.AdapterIndexToStorageId = [](ImGuiSelectionBasicStorage* self, const i32 index) -> ImGuiID {
        return static_cast<ImGuiID>((*static_cast<vector<usize>*>(self->UserData))[static_cast<usize>(index)]);
    };

    const i32 count = static_cast<i32>(visibleRows.size());
    ImGuiMultiSelectIO* multi = ImGui::BeginMultiSelect(
        ImGuiMultiSelectFlags_ClearOnEscape | ImGuiMultiSelectFlags_BoxSelect1d,
        selection.Size,
        count
    );
    selection.ApplyRequests(multi);

    i32 focused = -1;
    i32 clicked = -1;
    ImGuiListClipper clipper;
    clipper.Begin(count);

    if (multi->RangeSrcItem != -1) {
        clipper.IncludeItemByIndex(static_cast<i32>(multi->RangeSrcItem));
    }

    while (clipper.Step()) {
        for (i32 row = clipper.DisplayStart; row < clipper.DisplayEnd; row++) {
            const usize real = visibleRows[static_cast<usize>(row)];
            const string& text = rowLabel(real);
            ImGui::PushID(static_cast<i32>(real));
            ImGui::SetNextItemSelectionUserData(row);
            ImGui::Selectable(
                "##row",
                selection.Contains(static_cast<ImGuiID>(real)),
                ImGuiSelectableFlags_AllowOverlap
            );

            if (ImGui::IsItemFocused()) {
                focused = static_cast<i32>(real);
            }

            if (ImGui::IsItemClicked()) {
                clicked = static_cast<i32>(real);
            }

            ImGui::SameLine(0.0F, 0.0F);
            ImGui::TextUnformatted(text.c_str(), text.c_str() + text.size());
            ImGui::PopID();
        }
    }

    multi = ImGui::EndMultiSelect();
    selection.ApplyRequests(multi);
    ImGui::EndChild();

    const i32 target = clicked >= 0 ? clicked : focused;

    if (target >= 0 && (clicked >= 0 || target != currentRow)) {
        currentRow = target;

        if (selection.Contains(static_cast<ImGuiID>(target))) {
            preview(static_cast<usize>(target));
        } else {
            showMessage({});
        }
    } else if (currentRow >= 0 && !selection.Contains(static_cast<ImGuiID>(currentRow))) {
        currentRow = -1;
        showMessage({});
    }
}

void App::drawButtons() {
    const f32 spacing = ImGui::GetStyle().ItemSpacing.x;
    const f32 width = ImGui::GetContentRegionAvail().x;
    const ImVec2 two{ (width - spacing) / 2.0F, 0.0F };

    if (ImGui::Button(label("Add files").c_str(), two)) {
        if (vector<fs::path> paths = pickFiles(translate("Add files")); !paths.empty()) {
            importPaths(std::move(paths));
        }
    }

    ImGui::SameLine();

    if (ImGui::Button(label("Add folder").c_str(), two)) {
        if (const auto dir = pickFolder(translate("Add folder"))) {
            importPaths({ *dir });
        }
    }

    if (ImGui::Button(label("Select All").c_str(), two)) {
        for (const usize row : visibleRows) {
            selection.SetItemSelected(static_cast<ImGuiID>(row), true);
        }
    }

    ImGui::SameLine();

    if (ImGui::Button(label("Deselect All").c_str(), two)) {
        selection.Clear();
    }

    const bool hasProcess = rowCount() > 0;
    const ImVec2 each{ hasProcess ? (width - (spacing * 2.0F)) / 3.0F : two.x, 0.0F };

    if (ImGui::Button(label("Clear").c_str(), each)) {
        clear();
    }

    ImGui::SameLine();

    if (ImGui::Button(label("Remove").c_str(), each)) {
        removeSelected();
    }

    if (hasProcess) {
        ImGui::SameLine();

        if (ImGui::Button(label(isDecrypt(state) ? "Decrypt" : "Encrypt").c_str(), each)) {
            process();
        }
    }
}

void App::clear() {
    archive.reset();
    archiveFiles.clear();
    removedEntries.clear();
    archivePath.clear();
    assets.clear();
    selection.Clear();
    currentRow = -1;
    engine = -1;
    showMessage({});
    paneMessage.reset();
}

void App::removeSelected() {
    if (selectedRows().empty()) {
        return;
    }

    usize row = 0;
    const auto selected = [&] -> bool { return selection.Contains(static_cast<ImGuiID>(row++)); };

    if (state == State::DecryptArchive) {
        erase_if(archiveFiles, [&](const ArchiveFile& file) -> bool {
            const bool remove = selected();

            if (remove) {
                removedEntries.insert(file.index);
            }

            return remove;
        });
    } else {
        erase_if(assets, [&](const Asset&) -> bool { return selected(); });
    }

    selection.Clear();
    currentRow = -1;
    showMessage({});
}

void App::importPaths(vector<fs::path> paths) {
    const State target = state;

    tasks.run([paths = std::move(paths), target] -> Result<vector<ImportedFile>> {
        return collectFiles(paths, target);
    }, [this, target](Result<vector<ImportedFile>> files) -> void {
        if (!files) {
            dialogs.message(files.error());
            return;
        }

        if (target != state) {
            return;
        }

        if (files->empty()) {
            dialogs.message(translate(
                target == State::EncryptArchive
                    ? "No eligible files were found. Archive encryption requires Audio, Graphics, Data, or Fonts subdirectories."
                    : "No eligible files were found."
            ));
            return;
        }

        if (target == State::DecryptArchive) {
            chooseArchive(std::move(*files));
        } else {
            applyImport(std::move(*files));
        }
    });
}

void App::chooseArchive(vector<ImportedFile> files) {
    if (files.size() == 1) {
        openArchive(files[0].path);
        return;
    }

    string list;

    for (usize index = 0; index < files.size(); index++) {
        list += std::to_string(index + 1) + ". " + pathToUtf8(files[index].path, encoding()) + '\n';
    }

    dialogs.input(
        translated("Choose an archive by entering its number:\n{}", { list }),
        "1",
        [this, files = std::move(files)](const i32 button, const string& input) -> void {
        if (button != 0) {
            return;
        }

        static constexpr string_view SPACES = " \t\r\n";
        string_view text = input;
        text.remove_prefix(min(text.find_first_not_of(SPACES), text.size()));

        if (const usize end = text.find_last_not_of(SPACES); end != string_view::npos) {
            text = text.substr(0, end + 1);
        }

        usize number = 0;
        const char* const last = text.data() + text.size();
        const auto [end, error] = std::from_chars(text.data(), last, number);

        if (error != std::errc{} || end != last || number == 0 || number > files.size()) {
            dialogs.message(translate("Invalid archive number."));
            return;
        }

        openArchive(files[number - 1].path);
    }
    );
}

void App::applyImport(vector<ImportedFile> files) {
    clear();
    unordered_set<fs::path::string_type> listed;
    listed.reserve(files.size());
    assets.reserve(files.size());

    for (ImportedFile& file : files) {
        if (listed.insert(file.path.native()).second) {
            string text = rowText(pathToUtf8(file.display, encoding()));
            assets.push_back(
                { .path = std::move(file.path),
                  .relative = std::move(file.relative),
                  .display = std::move(file.display),
                  .label = std::move(text) }
            );
        }
    }
}

void App::installArchiveIndex(ArchiveIndex index) {
    erase_if(index.files, [this](const ArchiveFile& file) -> bool { return removedEntries.contains(file.index); });
    archiveFiles = std::move(index.files);

    for (ArchiveFile& file : archiveFiles) {
        file.path = rowText(std::move(file.path));
    }

    if (index.skipped > 0) {
        dialogs.message(translated(
            "{} entries were skipped, their names aren't valid {}. Pick another encoding in the encoding selector.",
            { std::to_string(index.skipped), encodings()[static_cast<usize>(encodingIndex)].name }
        ));
    }
}

void App::openArchive(const fs::path& path) {
    struct Opened {
        ArchiveIndex index;
        ArchivePtr archive;
    };

    tasks.run([path, chosen = encoding()] -> Result<Opened> {
        auto opened = openArchiveFile(path);

        if (!opened) {
            return Err(opened.error());
        }

        ArchiveIndex index = indexArchive(opened->get(), chosen);
        return Opened{ .index = std::move(index), .archive = std::move(*opened) };
    }, [this, path](Result<Opened> opened) -> void {
        if (!opened) {
            dialogs.message(opened.error());
            return;
        }

        clear();
        state = State::DecryptArchive;
        archive = std::move(opened->archive);
        archivePath = path;
        installArchiveIndex(std::move(opened->index));
    });
}

void App::changeEncoding(const i32 index) {
    encodingIndex = index;

    if (outputDirPath) {
        outputDir = pathToUtf8(*outputDirPath, encoding());
    }

    for (Asset& asset : assets) {
        asset.label = rowText(pathToUtf8(asset.display, encoding()));
    }

    if (!archive) {
        return;
    }

    unordered_set<usize> selected;

    for (const usize row : selectedRows()) {
        selected.insert(archiveFiles[row].index);
    }

    tasks.run([raw = archive.get(), chosen = encoding()] -> Result<ArchiveIndex> {
        return indexArchive(raw, chosen);
    }, [this, selected = std::move(selected)](Result<ArchiveIndex> result) -> void {
        if (!result) {
            dialogs.message(result.error());
            return;
        }

        selection.Clear();
        currentRow = -1;
        installArchiveIndex(std::move(*result));

        for (usize row = 0; row < archiveFiles.size(); row++) {
            if (selected.contains(archiveFiles[row].index)) {
                selection.SetItemSelected(static_cast<ImGuiID>(row), true);
            }
        }

        showMessage({});
    });
}
