# rpgmdec

[README in English](./README.md)

<div style="display: flex; align-items: center; justify-content: center">
    <img src="./icons/128px.png" alt="rpgmdec logo" width="128"/>
</div>

RPGMDec - универсальный и лёгкий графический интерфейс для расшифровки и зашифровки архивов и ассетов RPG Maker.

Имена файлов внутри архивов по умолчанию читаются как UTF-8; для архивов старых японских игр выберите нужную кодировку (например, Shift-JIS) в списке кодировок.

Выберите операцию (`Дешифровать архив`, `Зашифровать архив`, `Дешифровать ресурсы` или `Зашифровать ресурсы`) перед импортом файлов или папок. Открытие папки сохраняет структуру подпапок (для шифрования архива требуются подпапки `Audio`, `Graphics`, `Data` или `Fonts`), а отдельные файлы записываются прямо в выходную директорию. Если импортированная папка содержит несколько архивов, программа спросит, какой открыть.

`rpgmdec` написан на C++ с использованием ImGui и следующих библиотек Rust:

- [rpgm-asset-decrypter-lib](https://github.com/rpg-maker-translation-tools/rpgm-asset-decrypter-lib)
- [rpgm-archive-decrypter-lib](https://github.com/rpg-maker-translation-tools/rpgm-archive-decrypter-lib)

Прежнее приложение, целиком написанное на Rust, находится в ветке [`legacy`](https://github.com/RPG-Maker-Translation-Tools/rpgmdec/tree/legacy).

![Превью аудио](./screenshots/audio.png)
![Превью изображения](./screenshots/image.png)

## Установка

Готовые сборки доступны в разделе **[Releases](https://github.com/RPG-Maker-Translation-Tools/rpgmdec/releases/latest)**. Для работы требуются процессор с поддержкой **[x86-64-v2](https://en.wikipedia.org/wiki/X86-64#Microarchitecture_levels)** и OpenGL 3.0.

В Linux для диалогов выбора файлов нужен `zenity` или `kdialog`.

## Использование

Приветственный текст и подсказки `(?)` рядом с каждым параметром объясняют, как пользоваться программой.

## Поддерживаемые форматы

Помимо расшифровки и зашифровки, программа умеет проигрывать аудио и показывать предпросмотр изображений и шрифтов `ttf`/`otf`.

### Расшифровка

- Архивы: `.rgssad`, `.rgss2a`, `.rgss3a`
  - Данные: `rxdata`, `rvdata`, `rvdata2`
  - Изображения: `png`
  - Аудио: `ogg`, `m4a`
  - Шрифты: `ttf`, `otf`
- Ассеты: `.rpgmvp`/`.png_`, `.rpgmvo`/`.ogg_`, `.rpgmvm`/`.m4a_`

### Зашифровка

- Данные: `rxdata`, `rvdata`, `rvdata2`
- Изображения: `png`
- Аудио: `ogg`, `m4a`
- Шрифты: `ttf`, `otf`

## Билдинг

### Зависимости

- CMake 3.25+
- C++23 компилятор (Clang 18+, GCC 13+ или MSVC 2022+)
- C++23 STL (>=libc++23, >=libstdc++13 или MSVC 2022+)
- Rust 1.81
  - cbindgen
- GLFW 3.3+
- FFmpeg 5.1+ (`libavformat`, `libavcodec`, `libswresample`, `libavutil`).
- Кодировки текста: в Windows используется ICU из Windows SDK (`icu.h` и `icuuc.lib`, ищутся через переменные среды `INCLUDE` и `LIB` инструментария MSVC), либо GNU libiconv, если ICU не найден или задано `-DENABLE_ICONV=ON` (в MSYS2 CLANG64 он есть). В остальных системах используется iconv из glibc.
- GoogleTest для тестов.

FFmpeg ищется в `FFMPEG_ROOT` или `CMAKE_PREFIX_PATH`. Зависимости статических библиотек укажите в `FFMPEG_EXTRA_LIBRARIES`.

### Процесс и тестирование

```sh
git clone --depth 1 https://github.com/RPG-Maker-Translation-Tools/rpgmdec
cd rpgmdec
cmake -S . -B build -G Ninja -DBUILD_TESTS=ON
cmake --build build
ctest --test-dir build
```

Приложение будет выведено в `build/target/bin/rpgmdec` (`rpgmdec.exe` на Windows).

В релизах для Linux минималистичные билды FFmpeg и GLFW слинкованы статически. Их билдит скрипт `ci/build-deps.sh <префикс>`; чтобы использовать их, сконфигурируйте проект с `-DCMAKE_PREFIX_PATH=<префикс>`.

## Поддержка

[Я](https://github.com/savannstm), мейнтейнер данного проекта, бедный студентик из Восточной Европы.

Если можете, поддержите нас через:

- [Boosty](https://boosty.to/mcdeimos) (меньше комиссия)
- [Ko-fi](https://ko-fi.com/savannstm)

Даже если не поддержите, мы будем продолжать трудиться.

## Лицензия

Проект лицензирован под [WTFPL](https://www.wtfpl.net/).

Репозиторий содержит софт третьей стороны, лицензированный под другими условиями:

- `src/3rdparty` - сторонние библиотеки:
  - [ImGui](https://github.com/ocornut/imgui), [MIT](licenses/imgui)
  - [miniaudio](https://github.com/mackron/miniaudio), [Unlicense](licenses/miniaudio)
  - [stb](https://github.com/nothings/stb), [Unlicense](licenses/stb)
  - [tinyfiledialogs](https://sourceforge.net/projects/tinyfiledialogs), [zlib](licenses/tinyfiledialogs)
