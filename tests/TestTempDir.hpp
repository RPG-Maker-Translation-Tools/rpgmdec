#pragma once

#include "Aliases.hpp"
#include "Utils.hpp"

#include <gtest/gtest.h>

class TempDir {
   public:
    TempDir() {
        static std::atomic<u64> counter{ 0 };
        static const u64 runId = static_cast<u64>(chrono::steady_clock::now().time_since_epoch().count());
        path_ = fs::temp_directory_path() / ("rpgmdec_test_" + std::to_string(runId) + "_" +
                                             std::to_string(counter.fetch_add(1, std::memory_order_relaxed)));
        fs::remove_all(path_);
        fs::create_directories(path_);
    }

    ~TempDir() {
        error_code error;
        fs::remove_all(path_, error);
    }

    TempDir(const TempDir&) = delete;
    auto operator=(const TempDir&) -> TempDir& = delete;

    [[nodiscard]] auto path() const -> const fs::path& { return path_; }

    [[nodiscard]] auto file(const fs::path& relative) const -> fs::path { return path_ / relative; }

   private:
    fs::path path_;
};

[[nodiscard]] inline auto makePattern(const usize size, const u8 seed = 0x5Au) -> vector<u8> {
    vector<u8> data(size);

    for (usize index = 0; index < size; index++) {
        data[index] = static_cast<u8>((index * 131u + seed) & 0xFFu);
    }

    return data;
}

inline void writeTestFile(const fs::path& path, const span<const u8> data) {
    auto file = createWithParents(path);
    ASSERT_TRUE(file.has_value()) << file.error();
    ASSERT_TRUE(writeChunk(file->get(), data).has_value());
    ASSERT_TRUE(closeFile(std::move(*file)).has_value());
}

inline void writeTestText(const fs::path& path, const string_view text) {
    writeTestFile(path, { reinterpret_cast<const u8*>(text.data()), text.size() });
}
