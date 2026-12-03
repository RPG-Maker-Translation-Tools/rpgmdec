find_package(GTest REQUIRED)
include(GoogleTest)

add_executable(rpgmdec_tests
    ArchiveTest.cpp
    AssetCryptoTest.cpp
    EncodingTest.cpp
    ImportAndDropTest.cpp
    StagingTest.cpp
)

target_link_libraries(rpgmdec_tests PRIVATE
    rpgmdec_core
    rpgmdec_capi
    GTest::gtest_main
)

if (MSVC OR (CMAKE_CXX_COMPILER_FRONTEND_VARIANT STREQUAL "MSVC"))
    target_compile_options(rpgmdec_tests PRIVATE /utf-8)
endif()

gtest_discover_tests(rpgmdec_tests)
