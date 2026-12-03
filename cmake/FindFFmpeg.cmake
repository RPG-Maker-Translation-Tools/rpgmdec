# Finds the four FFmpeg libraries the audio preview decodes with and exposes them as FFmpeg::FFmpeg.
#
#   libavformat    - demuxing
#   libavcodec     - decoding
#   libswresample  - whatever sample format a decoder produced, to interleaved float
#   libavutil      - frames, rescaling, errors
#
# The libraries are looked for under CMAKE_PREFIX_PATH and FFMPEG_ROOT. A static build has to name the
# libraries' own dependencies in FFMPEG_EXTRA_LIBRARIES, since nothing else supplies them.

set(FFMPEG_ROOT "" CACHE PATH "Root of an FFmpeg install (contains include/ and lib/)")

set(FFMPEG_EXTRA_LIBRARIES "" CACHE STRING
    "Additional link dependencies of this FFmpeg build (e.g. bcrypt;secur32;ws2_32)"
)

set(_ffmpeg_components avformat avcodec swresample avutil)

# A missing FFMPEG_ROOT would otherwise fall back to whatever FFmpeg the system has
if (FFMPEG_ROOT AND NOT IS_DIRECTORY "${FFMPEG_ROOT}")
    message(FATAL_ERROR "FFMPEG_ROOT does not exist: '${FFMPEG_ROOT}'")
endif()

set(_ffmpeg_prefixes "")

if (FFMPEG_ROOT)
    list(APPEND _ffmpeg_prefixes "${FFMPEG_ROOT}")
endif()

list(APPEND _ffmpeg_prefixes ${CMAKE_PREFIX_PATH})

find_path(FFmpeg_INCLUDE_DIR NAMES libavformat/avformat.h HINTS ${_ffmpeg_prefixes} PATH_SUFFIXES include)

set(_ffmpeg_libraries "")

foreach (component IN LISTS _ffmpeg_components)
    find_library(FFmpeg_${component}_LIBRARY NAMES ${component} HINTS ${_ffmpeg_prefixes} PATH_SUFFIXES lib)
    list(APPEND _ffmpeg_libraries "${FFmpeg_${component}_LIBRARY}")
endforeach()

# FFmpeg has no version of its own in the headers; libavutil's is the one reported (FFmpeg 5.1 is libavutil 57.28)
if (FFmpeg_INCLUDE_DIR AND EXISTS "${FFmpeg_INCLUDE_DIR}/libavutil/version.h")
    foreach (_part MAJOR MINOR MICRO)
        file(STRINGS "${FFmpeg_INCLUDE_DIR}/libavutil/version.h" _line
            REGEX "^#define[ \t]+LIBAVUTIL_VERSION_${_part}[ \t]+[0-9]+")
        string(REGEX REPLACE ".*LIBAVUTIL_VERSION_${_part}[ \t]+([0-9]+).*" "\\1" _FFMPEG_VERSION_${_part} "${_line}")
    endforeach()
    set(FFmpeg_VERSION "${_FFMPEG_VERSION_MAJOR}.${_FFMPEG_VERSION_MINOR}.${_FFMPEG_VERSION_MICRO}")
endif()

include(FindPackageHandleStandardArgs)
find_package_handle_standard_args(FFmpeg
    REQUIRED_VARS FFmpeg_INCLUDE_DIR FFmpeg_avformat_LIBRARY FFmpeg_avcodec_LIBRARY
                  FFmpeg_swresample_LIBRARY FFmpeg_avutil_LIBRARY
    VERSION_VAR FFmpeg_VERSION
)

if (FFmpeg_FOUND)
    add_library(FFmpeg::FFmpeg INTERFACE IMPORTED)
    target_include_directories(FFmpeg::FFmpeg INTERFACE "${FFmpeg_INCLUDE_DIR}")

    # dependents before dependencies, which is the order a static link resolves in
    target_link_libraries(FFmpeg::FFmpeg INTERFACE ${_ffmpeg_libraries} ${FFMPEG_EXTRA_LIBRARIES})
endif()
