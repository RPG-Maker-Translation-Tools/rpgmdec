#include "Crypto.hpp"
#include "TestTempDir.hpp"

#include "rpgmard/rpgmard.h"

namespace {
void writeArchiveWithRawNames(const fs::path& output, const span<const pair<vector<u8>, vector<u8>>> entries) {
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
                .path = name.data(),
                .path_len = name.size(),
                .size = static_cast<u32>(data.size()),
                .reader = { .context = &contexts.back(), .read = readCb },
            }
        );
    }

    auto outFile = createWithParents(output);
    ASSERT_TRUE(outFile.has_value());

    const auto writeCb = [](void* const ctx, const u8* const buf, const usize len) -> usize {
        auto* const file = static_cast<FILE*>(ctx);
        return writeChunk(file, { buf, len }).has_value() ? len : SIZE_MAX;
    };

    const RpgmardStatus status = rpgmard_encrypt_stream(
        raw.data(),
        raw.size(),
        RPGMARD_ENGINE_VXACE,
        RpgmardWriter{ .context = outFile->get(), .write = writeCb }
    );
    ASSERT_EQ(status, RPGMARD_STATUS_OK);
    ASSERT_TRUE(closeFile(std::move(*outFile)).has_value());
}
}  // namespace

struct EncodingCase {
    TextEncoding encoding;
    const char* sampleUtf8;
};

class EncodingRoundTripTest : public ::testing::TestWithParam<EncodingCase> {};

TEST_P(EncodingRoundTripTest, EncodeTextRoundTripsUtf8) {
    const auto [encoding, sample] = GetParam();
    const string_view conv = encodings()[static_cast<usize>(encoding)].converter;

    auto encoder = Converter::open("UTF-8", conv);
    ASSERT_TRUE(encoder.has_value()) << encoder.error();
    auto decoder = Converter::open(conv, "UTF-8");
    ASSERT_TRUE(decoder.has_value()) << decoder.error();

    const auto encoded = encodeText(sample, *encoder, *decoder);
    ASSERT_TRUE(encoded.has_value()) << encoded.error();

    const auto decoded = decoder->convert({ reinterpret_cast<const u8*>(encoded->data()), encoded->size() });
    ASSERT_TRUE(decoded.has_value()) << decoded.error();
    EXPECT_EQ(*decoded, sample);
}

INSTANTIATE_TEST_SUITE_P(
    SupportedEncodings,
    EncodingRoundTripTest,
    ::testing::Values(
        EncodingCase{ TextEncoding::ShiftJis, "Graphics\\Pictures\\勇者_剣~1.png" },
        EncodingCase{ TextEncoding::Gb18030, "Graphics\\角色.png" },
        EncodingCase{ TextEncoding::Big5, "Graphics\\角色測試.png" },
        EncodingCase{ TextEncoding::EucKr, "Graphics\\용사.png" },
        EncodingCase{ TextEncoding::Windows1251, "Graphics\\Герой.png" },
        EncodingCase{ TextEncoding::Windows1252, "Graphics\\Héros_éàü.png" }
    )
);

TEST(EncodingTest, EncodeTextRejectsUnrepresentableCharacters) {
    const string_view cp1252 = encodings()[static_cast<usize>(TextEncoding::Windows1252)].converter;
    auto enc1252 = Converter::open("UTF-8", cp1252);
    auto dec1252 = Converter::open(cp1252, "UTF-8");
    ASSERT_TRUE(enc1252.has_value() && dec1252.has_value());
    EXPECT_FALSE(encodeText("勇者", *enc1252, *dec1252).has_value());

    const string_view sjis = encodings()[static_cast<usize>(TextEncoding::ShiftJis)].converter;
    auto encSjis = Converter::open("UTF-8", sjis);
    auto decSjis = Converter::open(sjis, "UTF-8");
    ASSERT_TRUE(encSjis.has_value() && decSjis.has_value());
    EXPECT_FALSE(encodeText("😀", *encSjis, *decSjis).has_value());
}

TEST(EncodingTest, ConverterResetsStateAfterFailedConversion) {
    const string_view sjis = encodings()[static_cast<usize>(TextEncoding::ShiftJis)].converter;
    auto encoder = Converter::open("UTF-8", sjis);
    auto decoder = Converter::open(sjis, "UTF-8");
    ASSERT_TRUE(encoder.has_value() && decoder.has_value());

    const string validUtf8 = "勇者";
    const auto validSjis = encoder->convert({ reinterpret_cast<const u8*>(validUtf8.data()), validUtf8.size() });
    ASSERT_TRUE(validSjis.has_value());

    // Truncated Shift_JIS lead byte fails mid-character.
    const array<u8, 1> invalidBytes{ 0x82 };
    EXPECT_FALSE(decoder->convert(invalidBytes).has_value());

    // Subsequent valid conversion on the same Converter must succeed.
    const auto recovered = decoder->convert({ reinterpret_cast<const u8*>(validSjis->data()), validSjis->size() });
    ASSERT_TRUE(recovered.has_value()) << recovered.error();
    EXPECT_EQ(*recovered, validUtf8);
}

