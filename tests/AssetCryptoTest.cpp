#include "Crypto.hpp"
#include "TestTempDir.hpp"

namespace {
constexpr string_view TEST_KEY = "0123456789abcdef0123456789abcdef";

auto makeSyntheticAsset(const RpgFileType type, const usize size) -> vector<u8> {
    vector<u8> data = makePattern(size, 0x33u);

    switch (type) {
        case RpgFileType::Png: {
            constexpr array<u8, 16> pngSig{ 0x89, 'P',  'N',  'G',  '\r', '\n', 0x1A, '\n',
                                            0x00, 0x00, 0x00, '\r', 'I',  'H',  'D',  'R' };
            ranges::copy(pngSig, data.begin());
            break;
        }
        case RpgFileType::Ogg: {
            constexpr array<u8, 35> oggSig{ 'O',  'g',  'g',  'S',  0x00, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                                            0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                                            0x00, 0x00, 0x01, 30,   0x01, 'v',  'o',  'r',  'b',  'i',  's' };
            ranges::copy(oggSig, data.begin());
            if (data.size() >= 58 + 28) {
                constexpr array<u8, 28> page2{ 'O',  'g',  'g',  'S',  0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
                                               0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00,
                                               0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 10 };
                ranges::copy(page2, data.begin() + 58);
            }
            break;
        }
        case RpgFileType::M4a: {
            constexpr array<u8, 12> m4aSig{ 0x00, 0x00, 0x00, 0x20, 'f', 't', 'y', 'p', 'M', '4', 'A', ' ' };
            ranges::copy(m4aSig, data.begin());
            break;
        }
    }

    return data;
}
}  // namespace

struct AssetCase {
    RpgFileType type;
    const char* plainName;
    const char* encName;
};

class AssetCryptoRoundTripTest : public ::testing::TestWithParam<AssetCase> {};

TEST_P(AssetCryptoRoundTripTest, EncryptAndDecryptLargeAssetMatchesByteForByte) {
    const auto [type, plainName, encName] = GetParam();
    TempDir tmp;

    const auto key = keyFromText(TEST_KEY);
    ASSERT_TRUE(key.has_value()) << key.error();

    const vector<u8> original = makeSyntheticAsset(type, 70 * 1024 + 7);
    const fs::path plainPath = tmp.file(plainName);
    const fs::path encPath = tmp.file(encName);
    const fs::path decPath = tmp.file(string{ "dec_" } + plainName);

    writeTestFile(plainPath, original);
    ASSERT_TRUE(encryptAssetTo(plainPath, key->get(), encPath).has_value());
    ASSERT_TRUE(decryptAssetTo(encPath, type, decPath, key->get()).has_value());

    const auto decrypted = readFile(decPath);
    ASSERT_TRUE(decrypted.has_value());
    EXPECT_EQ(*decrypted, original);
}

INSTANTIATE_TEST_SUITE_P(
    AssetTypes,
    AssetCryptoRoundTripTest,
    ::testing::Values(
        AssetCase{ RpgFileType::Png, "hero.png", "hero.rpgmvp" },
        AssetCase{ RpgFileType::Ogg, "bgm.ogg", "bgm.rpgmvo" },
        AssetCase{ RpgFileType::M4a, "voice.m4a", "voice.rpgmvm" }
    )
);

TEST(AssetCryptoTest, DoesNotOverwriteExistingOutput) {
    TempDir tmp;
    const auto key = keyFromText(TEST_KEY);
    ASSERT_TRUE(key.has_value());

    const fs::path plainPath = tmp.file("hero.png");
    const fs::path encPath = tmp.file("hero.rpgmvp");
    writeTestFile(plainPath, makeSyntheticAsset(RpgFileType::Png, 64));
    ASSERT_TRUE(encryptAssetTo(plainPath, key->get(), encPath).has_value());

    const fs::path existingEnc = tmp.file("existing.rpgmvp");
    writeTestText(existingEnc, "KEEP");
    EXPECT_FALSE(encryptAssetTo(plainPath, key->get(), existingEnc).has_value());
    EXPECT_EQ(*readFile(existingEnc), (vector<u8>{ 'K', 'E', 'E', 'P' }));

    const fs::path existingDec = tmp.file("existing.png");
    writeTestText(existingDec, "KEEP");
    EXPECT_FALSE(decryptAssetTo(encPath, RpgFileType::Png, existingDec, key->get()).has_value());
    EXPECT_EQ(*readFile(existingDec), (vector<u8>{ 'K', 'E', 'E', 'P' }));
}

