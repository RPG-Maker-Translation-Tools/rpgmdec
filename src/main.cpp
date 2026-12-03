#include "App.hpp"
#include "Window.hpp"
#include "imgui.h"

#include <GLFW/glfw3.h>

namespace {
/// ImGui needs a few frames to settle after an event.
constexpr i32 SETTLE_FRAMES = 3;

// Always UTF-8 for C formats and conversions, which avoids locale issues.
auto initLocale() -> bool {
    std::setlocale(LC_ALL, "C");

#ifdef _WIN32
    static constexpr array<const char*, 1> UTF8_LOCALES = { ".UTF-8" };
#else
    static constexpr array<const char*, 2> UTF8_LOCALES = { "C.UTF-8", "en_US.UTF-8" };
#endif

    return ranges::any_of(UTF8_LOCALES, [](const char* const name) -> bool {
        return std::setlocale(LC_CTYPE, name) != nullptr;
    });
}
}  // namespace

#ifndef _MSC_VER
// Avoid pulling libc++abi's 130 KB cxa_demangle.cpp.obj just for std::terminate's abort message.
extern "C" auto __cxa_demangle(const char*, char*, usize*, i32* const status) -> char* {
    if (status != nullptr) {
        *status = -2;
    }

    return nullptr;
}
#endif

auto main() -> i32 {
    if (!initLocale()) {
        std::fprintf(stderr, "No UTF-8 locale is available on this system.\n");
        return EXIT_FAILURE;
    }

    Window window;

    if (window.handle() == nullptr) {
        return 1;
    }

    App app;
    app.attach(window.handle());
    i32 frames = SETTLE_FRAMES;

    while (glfwWindowShouldClose(window.handle()) == GLFW_FALSE && !app.quitRequested()) {
        if (frames > 0) {
            glfwPollEvents();
            --frames;
        } else {
            // Idle until input. Playback, workers and a blinking text cursor need frames of their own.
            if (app.animating()) {
                glfwWaitEventsTimeout(0.05);
            } else if (ImGui::GetIO().WantTextInput) {
                glfwWaitEventsTimeout(0.25);
            } else {
                glfwWaitEvents();
            }

            frames = SETTLE_FRAMES - 1;
        }

        app.update();

        if (glfwGetWindowAttrib(window.handle(), GLFW_ICONIFIED) != 0) {
            frames = 0;
            continue;
        }

        window.frame([&] -> void { app.draw(); });
    }

    return 0;
}