TEST(EncodingTest, IndexArchiveSkipsInvalidlyEncodedEntries) {
    TempDir tmp;
    const string_view sjis = encodings()[static_cast<usize>(TextEncoding::ShiftJis)].converter;
    auto encoder = Converter::open("UTF-8", sjis);
    ASSERT_TRUE(encoder.has_value());

    const string name1 = "Graphics\\勇者.png";
    const string name2 = "Data\\Map001.rvdata2";
    const auto sjis1 = encoder->convert({ reinterpret_cast<const u8*>(name1.data()), name1.size() });
    const auto sjis2 = encoder->convert({ reinterpret_cast<const u8*>(name2.data()), name2.size() });
    ASSERT_TRUE(sjis1.has_value() && sjis2.has_value());

    const vector<pair<vector<u8>, vector<u8>>> entries{
        { vector<u8>(sjis1->begin(), sjis1->end()), { 1, 2, 3 } },
        { vector<u8>{ 0x82 }, { 4, 5, 6 } },
        { vector<u8>(sjis2->begin(), sjis2->end()), { 7, 8, 9 } },
    };

    const fs::path archivePath = tmp.file("mixed.rgss3a");
    writeArchiveWithRawNames(archivePath, entries);

    const auto opened = openArchiveFile(archivePath);
    ASSERT_TRUE(opened.has_value());
    const ArchiveIndex index = indexArchive(opened->get(), TextEncoding::ShiftJis);
    EXPECT_EQ(index.skipped, 1u);
    ASSERT_EQ(index.files.size(), 2u);
    EXPECT_EQ(index.files[0].path, "Graphics/勇者.png");
    EXPECT_EQ(index.files[1].path, "Data/Map001.rvdata2");
}

TEST(EncodingTest, ArchiveSourcesConvertsSlashesAndRejectsTraversal) {
    const vector<ArchiveInput> valid{
        { .file = "src/a.png", .relative = pathFromUtf8("Graphics/Faces/勇者.png") },
    };
    const auto sources = archiveSources(valid, TextEncoding::ShiftJis, "Shift_JIS");
    ASSERT_TRUE(sources.has_value()) << sources.error();
    ASSERT_EQ(sources->size(), 1u);
    EXPECT_NE(sources->front().name.find('\\'), string::npos);
    EXPECT_EQ(sources->front().name.find('/'), string::npos);

    const vector<ArchiveInput> escaping{
        { .file = "src/bad.png", .relative = "../bad.png" },
    };
    EXPECT_FALSE(archiveSources(escaping, TextEncoding::Utf8, "UTF-8").has_value());
}

#ifndef _WIN32
TEST(EncodingTest, PosixRawShiftJisPathsRespectSelectedEncoding) {
    // "Graphics/能力.png" where '能' is 0x94 0x5C (trail byte 0x5C) in Shift_JIS/CP932.
    const string sjisRel = "Graphics/\x94\x5C\x97\xCD.png";
    const fs::path rawPath = pathFromOsBytes(sjisRel);
    EXPECT_EQ(rawPath.native(), sjisRel);

    EXPECT_EQ(pathToUtf8(rawPath, TextEncoding::ShiftJis), "Graphics/能力.png");
    EXPECT_EQ(pathToUtf8(rawPath, TextEncoding::Utf8), "Graphics/?\\??.png");

    const vector<ArchiveInput> inputs{
        { .file = rawPath, .relative = rawPath },
    };
    EXPECT_FALSE(archiveSources(inputs, TextEncoding::Utf8, "UTF-8").has_value());

    const auto sources = archiveSources(inputs, TextEncoding::ShiftJis, "Shift_JIS");
    ASSERT_TRUE(sources.has_value()) << sources.error();
    ASSERT_EQ(sources->size(), 1u);
    EXPECT_EQ(sources->front().name, "Graphics\\\x94\x5C\x97\xCD.png");

    const auto dropped = decodeDropPath("file:///tmp/%94%5C%97%CD.png");
    ASSERT_TRUE(dropped.has_value());
    EXPECT_EQ(pathToUtf8(*dropped, TextEncoding::ShiftJis), "/tmp/能力.png");
}
#endif
