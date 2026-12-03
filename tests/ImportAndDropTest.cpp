#include "Crypto.hpp"
#include "TestTempDir.hpp"

TEST(DropPathTest, DecodesValidFileUrisAndPlainPaths) {
    const auto plain = decodeDropPath("C:/Games/data.rgss3a");
    ASSERT_TRUE(plain.has_value());
    EXPECT_EQ(*plain, fs::path{ "C:/Games/data.rgss3a" });

#ifdef _WIN32
    const auto driveSlash = decodeDropPath("file:///C:/Games/My%20Game/data.rgss3a");
    ASSERT_TRUE(driveSlash.has_value());
    EXPECT_EQ(*driveSlash, fs::path{ "C:/Games/My Game/data.rgss3a" });

    const auto localhost = decodeDropPath("file://localhost/C:/Games/test.png");
    ASSERT_TRUE(localhost.has_value());
    EXPECT_EQ(*localhost, fs::path{ "C:/Games/test.png" });

    const auto utf8 = decodeDropPath("file:///C:/%E5%8B%87%E8%80%85.png");
    ASSERT_TRUE(utf8.has_value());
    EXPECT_EQ(*utf8, fs::path{ reinterpret_cast<const char8_t*>("C:/勇者.png") });
#else
    const auto unixUri = decodeDropPath("file:///tmp/My%20Game/data.rgss3a");
    ASSERT_TRUE(unixUri.has_value());
    EXPECT_EQ(*unixUri, fs::path{ "/tmp/My Game/data.rgss3a" });
#endif
}

TEST(DropPathTest, RejectsInvalidUris) {
    EXPECT_FALSE(decodeDropPath("").has_value());
    EXPECT_FALSE(decodeDropPath("http://example.com/a.png").has_value());
    EXPECT_FALSE(decodeDropPath("file://server/share/a.png").has_value());
    EXPECT_FALSE(decodeDropPath("file://localhost").has_value());
    EXPECT_FALSE(decodeDropPath("file:///C:/a%2").has_value());
    EXPECT_FALSE(decodeDropPath("file:///C:/a%").has_value());
    EXPECT_FALSE(decodeDropPath("file:///C:/a%ZZ").has_value());
    EXPECT_FALSE(decodeDropPath("file:///C:/a%00b.png").has_value());
#ifdef _WIN32
    EXPECT_FALSE(decodeDropPath("file:///C:/%FF%FE.png").has_value());
#endif
}

TEST(DropPathTest, DroppedPathsSplitsLinesAndRejectsBadEntries) {
    const auto crlf = droppedPaths("C:/a.png\r\nC:/b.png\r\n");
    ASSERT_TRUE(crlf.has_value());
    ASSERT_EQ(crlf->size(), 2u);
    EXPECT_EQ((*crlf)[0], fs::path{ "C:/a.png" });
    EXPECT_EQ((*crlf)[1], fs::path{ "C:/b.png" });

    const auto lf = droppedPaths("C:/a.png\nC:/b.png");
    ASSERT_TRUE(lf.has_value());
    ASSERT_EQ(lf->size(), 2u);

    EXPECT_FALSE(droppedPaths("").has_value());
    EXPECT_FALSE(droppedPaths("C:/a.png\nhttp://bad.com/x.png").has_value());
}

