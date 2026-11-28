# rpgmdec

[README in English](./README.md)

<div style="display: flex; align-items: center; justify-content: center">
    <img src="./icons/128px.png" alt="rpgmdec logo" width="128"/>
</div>

RPGMDec — универсальный и лёгкий (1 МБ) графический интерфейс для расшифровки и зашифровки архивов и ассетов RPG Maker.

Имена файлов внутри архивов по умолчанию читаются как UTF-8; для архивов старых японских игр выберите нужную кодировку (например, Shift-JIS) в меню `Кодировка`.

При открытии папки выбирайте корневую директорию игры, чтобы сохранить относительные пути ресурсов. Поддерживаются как папки `www` (MV), так и папки MZ с директориями `img` или `audio` верхнего уровня. Если папка содержит несколько архивов или подходит для нескольких операций, программа предложит выбрать нужную.

`rpgmdec` построен на следующих библиотеках Rust:

- [rpgm-asset-decrypter-lib](https://github.com/rpg-maker-translation-tools/rpgm-asset-decrypter-lib)
- [rpgm-archive-decrypter-lib](https://github.com/rpg-maker-translation-tools/rpgm-archive-decrypter-lib)

![Превью аудио](./screenshots/audio.png)
![Превью изображения](./screenshots/image.png)

## Установка

Готовые сборки доступны в разделе **Releases**. Для работы требуется процессор с поддержкой **[x86-64-v2](https://en.wikipedia.org/wiki/X86-64#Microarchitecture_levels)**.

## Использование

См. [Помощь](./docs/help-ru.md).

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

## Сборка

Потребуются Rust `1.88`, CMake и компилятор C++, так как по умолчанию FLTK собирается из исходников (см. `system-fltk`). Список системных пакетов для Linux приведён в `.github/workflows/release.yml`.

```bash
git clone https://github.com/RPG-Maker-Translation-Tools/rpgmdec
cd rpgmdec
cargo build --release
```

## Поддержка

[Я](https://github.com/savannstm), сопровождающий этого проекта — бедный студент колледжа из Восточной Европы.

Если хотите поддержать проект:

- [Boosty](https://boosty.to/mcdeimos) (меньше комиссия)
- [Ko-fi](https://ko-fi.com/savannstm)

Даже если нет — мы всё равно продолжим развивать проект.

## Лицензия

Проект распространяется под лицензией [WTFPL](https://www.wtfpl.net/).
