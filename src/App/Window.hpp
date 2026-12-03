#pragma once

#include "Aliases.hpp"
#include "Logo256.hpp"
#include "Logo32.hpp"
#include "Utils.hpp"
#include "imgui.h"
#include "imgui_impl_glfw.h"
#include "imgui_impl_opengl3.h"
#include "stb_image.h"

#include <GLFW/glfw3.h>

class Window {
   public:
    Window() {
        glfwSetErrorCallback([](const i32 code, const char* const description) -> void {
            std::fprintf(stderr, "GLFW error %d: %s\n", code, description);
        });

        if (glfwInit() == GLFW_FALSE) {
            return;
        }

        glfwWindowHint(GLFW_CONTEXT_VERSION_MAJOR, 3);
        glfwWindowHint(GLFW_CONTEXT_VERSION_MINOR, 0);
        glfwWindowHint(GLFW_SCALE_TO_MONITOR, GLFW_TRUE);
        window = glfwCreateWindow(1024, 720, "RPGMDec", nullptr, nullptr);

        if (window == nullptr) {
            return;
        }

#if GLFW_VERSION_MAJOR > 3 || GLFW_VERSION_MINOR >= 4
        if (glfwGetPlatform() != GLFW_PLATFORM_WAYLAND)
#endif
        {
            i32 w32 = 0;
            i32 h32 = 0;
            i32 w256 = 0;
            i32 h256 = 0;
            u8* const p32 =
                stbi_load_from_memory(LOGO_32PX, static_cast<i32>(sizeof(LOGO_32PX)), &w32, &h32, nullptr, 4);
            u8* const p256 =
                stbi_load_from_memory(LOGO_256PX, static_cast<i32>(sizeof(LOGO_256PX)), &w256, &h256, nullptr, 4);
            array<GLFWimage, 2> icons{};
            i32 iconCount = 0;

            if (p32 != nullptr) {
                icons[static_cast<usize>(iconCount++)] = { .width = w32, .height = h32, .pixels = p32 };
            }

            if (p256 != nullptr) {
                icons[static_cast<usize>(iconCount++)] = { .width = w256, .height = h256, .pixels = p256 };
            }

            if (iconCount > 0) {
                glfwSetWindowIcon(window, iconCount, icons.data());
            }

            stbi_image_free(p32);
            stbi_image_free(p256);
        }

        glfwMakeContextCurrent(window);
        glfwSwapInterval(1);

        IMGUI_CHECKVERSION();
        ImGui::CreateContext();
        ImGuiIO& guiIO = ImGui::GetIO();
        guiIO.IniFilename = nullptr;
        guiIO.ConfigFlags |= ImGuiConfigFlags_NavEnableKeyboard;
        ImGui::StyleColorsDark();

        f32 scale = 1.0F;
        glfwGetWindowContentScale(window, &scale, nullptr);
        ImGui::GetStyle().ScaleAllSizes(scale);
        ImGui::GetStyle().FontScaleDpi = scale;
        loadFonts();

        ImGui_ImplGlfw_InitForOpenGL(window, true);
        ImGui_ImplOpenGL3_Init("#version 130");
    }

    Window(const Window&) = delete;
    auto operator=(const Window&) -> Window& = delete;

    ~Window() {
        if (window != nullptr) {
            ImGui_ImplOpenGL3_Shutdown();
            ImGui_ImplGlfw_Shutdown();
            ImGui::DestroyContext();
            glfwDestroyWindow(window);
        }

        glfwTerminate();
    }

    [[nodiscard]] auto handle() const -> GLFWwindow* { return window; }

    template <class Draw>
    void frame(Draw draw) {
        ImGui_ImplOpenGL3_NewFrame();
        ImGui_ImplGlfw_NewFrame();
        ImGui::NewFrame();
        draw();
        ImGui::Render();

        i32 width = 0;
        i32 height = 0;
        glfwGetFramebufferSize(window, &width, &height);
        glViewport(0, 0, width, height);
        glClear(GL_COLOR_BUFFER_BIT);
        ImGui_ImplOpenGL3_RenderDrawData(ImGui::GetDrawData());
        glfwSwapBuffers(window);
    }

   private:
    GLFWwindow* window = nullptr;
};
