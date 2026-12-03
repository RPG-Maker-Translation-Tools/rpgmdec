#include "Dialogs.hpp"

#include "I18n.hpp"
#include "Utils.hpp"
#include "imgui.h"
#include "imgui_stdlib.h"
#include "tinyfiledialogs.h"

namespace {
auto homeDir() -> string {
#ifdef _WIN32
    const wchar_t* const home = _wgetenv(L"USERPROFILE");
#else
    const char* const home = getenv("HOME");
#endif
    return home == nullptr ? string{} : pathToUtf8(fs::path{ home } / "");
}
}  // namespace

auto pickFile(const char* const title) -> optional<fs::path> {
    const string home = homeDir();
    const char* const file = tinyfd_openFileDialog(title, home.c_str(), 0, nullptr, nullptr, 0);
    return file == nullptr ? nullopt : optional{ pathFromOsBytes(file) };
}

auto pickFiles(const char* const title) -> vector<fs::path> {
    const string home = homeDir();
    const char* const raw = tinyfd_openFileDialog(title, home.c_str(), 0, nullptr, nullptr, 1);

    if (raw == nullptr) {
        return {};
    }

    vector<fs::path> paths;

    for (const auto part : string_view{ raw } | views::split('|')) {
        if (!part.empty()) {
            paths.push_back(pathFromOsBytes(string_view{ part }));
        }
    }

    return paths;
}

auto pickFolder(const char* const title) -> optional<fs::path> {
    const string home = homeDir();
    const char* const dir = tinyfd_selectFolderDialog(title, home.c_str());
    return dir == nullptr ? nullopt : optional{ pathFromOsBytes(dir) };
}

void Dialogs::message(string text) {
    queue.push_back(
        { .onAnswer = {}, .text = std::move(text), .value = {}, .buttons = { translate("OK") }, .hasInput = false }
    );
}

void Dialogs::choice(string text, vector<string> buttons, Answer onAnswer) {
    queue.push_back(
        { .onAnswer = std::move(onAnswer),
          .text = std::move(text),
          .value = {},
          .buttons = std::move(buttons),
          .hasInput = false }
    );
}

void Dialogs::input(string text, string initial, Answer onAnswer) {
    queue.push_back(
        { .onAnswer = std::move(onAnswer),
          .text = std::move(text),
          .value = std::move(initial),
          .buttons = { translate("OK"), translate("Cancel") },
          .hasInput = true }
    );
}

void Dialogs::answer(const i32 button) {
    // Taken out first: the answer may queue the next dialog.
    const Dialog answered = std::move(queue.front());
    queue.pop_front();

    if (answered.onAnswer) {
        answered.onAnswer(button, answered.value);
    }
}

void Dialogs::draw() {
    if (queue.empty()) {
        return;
    }

    static constexpr const char* TITLE = "RPGMDec###dialog";
    Dialog& dialog = queue.front();

    if (!ImGui::IsPopupOpen(TITLE)) {
        ImGui::OpenPopup(TITLE);
    }

    const ImGuiViewport& viewport = *ImGui::GetMainViewport();
    ImGui::SetNextWindowPos(viewport.GetCenter(), ImGuiCond_Appearing, { 0.5F, 0.5F });

    if (!ImGui::BeginPopupModal(TITLE, nullptr, ImGuiWindowFlags_AlwaysAutoResize)) {
        return;
    }

    ImGui::PushTextWrapPos(viewport.Size.x * 0.7F);
    ImGui::TextUnformatted(dialog.text.c_str(), dialog.text.c_str() + dialog.text.size());
    ImGui::PopTextWrapPos();

    i32 pressed = -2;

    if (dialog.hasInput) {
        if (ImGui::IsWindowAppearing()) {
            ImGui::SetKeyboardFocusHere();
        }

        ImGui::SetNextItemWidth(ImGui::GetFontSize() * 24.0F);

        if (ImGui::InputText("##value", &dialog.value, ImGuiInputTextFlags_EnterReturnsTrue)) {
            pressed = 0;
        }
    }

    for (i32 index = 0; std::cmp_less(index, dialog.buttons.size()); index++) {
        if (index != 0) {
            ImGui::SameLine();
        }

        ImGui::PushID(index);

        if (ImGui::Button(dialog.buttons[static_cast<usize>(index)].c_str())) {
            pressed = index;
        }

        ImGui::PopID();
    }

    if (ImGui::IsKeyPressed(ImGuiKey_Escape)) {
        pressed = -1;
    }

    if (pressed != -2) {
        ImGui::CloseCurrentPopup();
        answer(pressed);
    }

    ImGui::EndPopup();
}
