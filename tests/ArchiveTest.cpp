#include "Crypto.hpp"
#include "TestTempDir.hpp"

#include "rpgmard/rpgmard.h"

#ifdef _WIN32
#include <windows.h>
#endif

namespace {
void writeRawArchive(const fs::path& output, const span<const pair<string, vector<u8>>> entries, const bool vxace) {
    struct EntryCtx {
        const vector<u8>* data;
        usize offset = 0;
    };

    vector<EntryCtx> contexts;
    contexts.reserve(entries.size());
    vector<RpgmardStreamEntry> raw;
    raw.reserve(entries.size());

    const auto readCb = [](void* const ctx, u8* const buf, const usize len) -> usize {
        auto* const state = static_cast<EntryCtx*>(ctx);
        const usize left = state->data->size() - state->offset;
        const usize take = min(left, len);
        std::memcpy(buf, state->data->data() + state->offset, take);
        state->offset += take;
        return take;
    };

    for (const auto& [name, data] : entries) {
        contexts.push_back({ .data = &data });
        raw.push_back(
            {
                .path = bytesOf(name),
                .path_len = name.size(),
                .size = static_cast<u32>(data.size()),
                .reader = { .context = &contexts.back(), .read = readCb },
            }
        );
    }

    auto outFile = createWithParents(output);
    ASSERT_TRUE(outFile.has_value()) << outFile.error();

    const auto writeCb = [](void* const ctx, const u8* const buf, const usize len) -> usize {
        auto* const file = static_cast<FILE*>(ctx);
        return writeChunk(file, { buf, len }).has_value() ? len : SIZE_MAX;
    };

    const RpgmardStatus status = rpgmard_encrypt_stream(
        raw.data(),
        raw.size(),
        vxace ? RPGMARD_ENGINE_VXACE : RPGMARD_ENGINE_OLDER,
        RpgmardWriter{ .context = outFile->get(), .write = writeCb }
    );
    ASSERT_EQ(status, RPGMARD_STATUS_OK);
    ASSERT_TRUE(closeFile(std::move(*outFile)).has_value());
}
}  // namespace

TEST(ArchivePathSafetyTest, IsContainedAcceptsSafeAndRejectsEscaping) {
    EXPECT_TRUE(isContained("Graphics/Pictures/hero.png"));
    EXPECT_TRUE(isContained("Data/Map001.rvdata2"));
    EXPECT_TRUE(isContained("file.txt"));

    EXPECT_FALSE(isContained(".."));
    EXPECT_FALSE(isContained("../secret.txt"));
    EXPECT_FALSE(isContained("a/../../b"));
    EXPECT_FALSE(isContained("/etc/passwd"));
#ifdef _WIN32
    EXPECT_FALSE(isContained("C:/Windows/System32/cmd.exe"));
#endif
}

TEST(ArchivePathSafetyTest, CheckDuplicateOutputsDetectsNormalizedAndCaseCollisions) {
    const vector<string> exactDup{ "Data/a.png", "Data/a.png" };
    EXPECT_FALSE(checkDuplicateOutputs(exactDup).has_value());

    const vector<string> normDup{ "Data/./a.png", "Data/sub/../a.png" };
    EXPECT_FALSE(checkDuplicateOutputs(normDup).has_value());

    const vector<string> distinct{ "Audio/A.ogg", "Audio/B.ogg" };
    EXPECT_TRUE(checkDuplicateOutputs(distinct).has_value());

#ifdef _WIN32
    const vector<string> caseDup{ "Audio/A.ogg", "audio/a.ogg" };
    EXPECT_FALSE(checkDuplicateOutputs(caseDup).has_value());
#endif
}

TEST(ArchivePathSafetyTest, WriteArchiveEntriesRejectsTraversalBeforeCreatingFiles) {
    TempDir tmp;
    const fs::path archivePath = tmp.file("evil.rgss3a");
    const vector<pair<string, vector<u8>>> entries{
        { "Data\\good.bin", makePattern(16, 1) },
        { "..\\escape.bin", makePattern(16, 2) },
    };
    writeRawArchive(archivePath, entries, true);

    const auto opened = openArchiveFile(archivePath);
    ASSERT_TRUE(opened.has_value()) << opened.error();
    const ArchiveIndex index = indexArchive(opened->get(), TextEncoding::Utf8);
    ASSERT_EQ(index.files.size(), 2u);

    const fs::path outDir = tmp.file("out");
    const auto res = writeArchiveEntries(opened->get(), index.files, outDir);
    EXPECT_FALSE(res.has_value());
    EXPECT_FALSE(fs::exists(outDir / "Data/good.bin"));
    EXPECT_FALSE(fs::exists(tmp.file("escape.bin")));
}

TEST(ArchivePathSafetyTest, WriteArchiveEntriesDoesNotOverwriteExistingFile) {
    TempDir tmp;
    const fs::path archivePath = tmp.file("test.rgss3a");
    const vector<pair<string, vector<u8>>> entries{
        { "Data\\test.bin", makePattern(32, 3) },
    };
    writeRawArchive(archivePath, entries, true);

    const auto opened = openArchiveFile(archivePath);
    ASSERT_TRUE(opened.has_value());
    const ArchiveIndex index = indexArchive(opened->get(), TextEncoding::Utf8);
    ASSERT_EQ(index.files.size(), 1u);

    const fs::path outDir = tmp.file("out");
    writeTestText(outDir / "Data/test.bin", "KEEP");

    const auto res = writeArchiveEntries(opened->get(), index.files, outDir);
    EXPECT_FALSE(res.has_value());
    const auto content = readFile(outDir / "Data/test.bin");
    ASSERT_TRUE(content.has_value());
    EXPECT_EQ(string(content->begin(), content->end()), "KEEP");
}

