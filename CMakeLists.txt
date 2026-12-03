cmake_minimum_required(VERSION 3.25)

if (CMAKE_SOURCE_DIR STREQUAL CMAKE_BINARY_DIR)
    message(FATAL_ERROR "In-source builds are unsupported. You can of course patch this out of CMakeLists.txt and build in-source, but please specify a build directory using -B flag when invoking CMake.")
endif()

set(PROJECT_NAME rpgmdec)
set(PROJECT_VERSION 2.0.0)
project(${PROJECT_NAME} VERSION ${PROJECT_VERSION} LANGUAGES C CXX)
list(APPEND CMAKE_MODULE_PATH "${CMAKE_CURRENT_SOURCE_DIR}/cmake")

if (NOT CMAKE_BUILD_TYPE AND NOT CMAKE_CONFIGURATION_TYPES)
    message(STATUS "No build type specified, defaulting to Release")
    set(CMAKE_BUILD_TYPE Release CACHE STRING "Build type" FORCE)
endif()

set(CMAKE_C_STANDARD 17)
set(CMAKE_C_STANDARD_REQUIRED ON)
set(CMAKE_CXX_STANDARD 23)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

set(CMAKE_RUNTIME_OUTPUT_DIRECTORY target/bin)

option(ENABLE_PIC
    "Enable Position Independent Code. Sets CMAKE_POSITION_INDEPENDENT_CODE to ON."
    ON
)

if (MSVC OR (CMAKE_C_SIMULATE_ID STREQUAL "MSVC"))
    set(MSVC_RUNTIME
        "MT"
        CACHE
        STRING
        "MT (static) / MD (dynamic) / MTd (static debug) / MDd (dynamic debug). Don't use debug versions if you use Clang with MSVC target with enabled ASan."
    )

    set(_valid_runtimes MT MD MTd MDd)

    if(NOT MSVC_RUNTIME IN_LIST _valid_runtimes)
        message(FATAL_ERROR
            "MSVC_RUNTIME must be one of: ${_valid_runtimes}. "
            "Got: '${MSVC_RUNTIME}'")
    endif()

    set(_msvc_runtime_names MT MD MTd MDd)
    set(_msvc_runtime_values MultiThreaded MultiThreadedDLL MultiThreadedDebug MultiThreadedDebugDLL)
    list(FIND _msvc_runtime_names "${MSVC_RUNTIME}" _msvc_runtime_index)
    list(GET _msvc_runtime_values ${_msvc_runtime_index} CMAKE_MSVC_RUNTIME_LIBRARY)
endif()

set(RUST_PROFILE "" CACHE STRING "Rust profile to build the project.")

if (ENABLE_PIC)
    set(CMAKE_POSITION_INDEPENDENT_CODE ON)
endif()

find_package(glfw3 3.3 REQUIRED)
find_package(OpenGL REQUIRED)
find_package(FFmpeg 57.28 REQUIRED)
find_program(CBINDGEN_EXECUTABLE cbindgen REQUIRED)

# miniaudio runs its own thread
if (UNIX)
    find_package(Threads REQUIRED)
endif()

include(FetchContent)

# Clang with the GNU frontend on Windows (clang64) links the gnullvm Rust target. Corrosion can only infer
# that from CMAKE_*_COMPILER_TARGET, which is empty here (the target comes in through flags), so it would
# fall back to the rustup default host and warn. Set it before Corrosion's FindRust runs.
if (WIN32 AND CMAKE_CXX_COMPILER_ID STREQUAL "Clang" AND CMAKE_CXX_COMPILER_FRONTEND_VARIANT STREQUAL "GNU" AND NOT Rust_CARGO_TARGET)
    set(Rust_CARGO_TARGET x86_64-pc-windows-gnullvm)
endif()

set(RPGMARD_VERSION 8.0.0)
set(RPGMASD_VERSION 6.0.0)

FetchContent_Declare(
    Corrosion
    GIT_REPOSITORY https://github.com/corrosion-rs/corrosion.git
    GIT_TAG v0.6.1
    GIT_SHALLOW TRUE
    EXCLUDE_FROM_ALL
)
FetchContent_Declare(
    rpgmard_src
    GIT_REPOSITORY https://github.com/rpg-maker-translation-tools/rpgm-archive-decrypter-lib.git
    GIT_TAG "v${RPGMARD_VERSION}"
    GIT_SHALLOW TRUE
    EXCLUDE_FROM_ALL
)
FetchContent_Declare(
    rpgmasd_src
    GIT_REPOSITORY https://github.com/rpg-maker-translation-tools/rpgm-asset-decrypter-lib.git
    GIT_TAG "v${RPGMASD_VERSION}"
    GIT_SHALLOW TRUE
    EXCLUDE_FROM_ALL
)
FetchContent_MakeAvailable(Corrosion rpgmard_src rpgmasd_src)