TEST(AssetCryptoTest, KeyFromFileExtractsKeyFromPngAndOggAndRejectsM4aOrUnsupported) {
    TempDir tmp;
    const auto key = keyFromText(TEST_KEY);
    ASSERT_TRUE(key.has_value());

    const fs::path plainPng = tmp.file("a.png");
    const fs::path encPng = tmp.file("a.rpgmvp");
    const fs::path plainOgg = tmp.file("b.ogg");
    const fs::path encOgg = tmp.file("b.rpgmvo");
    const fs::path plainM4a = tmp.file("c.m4a");
    const fs::path encM4a = tmp.file("c.rpgmvm");
    const fs::path other = tmp.file("d.txt");

    const vector<u8> pngBytes = makeSyntheticAsset(RpgFileType::Png, 64);
    const vector<u8> oggBytes = makeSyntheticAsset(RpgFileType::Ogg, 128);
    writeTestFile(plainPng, pngBytes);
    writeTestFile(plainOgg, oggBytes);
    writeTestFile(plainM4a, makeSyntheticAsset(RpgFileType::M4a, 64));
    writeTestText(other, "dummy");

    ASSERT_TRUE(encryptAssetTo(plainPng, key->get(), encPng).has_value());
    ASSERT_TRUE(encryptAssetTo(plainOgg, key->get(), encOgg).has_value());
    ASSERT_TRUE(encryptAssetTo(plainM4a, key->get(), encM4a).has_value());

    const auto pngKey = keyFromFile(encPng);
    ASSERT_TRUE(pngKey.has_value()) << pngKey.error();
    const auto oggKey = keyFromFile(encOgg);
    ASSERT_TRUE(oggKey.has_value()) << oggKey.error();

    const fs::path decFromPngKey = tmp.file("dec.ogg");
    ASSERT_TRUE(decryptAssetTo(encOgg, RpgFileType::Ogg, decFromPngKey, pngKey->get()).has_value());
    EXPECT_EQ(*readFile(decFromPngKey), oggBytes);

    const fs::path decFromOggKey = tmp.file("dec.png");
    ASSERT_TRUE(decryptAssetTo(encPng, RpgFileType::Png, decFromOggKey, oggKey->get()).has_value());
    EXPECT_EQ(*readFile(decFromOggKey), pngBytes);

    EXPECT_FALSE(keyFromFile(encM4a).has_value());
    EXPECT_FALSE(keyFromFile(other).has_value());
    EXPECT_FALSE(keyFromFile(plainPng).has_value());
}

TEST(AssetCryptoTest, StripAssetHeaderKeylessPngAndRejectsInvalidHeader) {
    TempDir tmp;
    const auto key = keyFromText(TEST_KEY);
    ASSERT_TRUE(key.has_value());

    const vector<u8> original = makeSyntheticAsset(RpgFileType::Png, 64);
    const fs::path plainPath = tmp.file("hero.png");
    const fs::path encPath = tmp.file("hero.rpgmvp");
    writeTestFile(plainPath, original);
    ASSERT_TRUE(encryptAssetTo(plainPath, key->get(), encPath).has_value());

    auto encData = readFile(encPath);
    ASSERT_TRUE(encData.has_value());
    ASSERT_TRUE(stripAssetHeader(*encData, RpgFileType::Png).has_value());
    EXPECT_EQ(*encData, original);

    vector<u8> bad{ 'B', 'A', 'D' };
    EXPECT_FALSE(stripAssetHeader(bad, RpgFileType::Png).has_value());
}