TEST(ImportTest, EncryptArchiveFiltersToAllowedSubtrees) {
    TempDir tmp;
    const fs::path root = tmp.file("Game");
    writeTestText(root / "Graphics/Pictures/hero.png", "1");
    writeTestText(root / "Audio/BGM/theme.ogg", "2");
    writeTestText(root / "Data/Map001.rvdata2", "3");
    writeTestText(root / "Fonts/game.ttf", "4");
    writeTestText(root / "README.txt", "5");
    writeTestText(root / "stray.png", "6");

    const array<fs::path, 1> roots{ root };
    const auto collected = collectFiles(roots, State::EncryptArchive);
    ASSERT_TRUE(collected.has_value()) << collected.error();
    EXPECT_EQ(collected->size(), 4u);

    for (const ImportedFile& item : *collected) {
        const string rel = item.relative.generic_string();
        EXPECT_TRUE(
            rel.starts_with("Graphics/") || rel.starts_with("Audio/") || rel.starts_with("Data/") ||
            rel.starts_with("Fonts/")
        ) << rel;
    }

    const array<fs::path, 1> directWithSlash{ root / "Graphics/" };
    const auto directCollected = collectFiles(directWithSlash, State::EncryptArchive);
    ASSERT_TRUE(directCollected.has_value()) << directCollected.error();
    ASSERT_EQ(directCollected->size(), 1u);
    EXPECT_EQ(directCollected->front().relative.generic_string(), "Graphics/Pictures/hero.png");
}

TEST(ImportTest, AssetStatesPreserveRelativeForFoldersAndFlattenSingleFiles) {
    TempDir tmp;
    const fs::path root = tmp.file("Assets");
    const fs::path nested = root / "sub/hero.rpgmvp";
    writeTestText(nested, "1");

    const array<fs::path, 1> folderDrop{ root };
    const auto folderRes = collectFiles(folderDrop, State::DecryptAsset);
    ASSERT_TRUE(folderRes.has_value());
    ASSERT_EQ(folderRes->size(), 1u);
    EXPECT_EQ(folderRes->front().relative, fs::path{ "sub/hero.rpgmvp" });

    const array<fs::path, 1> fileDrop{ nested };
    const auto fileRes = collectFiles(fileDrop, State::DecryptAsset);
    ASSERT_TRUE(fileRes.has_value());
    ASSERT_EQ(fileRes->size(), 1u);
    EXPECT_EQ(fileRes->front().relative, fs::path{ "hero.rpgmvp" });

    EXPECT_FALSE(importedFile(root / "sub/hero.txt", root, State::EncryptAsset).has_value());
}

TEST(FileSystemUtilsTest, CreateWithParentsCreatesNestedAndRefusesOverwrite) {
    TempDir tmp;
    const fs::path target = tmp.file("a/b/c/file.bin");

    {
        auto file = createWithParents(target);
        ASSERT_TRUE(file.has_value()) << file.error();
        ASSERT_TRUE(writeChunk(file->get(), { reinterpret_cast<const u8*>("FIRST"), 5 }).has_value());
        ASSERT_TRUE(closeFile(std::move(*file)).has_value());
    }

    EXPECT_FALSE(createWithParents(target).has_value());
    EXPECT_EQ(*readFile(target), (vector<u8>{ 'F', 'I', 'R', 'S', 'T' }));
}

TEST(FileSystemUtilsTest, WalkFilesRecursesAndSkipsLinks) {
    TempDir tmp;
    const fs::path root = tmp.file("walk");
    const fs::path outside = tmp.file("outside");
    writeTestText(root / "a.txt", "a");
    writeTestText(root / "sub/b.txt", "b");
    writeTestText(outside / "secret.txt", "secret");

#ifdef _WIN32
    fs::path linkPath = root / "junction";
    fs::path targetPath = outside;
    const string cmd = "cmd /c mklink /J \"" + linkPath.make_preferred().string() + "\" \"" +
                       targetPath.make_preferred().string() + "\" >nul 2>&1";
    ASSERT_EQ(std::system(cmd.c_str()), 0);
#else
    const fs::path linkPath = root / "symlink";
    fs::create_directory_symlink(outside, linkPath);
#endif

    vector<fs::path> files;
    ASSERT_TRUE(walkFiles(root, files).has_value());

    error_code rmErr;
    fs::remove(linkPath, rmErr);

    EXPECT_EQ(files.size(), 2u);
    for (const fs::path& file : files) {
        EXPECT_NE(file.filename(), "secret.txt");
    }
}