corrosion_import_crate(
    MANIFEST_PATH "${rpgmard_src_SOURCE_DIR}/capi/Cargo.toml"
    NO_DEFAULT_FEATURES
    CRATE_TYPES staticlib
    PROFILE ${RUST_PROFILE}
)
corrosion_import_crate(
    MANIFEST_PATH "${rpgmasd_src_SOURCE_DIR}/capi/Cargo.toml"
    NO_DEFAULT_FEATURES
    CRATE_TYPES staticlib
    PROFILE ${RUST_PROFILE}
)

# Their headers come from cbindgen, as the crate's own cbindgen.toml describes.
set(RPGMARD_HEADER "${CMAKE_CURRENT_BINARY_DIR}/headers/rpgmard/rpgmard.h")
set(RPGMASD_HEADER "${CMAKE_CURRENT_BINARY_DIR}/headers/rpgmasd/rpgmasd.h")
file(MAKE_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/headers/rpgmard" "${CMAKE_CURRENT_BINARY_DIR}/headers/rpgmasd")

add_custom_command(
    OUTPUT "${RPGMARD_HEADER}"
    COMMAND "${CBINDGEN_EXECUTABLE}" --quiet --config cbindgen.toml --crate rpgmard-capi --output "${RPGMARD_HEADER}"
    DEPENDS "${rpgmard_src_SOURCE_DIR}/capi/src/lib.rs" "${rpgmard_src_SOURCE_DIR}/capi/cbindgen.toml"
    WORKING_DIRECTORY "${rpgmard_src_SOURCE_DIR}/capi"
    VERBATIM
)
add_custom_command(
    OUTPUT "${RPGMASD_HEADER}"
    COMMAND "${CBINDGEN_EXECUTABLE}" --quiet --config cbindgen.toml --crate rpgmasd-capi --output "${RPGMASD_HEADER}"
    DEPENDS "${rpgmasd_src_SOURCE_DIR}/capi/src/lib.rs" "${rpgmasd_src_SOURCE_DIR}/capi/cbindgen.toml"
    WORKING_DIRECTORY "${rpgmasd_src_SOURCE_DIR}/capi"
    VERBATIM
)
add_custom_target(rpgmard_header DEPENDS "${RPGMARD_HEADER}")
add_custom_target(rpgmasd_header DEPENDS "${RPGMASD_HEADER}")

configure_file(
    src/version/version.h.in
    "${CMAKE_CURRENT_BINARY_DIR}/headers/version.h"
)

set(SOURCES
    src/App/App.cpp
    src/App/AppPreview.cpp
    src/App/AppProcess.cpp

    src/Audio/AudioPlayer.cpp
    src/Audio/AudioTrack.cpp

    src/ImageView/ImageView.cpp

    src/utilities/Crypto.cpp
    src/utilities/Dialogs.cpp
    src/utilities/I18n.cpp
    src/utilities/Utils.cpp
    src/utilities/miniaudio.cpp
    src/utilities/stb_image.cpp
)

# The application without its entry point, so that the tests compile it once and link it.
add_library(${PROJECT_NAME}_core STATIC ${SOURCES})
add_executable(${PROJECT_NAME} src/main.cpp)
target_link_libraries(${PROJECT_NAME} PRIVATE ${PROJECT_NAME}_core)

if (WIN32)
    set_target_properties(${PROJECT_NAME} PROPERTIES WIN32_EXECUTABLE ON)
    target_sources(${PROJECT_NAME} PRIVATE icons/icon.rc)
endif()

if (MSVC OR (CMAKE_CXX_COMPILER_FRONTEND_VARIANT STREQUAL "MSVC"))
    target_compile_options(${PROJECT_NAME}_core PRIVATE /utf-8 /GR-)
    target_compile_options(${PROJECT_NAME} PRIVATE /utf-8 /GR-)
else()
    target_compile_options(${PROJECT_NAME}_core PRIVATE -fno-rtti)
    target_compile_options(${PROJECT_NAME} PRIVATE -fno-rtti)
endif()

if (MSVC OR (CMAKE_C_SIMULATE_ID STREQUAL "MSVC"))
    # The windows subsystem, with main() as the entry point
    target_link_options(${PROJECT_NAME} PRIVATE "LINKER:/ENTRY:mainCRTStartup")
endif()

option(ENABLE_ICONV "Convert text with iconv on Windows too, instead of the Windows SDK's ICU." OFF)

set(USE_WINDOWS_ICU OFF)

if (WIN32 AND NOT ENABLE_ICONV)
    if (CMAKE_SYSTEM_PROCESSOR MATCHES "^(ARM64|arm64|aarch64|AARCH64)$")
        set(_win_sdk_arch "arm64")
    elseif (CMAKE_SIZEOF_VOID_P EQUAL 8)
        set(_win_sdk_arch "x64")
    else()
        set(_win_sdk_arch "x86")
    endif()

    set(WINDOWS_KITS_ROOT "$ENV{ProgramFiles\(x86\)}/Windows Kits/10")
    file(GLOB WINDOWS_SDK_INCLUDE_DIRS LIST_DIRECTORIES true "${WINDOWS_KITS_ROOT}/Include/*/um")
    file(GLOB WINDOWS_SDK_LIB_DIRS LIST_DIRECTORIES true "${WINDOWS_KITS_ROOT}/Lib/*/um/${_win_sdk_arch}")

    find_path(WINDOWS_ICU_INCLUDE_DIR NAMES icu.h PATHS $ENV{INCLUDE} ${WINDOWS_SDK_INCLUDE_DIRS} NO_DEFAULT_PATH)
    find_library(WINDOWS_ICUUC_LIBRARY NAMES icuuc PATHS $ENV{LIB} ${WINDOWS_SDK_LIB_DIRS} NO_DEFAULT_PATH)

    if (WINDOWS_ICU_INCLUDE_DIR AND WINDOWS_ICUUC_LIBRARY)
        set(USE_WINDOWS_ICU ON)
        add_library(rpgmdec_icu STATIC src/utilities/IcuShim.c)
        target_include_directories(rpgmdec_icu PRIVATE "${WINDOWS_ICU_INCLUDE_DIR}")
        target_link_libraries(rpgmdec_icu PUBLIC "${WINDOWS_ICUUC_LIBRARY}")
    endif()
endif()

if (WIN32 AND NOT USE_WINDOWS_ICU)
    find_path(ICONV_INCLUDE_DIR NAMES iconv.h REQUIRED)
    find_library(ICONV_LIBRARY NAMES iconv libiconv REQUIRED)
endif()

set(ICON_DIR "${CMAKE_CURRENT_SOURCE_DIR}/icons")
set(ICON_HEADERS "")

foreach (size IN ITEMS 32 256)
    set(_header "${CMAKE_CURRENT_BINARY_DIR}/headers/Logo${size}.hpp")

    add_custom_command(
        OUTPUT "${_header}"
        COMMAND "${CMAKE_COMMAND}" "-DINPUT=${ICON_DIR}/${size}px.png" "-DOUTPUT=${_header}" "-DNAME=LOGO_${size}PX"
                -P "${CMAKE_CURRENT_SOURCE_DIR}/cmake/EmbedFile.cmake"
        DEPENDS "${ICON_DIR}/${size}px.png" "${CMAKE_CURRENT_SOURCE_DIR}/cmake/EmbedFile.cmake"
        COMMENT "Generating Logo${size}.hpp"
        VERBATIM
    )

    list(APPEND ICON_HEADERS "${_header}")
endforeach()

add_custom_target(icons_header DEPENDS ${ICON_HEADERS})

add_dependencies(${PROJECT_NAME}_core rpgmard_header rpgmasd_header icons_header)

target_include_directories(${PROJECT_NAME}_core PUBLIC
    src/App
    src/Audio
    src/ImageView
    src/utilities
    src/3rdparty/stb
    src/3rdparty
    "${CMAKE_CURRENT_BINARY_DIR}/headers"
)

target_compile_definitions(${PROJECT_NAME}_core
    PRIVATE
        MA_NO_DECODING
        MA_NO_ENCODING
        MA_NO_GENERATION
        MA_NO_RESOURCE_MANAGER
        MA_NO_NODE_GRAPH
        MA_NO_ENGINE

        $<$<BOOL:${WIN32}>:NOMINMAX>
        $<$<BOOL:${WIN32}>:WIN32_LEAN_AND_MEAN>
        $<$<BOOL:${WIN32}>:_CRT_SECURE_NO_WARNINGS>
)

# Both decrypter C APIs are no_std, so each brings its own panic handler under the same symbol. Both only abort, so the
# linker keeps one of them. Tests get this through the interface target.
add_library(${PROJECT_NAME}_capi INTERFACE)
target_link_libraries(${PROJECT_NAME}_capi INTERFACE rpgmard rpgmasd)

if (MSVC OR (CMAKE_C_SIMULATE_ID STREQUAL "MSVC"))
    target_link_options(${PROJECT_NAME}_capi INTERFACE "LINKER:/FORCE:MULTIPLE")
else()
    target_link_options(${PROJECT_NAME}_capi INTERFACE "LINKER:--allow-multiple-definition")
endif()

add_library(imgui OBJECT
    src/3rdparty/imgui/imgui.cpp
    src/3rdparty/imgui/imgui_draw.cpp
    src/3rdparty/imgui/imgui_tables.cpp
    src/3rdparty/imgui/imgui_widgets.cpp
    src/3rdparty/imgui/imgui_impl_glfw.cpp
    src/3rdparty/imgui/imgui_impl_opengl3.cpp
    src/3rdparty/imgui/imgui_stdlib.cpp
)
target_compile_definitions(imgui PUBLIC
    IMGUI_USE_WCHAR32
    IMGUI_DISABLE_DEBUG_TOOLS
    IMGUI_DISABLE_OBSOLETE_FUNCTIONS
)
if (MSVC OR (CMAKE_CXX_COMPILER_FRONTEND_VARIANT STREQUAL "MSVC"))
    target_compile_options(imgui PRIVATE /GR-)
else()
    target_compile_options(imgui PRIVATE -fno-rtti)
endif()
target_include_directories(imgui PUBLIC src/3rdparty/imgui)
target_link_libraries(imgui PRIVATE glfw)

add_library(tfd OBJECT src/3rdparty/tinyfiledialogs.c)

# Public, because main.cpp includes the headers of ImGui, GLFW and the decrypter libraries.
target_link_libraries(${PROJECT_NAME}_core PUBLIC
    imgui
    glfw
    OpenGL::GL
    FFmpeg::FFmpeg
    ${PROJECT_NAME}_capi
)

target_link_libraries(${PROJECT_NAME}_core PRIVATE tfd)

if (WIN32)
    if (USE_WINDOWS_ICU)
        target_compile_definitions(${PROJECT_NAME}_core PRIVATE RPGMDEC_WINDOWS_ICU)
        target_link_libraries(${PROJECT_NAME}_core PRIVATE rpgmdec_icu)
    else()
        target_include_directories(${PROJECT_NAME}_core PRIVATE "${ICONV_INCLUDE_DIR}")
        target_link_libraries(${PROJECT_NAME}_core PRIVATE "${ICONV_LIBRARY}")
    endif()

    target_link_libraries(${PROJECT_NAME}_core PRIVATE comdlg32 ole32)
else()
    target_link_libraries(${PROJECT_NAME}_core PRIVATE Threads::Threads ${CMAKE_DL_LIBS})
endif()

option(BUILD_TESTS "Build the tests (needs GoogleTest). Run them with ctest." OFF)

if (BUILD_TESTS)
    enable_testing()
    add_subdirectory(tests)
endif()

function(summary_row label value)
    string(LENGTH "${label}" _length)
    math(EXPR _padding "32 - ${_length}")
    if (_padding LESS 1)
        set(_padding 1)
    endif()
    string(REPEAT " " ${_padding} _spaces)
    message(STATUS "${label}${_spaces}${value}")
endfunction()

function(summary_options)
    foreach (_option IN LISTS ARGN)
        if (${_option})
            summary_row("${_option}" "ON")
        else()
            summary_row("${_option}" "OFF")
        endif()
    endforeach()
endfunction()

message(STATUS "================= ${PROJECT_NAME} ${PROJECT_VERSION} BUILD SUMMARY =================")
get_property(_multi_config GLOBAL PROPERTY GENERATOR_IS_MULTI_CONFIG)
if (_multi_config)
    summary_row("Build type" "multi-config (${CMAKE_CONFIGURATION_TYPES})")
else()
    summary_row("Build type" "${CMAKE_BUILD_TYPE}")
endif()
summary_row("Compiler" "${CMAKE_CXX_COMPILER_ID} ${CMAKE_CXX_COMPILER_VERSION}")
if (MSVC OR (CMAKE_C_SIMULATE_ID STREQUAL "MSVC"))
    summary_row("MSVC runtime" "${MSVC_RUNTIME} (${CMAKE_MSVC_RUNTIME_LIBRARY})")
endif()
if (RUST_PROFILE)
    summary_row("Rust profile" "${RUST_PROFILE}")
else()
    summary_row("Rust profile" "default")
endif()
summary_row("GLFW" "${glfw3_VERSION}")
if (FFMPEG_ROOT)
    summary_row("FFmpeg" "${FFMPEG_ROOT} (FFMPEG_ROOT)")
else()
    summary_row("FFmpeg" "${FFmpeg_INCLUDE_DIR} (system search)")
endif()
summary_options(
    ENABLE_PIC
    BUILD_TESTS
)
message(STATUS "=======================================================")
