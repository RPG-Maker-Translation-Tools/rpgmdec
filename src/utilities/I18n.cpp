#include "I18n.hpp"

#ifdef _WIN32
#include <windows.h>
#endif

namespace {
struct Translation {
    string_view english;
    const char* russian;
};

std::atomic<bool> useRussian{ false };

constexpr array RUSSIAN = std::to_array<Translation>({
    { .english = "-Select engine for encryption-", .russian = "-Выберите движок для шифровки-" },
    { .english = "Aborting decryption: {}", .russian = "Прерываем расшифровку: {}" },
    { .english = "Aborting encryption: {}", .russian = "Прерываем зашифровку: {}" },
    { .english = "About", .russian = "О программе" },
    { .english = "About RPGMDec", .russian = "О RPGMDec" },
    { .english = "Add files", .russian = "Добавить файлы" },
    { .english = "Add folder", .russian = "Добавить папку" },
    { .english = "An M4A file cannot supply the full encryption key. Enter the game key or choose an encrypted PNG.",
      .russian = "Из M4A нельзя получить полный ключ. Введите ключ игры или выберите зашифрованный PNG." },
    { .english = "An output buffer is too small.", .russian = "Выходной буфер слишком мал." },
    { .english = "Archive engines: XP, VX and VX Ace.", .russian = "Движки архивов: XP, VX и VX Ace." },
    { .english = "Archive entry {} points outside of the output directory.",
      .russian = "Элемент архива {} указывает за пределы выходной директории." },
    { .english = "Asset encryption requires a key. Set it manually or from file?",
      .russian = "Для шифрования ресурсов требуется ключ. Указать его вручную или загрузить из файла?" },
    { .english =
          "Asset engines: MV and MZ. Only images and audio are encrypted; other files stay as they are. The key can be typed in, or recovered from an encrypted PNG or Ogg asset. If your only encrypted sample is an M4A, use the game key.",
      .russian =
          "Движки ресурсов: MV и MZ. Шифруются только изображения и аудио; остальные файлы остаются без изменений. "
          "Ключ можно ввести вручную или получить из зашифрованного PNG или Ogg. Если единственный зашифрованный образец - "
          "M4A, используйте ключ игры." },
    { .english = "Asset library error {}.", .russian = "Ошибка библиотеки ресурсов {}." },
    { .english = "Asset output path {} is invalid.", .russian = "Недопустимый путь вывода ресурса {}." },
    { .english = "Audio playback failed: {}", .russian = "Не удалось воспроизвести аудио: {}" },
    { .english = "Cancel", .russian = "Отмена" },
    { .english = "Choose an archive by entering its number:\n{}", .russian = "Введите номер архива:\n{}" },
    { .english = "Clear", .russian = "Очистить" },
    { .english = "Conversion failed: {}", .russian = "Ошибка преобразования: {}" },
    { .english = "Creating audio stream failed: {}", .russian = "Создание аудиопотока не удалось: {}" },
    { .english = "Creating directory {} failed: {}", .russian = "Создание директории {} не удалось: {}" },
    { .english = "Decoding the format failed: {}", .russian = "Расшифровка формата не удалась: {}" },
    { .english = "Decrypt", .russian = "Дешифровать" },
    { .english = "Decrypt Archive", .russian = "Дешифровать архив" },
    { .english = "Decrypt Assets", .russian = "Дешифровать ресурсы" },
    { .english = "Decrypting file {} failed: {}", .russian = "Расшифровка файла {} не удалась: {}" },
    { .english = "Decryption ended in {} s. Decrypted entries are put to the {}",
      .russian = "Дешифрование завершено за {} с. Расшифрованные элементы помещены в `{}`" },
    { .english = "Decryption of file {} failed: {}", .russian = "Расшифровка файла {} не удалась: {}" },
    { .english = "Dependencies:", .russian = "Зависимости:" },
    { .english = "Deselect All", .russian = "Снять выделение" },
    { .english = "Encrypt", .russian = "Зашифровать" },
    { .english = "Encrypt Archive", .russian = "Зашифровать архив" },
    { .english = "Encrypt Assets", .russian = "Зашифровать ресурсы" },
    { .english = "Encryption ended in {} s. Encrypted entries are put to the {}",
      .russian = "Шифрование завершено за {} с. Зашифрованные элементы помещены в `{}`" },
    { .english = "Encryption of file {} failed: {}", .russian = "Зашифровка файла {} не удалась: {}" },
    { .english = "Enter Key", .russian = "Ввести ключ" },
    { .english = "Enter the encryption key", .russian = "Введите ключ шифрования" },
    { .english = "Exit", .russian = "Выход" },
    { .english = "File", .russian = "Файл" },
    { .english = "File extension is not one of the supported RPG Maker encrypted asset extensions.",
      .russian = "Расширение файла не относится к поддерживаемым зашифрованным ресурсам RPG Maker." },
    { .english =
          "File names are read as UTF-8 by default. Entries whose names aren't valid in the selected encoding are skipped, and a message says how many. Older Japanese games usually need Shift_JIS. The same encoding is used for names written when packing an archive, so a name must survive encoding and decoding unchanged.",
      .russian =
          "Имена файлов по умолчанию читаются как UTF-8. Элементы, имена которых недопустимы в выбранной кодировке, "
          "пропускаются, и сообщение показывает их количество. Старые японские игры обычно требуют Shift_JIS. Та же "
          "кодировка используется для имён, записываемых при упаковке архива, поэтому имя должно без изменений проходить "
          "кодирование и декодирование." },
    { .english = "Files {} and {} have the same archive path.",
      .russian = "Файлы {} и {} имеют одинаковый путь в архиве." },
    { .english = "Font parsing failed: {}", .russian = "Парсинг шрифта не удался: {}" },
    { .english = "From File", .russian = "Из файла" },
    { .english = "Getting default output device failed.",
      .russian = "Не удалось получить стандартное устройство вывода." },
    { .english = "Help", .russian = "Помощь" },
    { .english = "Invalid PNG header.", .russian = "Недопустимый заголовок PNG." },
    { .english = "Invalid archive number.", .russian = "Неверный номер архива." },
    { .english = "Language", .russian = "Язык" },
    { .english =
          "M4A decryption without the game key reconstructs part of the header. Enter the game key for exact output.",
      .russian =
          "При расшифровке M4A без ключа игры часть заголовка восстанавливается приблизительно. Для точного результата "
          "введите ключ игры." },
    { .english = "Manually", .russian = "Вручную" },
    { .english = "Match case", .russian = "Учитывать регистр" },
    { .english = "No eligible files were found.", .russian = "Подходящие файлы не найдены." },
    { .english =
          "No eligible files were found. Archive encryption requires Audio, Graphics, Data, or Fonts subdirectories.",
      .russian =
          "Подходящие файлы не найдены. Для шифрования архива требуются подпапки Audio, Graphics, Data или Fonts." },
    { .english = "No encryption key entered.", .russian = "Ключ шифрования не введён." },
    { .english = "No files selected.", .russian = "Файлы не выбраны." },
    { .english = "No key is set.", .russian = "Ключ не задан." },
    { .english = "OK", .russian = "ОК" },
    { .english = "Out of memory.", .russian = "Недостаточно памяти." },
    { .english = "Output directory", .russian = "Выходная директория" },
    { .english = "Output directory not specified.", .russian = "Папка вывода не указана." },
    { .english = "Output engine not specified.", .russian = "Модуль вывода не указан." },
    { .english = "Parsing key from string failed: {}", .russian = "Парсинг ключа из текста не удался: {}" },
    { .english = "Pause", .russian = "Пауза" },
    { .english = "Play", .russian = "Воспроизвести" },
    { .english = "Playing audio stream failed: {}", .russian = "Проигрывание аудиопотока не удалось: {}" },
    { .english = "Probing format failed: {}", .russian = "Проверка формата не удалась: {}" },
    { .english = "RPGMDec {}\nLicensed under WTFPL\nRepository: https://github.com/rpg-maker-translation-tools/rpgmdec",
      .russian =
          "RPGMDec {}\nЛицензировано под WTFPL\nРепозиторий: https://github.com/rpg-maker-translation-tools/rpgmdec" },
    { .english = "Reading file {} failed: {}", .russian = "Чтение файла {} не удалось: {}" },
    { .english = "Reconstruct Header", .russian = "Восстановить заголовок" },
    { .english = "Remove", .russian = "Удалить" },
    { .english = "Search", .russian = "Поиск" },
    { .english = "Select All", .russian = "Выбрать всё" },
    { .english = "Select Encrypted File", .russian = "Выберите зашифрованный файл" },
    { .english = "Select Output Directory", .russian = "Выбрать выходную директорию" },
    { .english =
          "Select whether to decrypt an archive or assets, then drop files/folders into the window or press `Add files`. Switching operations clears the list. Opening a folder keeps its subdirectory structure; individual files are written directly to the output. Select files to decrypt only those, or select one to preview it. Set an output directory, then press Decrypt.",
      .russian =
          "Выберите, нужно ли расшифровать архив или ресурсы, затем перетащите файлы/папки в окно или нажмите \"Добавить файлы\". "
          "Переключение операции очищает список. Открытие папки сохраняет её структуру подпапок; отдельные файлы записываются прямо в выходную директорию. "
          "Выделите файлы, чтобы расшифровать только их, или выберите один для предпросмотра. Укажите выходную директорию и нажмите \"Дешифровать\"." },
    { .english =
          "Select whether to encrypt an archive or assets, then drop files/folders into the window or press `Add files`. Switching operations clears the list. For assets, opening a folder keeps its subdirectory structure and individual files are written directly to the output. To pack an archive, the input directory must have Audio, Graphics, Fonts, or Data subdirectories. Set an output directory and an engine, then press Encrypt.",
      .russian =
          "Выберите, нужно ли зашифровать архив или ресурсы, затем перетащите файлы/папки в окно или нажмите \"Добавить файлы\". "
          "Переключение операции очищает список. Для ресурсов открытие папки сохраняет её структуру подпапок, а отдельные файлы записываются прямо в выходную директорию. "
          "Для упаковки архива входная директория должна содержать подпапки Audio, Graphics, Fonts или Data. Укажите выходную директорию и движок, затем нажмите \"Зашифровать\"." },
    { .english = "Several files would be written to {}.", .russian = "Несколько файлов были бы записаны в {}." },
    { .english = "Text can't be represented in the encoding.",
      .russian = "Текст невозможно представить в выбранной кодировке." },
    { .english = "The audio device stopped.", .russian = "Аудиоустройство остановлено." },
    { .english = "The drop does not contain valid local paths.",
      .russian = "При перетаскивании не получены допустимые локальные пути." },
    { .english = "The file doesn't start with the RPG Maker header.",
      .russian = "Файл не начинается с заголовка RPG Maker." },
    { .english = "The file ends unexpectedly.", .russian = "Файл неожиданно закончился." },
    { .english = "The file is not a font.", .russian = "Файл не является шрифтом." },
    { .english = "The file isn't an asset of its type.", .russian = "Файл не является ресурсом указанного типа." },
    { .english = "The key is not 32 characters long.", .russian = "Длина ключа не равна 32 символам." },
    { .english = "The key is not hexadecimal.", .russian = "Ключ не является шестнадцатеричным." },
    { .english = "The key is not valid UTF-8.", .russian = "Ключ не является корректным UTF-8." },
    { .english = "This archive entry is too large to preview. Extract it to open it.",
      .russian = "Содержимое слишком велико для предпросмотра. Извлеките файл, чтобы открыть его." },
    { .english = "This file is too large to preview.", .russian = "Файл слишком велик для предпросмотра." },
    { .english = "This image is too large to preview.", .russian = "Изображение слишком велико для предпросмотра." },
    { .english =
          "Type the output directory in or pick it with `Select Output Directory`. Each successful operation creates its own timestamped folder in local time. A failed operation discards its temporary output.",
      .russian =
          "Введите выходную директорию или выберите её кнопкой \"Выбрать выходную директорию\". Каждая успешная операция "
          "создаёт отдельную папку с отметкой местного времени. При ошибке временные файлы операции удаляются." },
    { .english = "Unable to find playable track", .russian = "Не удалось найти проигрываемую дорожку" },
    { .english = "Unable to parse PNG data from the file: {}",
      .russian = "Не удалось разобрать данные PNG из файла: {}" },
    { .english = "Unsupported asset type.", .russian = "Неподдерживаемый тип ресурса." },
    { .english = "Unsupported conversion from {} to {}.", .russian = "Неподдерживаемое преобразование из {} в {}." },
    { .english = "Unsupported conversion from {} to {}: {}",
      .russian = "Неподдерживаемое преобразование из {} в {}: {}" },
    { .english = "Volume", .russian = "Громкость" },
    { .english = "Working...", .russian = "Выполняется..." },
    { .english = "Writing file {} failed: {}", .russian = "Запись файла {} не удалась: {}" },
    { .english = "{} can't be represented in {}. Pick another encoding in the encoding selector.",
      .russian = "{} невозможно представить в кодировке {}. Выберите другую кодировку в списке кодировок." },
    { .english =
          "{} entries were skipped, their names aren't valid {}. Pick another encoding in the encoding selector.",
      .russian =
          "Пропущено элементов: {}, их имена недопустимы в кодировке {}. Выберите другую кодировку в списке кодировок." },
    { .english = "{}: Binary file contents can't be displayed.",
      .russian = "{}: Содержимое двоичного файла не может быть отображено." },
    { .english = "{}: Unsupported file extension. If it's something that can be displayed, open an issue in our GitHub "
                 "repository.",
      .russian =
          "{}: Неподдерживаемое расширение файла. Если это что-то, что должно отображаться, создайте обращение в нашем "
          "репозитории GitHub." },
});

static_assert(ranges::is_sorted(RUSSIAN, {}, &Translation::english));
}  // namespace