class ArchiveRoundTripTest : public ::testing::TestWithParam<bool> {};

TEST_P(ArchiveRoundTripTest, PackIndexReadAndExtractFullAndPartial) {
    const bool vxace = GetParam();
    TempDir tmp;

    const fs::path srcSmall = tmp.file("src/Data/small.bin");
    const fs::path srcEmpty = tmp.file("src/Data/empty.bin");
    const fs::path srcLarge = tmp.file("src/Graphics/large.png");

    const vector<u8> smallData = makePattern(128, 11);
    const vector<u8> emptyData{};
    const vector<u8> largeData = makePattern(70 * 1024 + 13, 22);

    writeTestFile(srcSmall, smallData);
    writeTestFile(srcEmpty, emptyData);
    writeTestFile(srcLarge, largeData);

    const vector<ArchiveSource> sources{
        { .name = "Data\\small.bin", .file = srcSmall },
        { .name = "Data\\empty.bin", .file = srcEmpty },
        { .name = "Graphics\\large.png", .file = srcLarge },
    };

    const fs::path archivePath = tmp.file(vxace ? "out.rgss3a" : "out.rgss2a");
    ASSERT_TRUE(writeArchive(archivePath, sources, vxace).has_value());

    const auto opened = openArchiveFile(archivePath);
    ASSERT_TRUE(opened.has_value()) << opened.error();

    const ArchiveIndex index = indexArchive(opened->get(), TextEncoding::Utf8);
    EXPECT_EQ(index.skipped, 0u);
    ASSERT_EQ(index.files.size(), 3u);
    EXPECT_EQ(index.files[0].path, "Data/small.bin");
    EXPECT_EQ(index.files[1].path, "Data/empty.bin");
    EXPECT_EQ(index.files[2].path, "Graphics/large.png");

    const auto readSmall = readArchiveEntry(opened->get(), index.files[0].index);
    ASSERT_TRUE(readSmall.has_value());
    EXPECT_EQ(*readSmall, smallData);

    const auto readEmpty = readArchiveEntry(opened->get(), index.files[1].index);
    ASSERT_TRUE(readEmpty.has_value());
    EXPECT_EQ(*readEmpty, emptyData);

    const auto readLarge = readArchiveEntry(opened->get(), index.files[2].index);
    ASSERT_TRUE(readLarge.has_value());
    EXPECT_EQ(*readLarge, largeData);

    const fs::path fullDir = tmp.file("full");
    ASSERT_TRUE(writeArchiveEntries(opened->get(), index.files, fullDir).has_value());
    EXPECT_EQ(*readFile(fullDir / "Data/small.bin"), smallData);
    EXPECT_EQ(*readFile(fullDir / "Data/empty.bin"), emptyData);
    EXPECT_EQ(*readFile(fullDir / "Graphics/large.png"), largeData);

    const fs::path partialDir = tmp.file("partial");
    const array<ArchiveFile, 1> partial{ index.files[2] };
    ASSERT_TRUE(writeArchiveEntries(opened->get(), partial, partialDir).has_value());
    EXPECT_FALSE(fs::exists(partialDir / "Data/small.bin"));
    EXPECT_EQ(*readFile(partialDir / "Graphics/large.png"), largeData);
}

INSTANTIATE_TEST_SUITE_P(ArchiveEngines, ArchiveRoundTripTest, ::testing::Values(false, true));

TEST(ArchiveWriteErrorTest, RejectsDuplicateEntryPaths) {
    TempDir tmp;
    const fs::path fileA = tmp.file("a.bin");
    const fs::path fileB = tmp.file("b.bin");
    writeTestText(fileA, "aaa");
    writeTestText(fileB, "bbb");

    const vector<ArchiveSource> sources{
        { .name = "Data\\same.bin", .file = fileA },
        { .name = "Data\\same.bin", .file = fileB },
    };

    const fs::path archivePath = tmp.file("dup.rgss3a");
    const auto res = writeArchive(archivePath, sources, true);
    EXPECT_FALSE(res.has_value());
    EXPECT_FALSE(fs::exists(archivePath));
}

#ifdef _WIN32
TEST(ArchiveWriteErrorTest, DeletesPartialArchiveOnMidStreamReadFailure) {
    TempDir tmp;
    const fs::path fileA = tmp.file("a.bin");
    const fs::path fileB = tmp.file("b.bin");
    writeTestFile(fileA, makePattern(64, 5));
    writeTestFile(fileB, makePattern(64, 6));

    // Lock fileB exclusively without sharing so fs::file_size succeeds but openFile fails mid-stream.
    const HANDLE lock =
        CreateFileW(fileB.c_str(), GENERIC_READ, 0, nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
    ASSERT_NE(lock, INVALID_HANDLE_VALUE);

    const vector<ArchiveSource> sources{
        { .name = "Data\\a.bin", .file = fileA },
        { .name = "Data\\b.bin", .file = fileB },
    };

    const fs::path archivePath = tmp.file("partial.rgss3a");
    const auto res = writeArchive(archivePath, sources, true);
    CloseHandle(lock);

    EXPECT_FALSE(res.has_value());
    EXPECT_FALSE(fs::exists(archivePath));
}
#endif
