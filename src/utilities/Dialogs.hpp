#pragma once

#include "Aliases.hpp"

/// The native choosers. Empty when the user cancels.
[[nodiscard]] auto pickFile(const char* title) -> optional<fs::path>;
[[nodiscard]] auto pickFiles(const char* title) -> vector<fs::path>;
[[nodiscard]] auto pickFolder(const char* title) -> optional<fs::path>;

class Dialogs {
   public:
    /// `button` is the index of the pressed button, or -1 if the dialog was dismissed.
    using Answer = function<void(i32 button, const string& input)>;

    void message(string text);
    void choice(string text, vector<string> buttons, Answer onAnswer);
    /// Buttons are `OK` (0) and `Cancel` (1).
    void input(string text, string initial, Answer onAnswer);

    [[nodiscard]] auto open() const -> bool { return !queue.empty(); }

    void draw();

   private:
    void answer(i32 button);

    struct Dialog {
        Answer onAnswer;
        string text;
        string value;
        vector<string> buttons;
        bool hasInput;
    };

    deque<Dialog> queue;
};