void setRussian(const bool enabled) {
    useRussian.store(enabled, std::memory_order_relaxed);
}

auto isRussian() -> bool {
    return useRussian.load(std::memory_order_relaxed);
}

auto systemIsRussian() -> bool {
#ifdef _WIN32
    return PRIMARYLANGID(GetUserDefaultUILanguage()) == LANG_RUSSIAN;
#else
    for (const char* const name : { "LC_ALL", "LC_MESSAGES", "LANG" }) {
        if (const char* const value = getenv(name); value != nullptr && *value != '\0') {
            return string_view{ value }.starts_with("ru");
        }
    }

    return false;
#endif
}

namespace {
auto lookupRussian(const string_view key) -> const char* {
    // An iterator, which is a pointer only in some standard libraries.
    const auto found = ranges::lower_bound(RUSSIAN, key, {}, &Translation::english);  // NOLINT(*-qualified-auto)
    return found != RUSSIAN.end() && found->english == key ? found->russian : nullptr;
}
}  // namespace

auto translate(const char* const key) -> const char* {
    if (!isRussian()) {
        return key;
    }

    const char* const russian = lookupRussian(key);
    return russian != nullptr ? russian : key;
}

auto fill(const string_view pattern, const std::initializer_list<string_view> args) -> string {
    usize size = pattern.size();

    for (const string_view arg : args) {
        size += arg.size();
    }

    string result;
    result.reserve(size);
    usize start = 0;

    for (const string_view arg : args) {
        const usize slot = pattern.find("{}", start);

        if (slot == string_view::npos) {
            break;
        }

        result.append(pattern.substr(start, slot - start)).append(arg);
        start = slot + 2;
    }

    result.append(pattern.substr(start));
    return result;
}
