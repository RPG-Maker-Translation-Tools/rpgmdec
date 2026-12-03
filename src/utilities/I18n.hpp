#pragma once

#include "Aliases.hpp"

void setRussian(bool enabled);
[[nodiscard]] auto isRussian() -> bool;
[[nodiscard]] auto systemIsRussian() -> bool;

[[nodiscard]] auto translate(const char* key) -> const char*;
[[nodiscard]] auto fill(string_view pattern, std::initializer_list<string_view> args) -> string;

[[nodiscard]] inline auto translated(const char* const key, const std::initializer_list<string_view> args) -> string {
    return fill(translate(key), args);
}
