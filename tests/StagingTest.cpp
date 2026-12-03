#include "TestTempDir.hpp"
#include "Utils.hpp"

TEST(StagingTest, RemovesNewlyCreatedDirectoryOnFailure) {
    TempDir tmp;
    const fs::path output = tmp.file("new-output");

    const auto res = runStagedOutput(output, [](const fs::path& dir) -> Result<void> {
        writeTestText(dir / "partial.txt", "partial");
        return Err(string{ "boom" });
    });

    EXPECT_FALSE(res.has_value());
    EXPECT_EQ(res.error(), "boom");
    EXPECT_FALSE(fs::exists(output));
}

TEST(StagingTest, PreservesPreExistingDirectoryAndFilesOnFailure) {
    TempDir tmp;
    const fs::path output = tmp.file("existing-output");
    writeTestText(output / "prior.txt", "keep");

    const auto res = runStagedOutput(output, [](const fs::path&) -> Result<void> { return Err(string{ "boom" }); });

    EXPECT_FALSE(res.has_value());
    EXPECT_EQ(res.error(), "boom");
    EXPECT_TRUE(fs::exists(output));
    const auto prior = readFile(output / "prior.txt");
    ASSERT_TRUE(prior.has_value());
    EXPECT_EQ(string(prior->begin(), prior->end()), "keep");
}

TEST(StagingTest, HandlesBadAllocWithSameCleanupRule) {
    TempDir tmp;
    const fs::path newDir = tmp.file("oom-new");
    const auto resNew = runStagedOutput(newDir, [](const fs::path& dir) -> Result<void> {
        writeTestText(dir / "partial.txt", "partial");
        throw std::bad_alloc{};
    });
    EXPECT_FALSE(resNew.has_value());
    EXPECT_FALSE(fs::exists(newDir));

    const fs::path existingDir = tmp.file("oom-existing");
    writeTestText(existingDir / "prior.txt", "keep");
    const auto resExisting =
        runStagedOutput(existingDir, [](const fs::path&) -> Result<void> { throw std::bad_alloc{}; });
    EXPECT_FALSE(resExisting.has_value());
    EXPECT_TRUE(fs::exists(existingDir / "prior.txt"));
}

TEST(StagingTest, ReturnsOutputPathOnSuccess) {
    TempDir tmp;
    const fs::path output = tmp.file("ok-output");

    const auto res = runStagedOutput(output, [](const fs::path& dir) -> Result<void> {
        writeTestText(dir / "done.txt", "ok");
        return {};
    });

    ASSERT_TRUE(res.has_value());
    EXPECT_EQ(*res, output);
    EXPECT_TRUE(fs::exists(output / "done.txt"));
}
