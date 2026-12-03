#include "ImageView.hpp"

#include "I18n.hpp"
#include "imgui.h"

#include <GLFW/glfw3.h>

namespace {
constexpr f32 MIN_ZOOM = 0.1F;
constexpr f32 MAX_ZOOM = 16.0F;
constexpr f32 ZOOM_STEP = 1.25F;
constexpr usize MAX_PREVIEW_BYTES = usize{ 256 } * 1024 * 1024;

auto maxZoom(const i32 width, const i32 height) -> f32 {
    const auto pixels = static_cast<f32>(max<i64>(i64{ width } * height, 1));
    return min(sqrtf(static_cast<f32>(MAX_PREVIEW_BYTES / 4.) / pixels), MAX_ZOOM);
}
}  // namespace

auto ImageView::set(const span<const u8> pixels, const u32 pictureWidth, const u32 pictureHeight) -> Result<void> {
    GLint limit = 0;
    glGetIntegerv(GL_MAX_TEXTURE_SIZE, &limit);

    if (std::cmp_greater(pictureWidth, limit) || std::cmp_greater(pictureHeight, limit)) {
        return Err(translate("This image is too large to preview."));
    }

    clear();
    glGenTextures(1, &texture);
    glBindTexture(GL_TEXTURE_2D, texture);
    applyFilter();
    glPixelStorei(GL_UNPACK_ROW_LENGTH, 0);
    glTexImage2D(
        GL_TEXTURE_2D,
        0,
        GL_RGBA,
        static_cast<GLsizei>(pictureWidth),
        static_cast<GLsizei>(pictureHeight),
        0,
        GL_RGBA,
        GL_UNSIGNED_BYTE,
        pixels.data()
    );

    width = static_cast<i32>(pictureWidth);
    height = static_cast<i32>(pictureHeight);
    view = { .scale = 1.0F, .offsetX = 0, .offsetY = 0 };
    return {};
}

void ImageView::applyFilter() const {
    const GLint filter = bilinear ? GL_LINEAR : GL_NEAREST;
    glBindTexture(GL_TEXTURE_2D, texture);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, filter);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, filter);
}

void ImageView::clear() {
    if (texture != 0) {
        glDeleteTextures(1, &texture);
        texture = 0;
    }
}

void ImageView::draw() {
    const ImVec2 origin = ImGui::GetCursorScreenPos();
    const ImVec2 size = ImGui::GetContentRegionAvail();

    if (empty() || size.x <= 0.0F || size.y <= 0.0F) {
        return;
    }

    ImGui::SetNextItemAllowOverlap();
    ImGui::InvisibleButton("##picture", size);
    ImGui::SetItemKeyOwner(ImGuiKey_MouseWheelY);
    const ImGuiIO& guiIO = ImGui::GetIO();

    if (ImGui::IsItemActive()) {
        view.offsetX += static_cast<i32>(guiIO.MouseDelta.x);
        view.offsetY += static_cast<i32>(guiIO.MouseDelta.y);
    }

    if (ImGui::IsItemHovered() && guiIO.MouseWheel != 0.0F) {
        const f32 oldScale = view.scale;
        f32 scale = oldScale * (guiIO.MouseWheel > 0.0F ? ZOOM_STEP : 1.0F / ZOOM_STEP);
        scale = clamp(scale, MIN_ZOOM, max(maxZoom(width, height), MIN_ZOOM));

        if (scale >= 0.99F && scale <= 1.01F) {
            scale = 1.0F;
        }

        const f32 ratio = scale / oldScale;
        const f32 mouseX = guiIO.MousePos.x - origin.x;
        const f32 mouseY = guiIO.MousePos.y - origin.y;
        view = {
            .scale = scale,
            .offsetX = static_cast<i32>(fma(mouseX - static_cast<f32>(view.offsetX), -ratio, mouseX)),
            .offsetY = static_cast<i32>(fma(mouseY - static_cast<f32>(view.offsetY), -ratio, mouseY)),
        };
    }

    const ImVec2 first{ origin.x + static_cast<f32>(view.offsetX), origin.y + static_cast<f32>(view.offsetY) };
    const ImVec2 last{ first.x + static_cast<f32>(max(static_cast<i32>(static_cast<f32>(width) * view.scale), 1)),
                       first.y + static_cast<f32>(max(static_cast<i32>(static_cast<f32>(height) * view.scale), 1)) };
    ImDrawList& drawList = *ImGui::GetWindowDrawList();
    drawList.PushClipRect(origin, { origin.x + size.x, origin.y + size.y }, true);
    // The OpenGL backend binds its own sampler, overriding glTexParameteri; ask it to use the texture's filter.
    const ImGuiPlatformIO& platformIO = ImGui::GetPlatformIO();
    drawList.AddCallback(platformIO.DrawCallback_SetSamplerFromTex, nullptr);
    drawList.AddImage(static_cast<ImTextureID>(texture), first, last);
    drawList.AddCallback(platformIO.DrawCallback_ResetRenderState, nullptr);
    drawList.AddRect({ first.x - 1.0F, first.y - 1.0F }, { last.x + 1.0F, last.y + 1.0F }, IM_COL32(255, 0, 255, 200));
    drawList.PopClipRect();

    const i32 pixelX = static_cast<i32>(floorf((guiIO.MousePos.x - first.x) / view.scale));
    const i32 pixelY = static_cast<i32>(floorf((guiIO.MousePos.y - first.y) / view.scale));
    const bool onPixel = ImGui::IsItemHovered() && pixelX >= 0 && pixelY >= 0 && pixelX < width && pixelY < height;
    ImGui::SetCursorScreenPos({ origin.x + 6.0F, origin.y + 4.0F });
    ImGui::Text("%d x %d | %d%%", width, height, static_cast<i32>(roundf(view.scale * 100.0F)));

    if (onPixel) {
        ImGui::SetCursorScreenPos({ origin.x + 6.0F, ImGui::GetCursorScreenPos().y });
        ImGui::Text("%d, %d", pixelX, pixelY);
    }

    const char* const nearestLabel = translate("Nearest");
    const char* const bilinearLabel = translate("Bilinear");
    const char* const labels[] = { nearestLabel, bilinearLabel };
    int mode = bilinear ? 1 : 0;
    ImGui::SetCursorScreenPos({ origin.x + size.x - 110.0F, origin.y + 4.0F });
    ImGui::SetNextItemWidth(104.0F);

    if (ImGui::Combo("##sampling", &mode, labels, 2)) {
        bilinear = mode == 1;
        applyFilter();
    }
}