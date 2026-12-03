#pragma once

#include <algorithm>
#include <array>
#include <atomic>
#include <bit>
#include <bitset>
#include <charconv>
#include <chrono>
#include <climits>
#include <cmath>
#include <concepts>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <deque>
#include <expected>
#include <filesystem>
#include <functional>
#include <initializer_list>
#include <iostream>
#include <memory>
#include <mutex>
#include <optional>
#include <ranges>
#include <span>
#include <string>
#include <thread>
#include <tuple>
#include <type_traits>
#include <unordered_map>
#include <unordered_set>
#include <utility>
#include <variant>
#include <vector>

using namespace std::literals::string_view_literals;

namespace fs = std::filesystem;
namespace views = std::views;
namespace ranges = std::ranges;
namespace chrono = std::chrono;

using usize = std::size_t;
using isize = std::intptr_t;
using u8 = std::uint8_t;
using u16 = std::uint16_t;
using u32 = std::uint32_t;
using u64 = std::uint64_t;
using i8 = std::int8_t;
using i16 = std::int16_t;
using i32 = std::int32_t;
using i64 = std::int64_t;
using f32 = float;
using f64 = double;
using wchar = wchar_t;

using atomicBool = std::atomic_bool;
using atomicU8 = std::atomic_uint8_t;
using atomicI8 = std::atomic_int8_t;
using atomicU16 = std::atomic_uint16_t;
using atomicI16 = std::atomic_int16_t;
using atomicU32 = std::atomic_uint32_t;
using atomicI32 = std::atomic_int32_t;
using atomicU64 = std::atomic_uint64_t;
using atomicI64 = std::atomic_int64_t;
using atomicF32 = std::atomic<f32>;
using atomicF64 = std::atomic<f64>;

using fs::path;
using std::array;
using std::bitset;
using std::cerr;
using std::cout;
using std::deque;
using std::error_code;
using std::expected;
using std::function;
using std::jthread;
using std::make_shared;
using std::make_unique;
using std::mutex;
using std::nullopt;
using std::optional;
using std::pair;
using std::shared_ptr;
using std::span;
using std::string;
using std::string_view;
using std::tuple;
using std::unique_ptr;
using std::unordered_map;
using std::unordered_set;
using std::variant;
using std::vector;
using std::wstring;
using std::wstring_view;

using std::ceil;
using std::ceilf;
using std::ceill;
using std::clamp;
using std::log;
using std::log10;
using std::log10f;
using std::log10l;
using std::log2;
using std::log2f;
using std::log2l;
using std::logf;
using std::logl;
using std::lround;
using std::lroundf;
using std::lroundl;
using std::max;
using std::min;
using std::round;
using std::roundf;
using std::roundl;

template <typename T, typename E = std::string>
using Result = std::expected<T, E>;
template <typename E>
using Err = std::unexpected<E>;
