#pragma once

#include "Aliases.hpp"

class ImageView {
   public:
    ImageView() = default;
    ImageView(const ImageView&) = delete;
    auto operator=(const ImageView&) -> ImageView& = delete;

    ~ImageView() { clear(); }

    [[nodiscard]] auto set(span<const u8> pixels, u32 pictureWidth, u32 pictureHeight) -> Result<void>;
    void clear();

    [[nodiscard]] auto empty() const -> bool { return texture == 0; }

    [[nodiscard]] auto id() const -> u32 { return texture; }

    void draw();

   private:
    struct Zoom {
        f32 scale;
        i32 offsetX;
        i32 offsetY;
    };

    void applyFilter() const;

    Zoom view{ .scale = 1.0F, .offsetX = 0, .offsetY = 0 };
    bool bilinear = false;
    u32 texture = 0;
    i32 width = 0;
    i32 height = 0;
};