use std::{io, path::Path, sync::atomic::AtomicBool};

pub static USE_RUSSIAN: AtomicBool = AtomicBool::new(false);

pub const RUSSIAN: &[(&str, &str)] = &[
    ("&File/Exit\t", "&Файл/Выход\t"),
    ("&File/Open File\t", "&Файл/Открыть файл\t"),
    ("&File/Open Folder\t", "&Файл/Открыть папку\t"),
    ("&Help/About\t", "&Помощь/О программе\t"),
    ("&Help/Help\t", "&Помощь/Помощь\t"),
    ("&Language/English\t", "&Язык/English\t"),
    ("&Language/Русский\t", "&Язык/Русский\t"),
    (
        "-Select engine for encryption-",
        "-Выберите движок для шифровки-",
    ),
    ("Aborting decryption: {}", "Прерываем расшифровку: {}"),
    ("Aborting encryption: {}", "Прерываем зашифровку: {}"),
    ("About RPGMDec", "О RPGMDec"),
    (
        "An M4A file cannot supply the full encryption key. Enter the game key \
         or choose an encrypted PNG.",
        "Из M4A нельзя получить полный ключ. Введите ключ игры или выберите \
         зашифрованный PNG.",
    ),
    (
        "Archive entry {} points outside of the output directory.",
        "Элемент архива {} указывает за пределы выходной директории.",
    ),
    (
        "Asset encryption requires a key. Set it manually or from file?",
        "Для шифрования ресурсов требуется ключ. Указать его вручную или \
         загрузить из файла?",
    ),
    (
        "Asset output path {} is invalid.",
        "Недопустимый путь вывода ресурса {}.",
    ),
    (
        "Audio playback failed: {}",
        "Не удалось воспроизвести аудио: {}",
    ),
    (
        "Choose an operation by entering its number:\n{}",
        "Введите номер операции:\n{}",
    ),
    ("Clear", "Очистить"),
    (
        "Creating audio stream failed: {}",
        "Создание аудиопотока не удалось: {}",
    ),
    (
        "Creating directory {} failed: {}",
        "Создание директории {} не удалось: {}",
    ),
    (
        "Decoding the format failed: {}",
        "Расшифровка формата не удалась: {}",
    ),
    ("Decrypt", "Дешифровать"),
    ("Decrypt archive {}", "Расшифровать архив {}"),
    ("Decrypt assets", "Расшифровать ресурсы"),
    (
        "Decrypting file {} failed: {}",
        "Расшифровка файла {} не удалась: {}",
    ),
    (
        "Decryption ended. Decrypted entries are put to the {}",
        "Дешифрование завершено. Расшифрованные элементы помещены в `{}`",
    ),
    (
        "Decryption of file {} failed: {}",
        "Расшифровка файла {} не удалась: {}",
    ),
    ("Deselect All", "Снять выделение"),
    (
        "Drop files/folders into the window or use `Open File`/`Open Folder` \
         in the `File` menu.",
        "Добавьте файлы/папки перетаскиванием, либо используйте пункты \
         «Открыть файл» / «Открыть папку» в меню «Файл».",
    ),
    ("Encrypt", "Зашифровать"),
    ("Encrypt assets", "Зашифровать ресурсы"),
    (
        "Encrypted Assets/Archives \
         (*.{rpgmvp,rpgmvo,rpgmvm,png_,ogg_,m4a_,rgssad,rgss2a,rgss3a})\t",
        "Зашифрованные ассеты/архивы \
         (*.{rpgmvp,rpgmvo,rpgmvm,png_,ogg_,m4a_,rgssad,rgss2a,rgss3a})\t",
    ),
    (
        "Encryption ended. Encrypted entries are put to the {}",
        "Шифрование завершено. Зашифрованные элементы помещены в `{}`",
    ),
    (
        "Encryption of file {} failed: {}",
        "Зашифровка файла {} не удалась: {}",
    ),
    ("Enter Key", "Ввести ключ"),
    ("Enter the encryption key", "Введите ключ шифрования"),
    (
        "Files {} and {} have the same archive path.",
        "Файлы {} и {} имеют одинаковый путь в архиве.",
    ),
    ("Font parsing failed: {}", "Парсинг шрифта не удался: {}"),
    ("From File", "Из файла"),
    (
        "Getting default output device failed.",
        "Не удалось получить стандартное устройство вывода.",
    ),
    ("Invalid PNG header.", "Недопустимый заголовок PNG."),
    ("Invalid operation number.", "Неверный номер операции."),
    (
        "M4A decryption without the game key reconstructs part of the header. \
         Enter the game key for exact output.",
        "При расшифровке M4A без ключа игры часть заголовка восстанавливается \
         приблизительно. Для точного результата введите ключ игры.",
    ),
    ("Manually", "Вручную"),
    ("No eligible files were found.", "Подходящие файлы не найдены."),
    ("No encryption key entered.", "Ключ шифрования не введён."),
    ("No files selected.", "Файлы не выбраны."),
    ("OK", "ОК"),
    (
        "Output directory does not exist.",
        "Папка вывода не существует.",
    ),
    (
        "Output directory is not a directory.",
        "Папка вывода не является директорией.",
    ),
    (
        "Output directory not specified.",
        "Папка вывода не указана.",
    ),
    ("Output engine not specified.", "Модуль вывода не указан."),
    ("Pack archive", "Создать архив"),
    (
        "Parsing key from string failed: {}",
        "Парсинг ключа из текста не удался: {}",
    ),
    ("Passed path is not a file.", "Указанный путь не является файлом."),
    ("Pause", "Пауза"),
    ("Play", "Воспроизвести"),
    (
        "Playing audio stream failed: {}",
        "Проигрывание аудиопотока не удалось: {}",
    ),
    ("Probing format failed: {}", "Проверка формата не удалась: {}"),
    (
        "RPGMDec {}\nLicensed under WTFPL\nRepository: \
         https://github.com/rpg-maker-translation-tools/rpgmdec\nFLTK {}",
        "RPGMDec {}\nЛицензировано под WTFPL\nРепозиторий: \
         https://github.com/rpg-maker-translation-tools/rpgmdec\nFLTK {}",
    ),
    ("Reading file {} failed: {}", "Чтение файла {} не удалось: {}"),
    ("Reconstruct Header", "Восстановить заголовок"),
    ("Remove", "Удалить"),
    ("Select All", "Выбрать всё"),
    ("Select Encrypted File", "Выберите зашифрованный файл"),
    ("Select File", "Выберите файл"),
    ("Select Folder", "Выберите папку"),
    ("Select Output Directory", "Выбрать выходную директорию"),
    (
        "Several files would be written to {}.",
        "Несколько файлов были бы записаны в {}.",
    ),
    ("Stop", "Стоп"),
    (
        "The drop does not contain valid local paths.",
        "При перетаскивании не получены допустимые локальные пути.",
    ),
    (
        "This archive entry is too large to preview. Extract it to open it.",
        "Содержимое слишком велико для предпросмотра. Извлеките файл, чтобы \
         открыть его.",
    ),
    (
        "This file is too large to preview.",
        "Файл слишком велик для предпросмотра.",
    ),
    (
        "This image is too large to preview.",
        "Изображение слишком велико для предпросмотра.",
    ),
    (
        "Unable to find playable track",
        "Не удалось найти проигрываемую дорожку",
    ),
    (
        "Unable to parse PNG data from the file: {}",
        "Не удалось разобрать данные PNG из файла: {}",
    ),
    ("Writing file {} failed: {}", "Запись файла {} не удалась: {}"),
    (
        "{} can't be represented in {}. Pick another encoding in the \
         encoding selector.",
        "{} невозможно представить в кодировке {}. Выберите другую кодировку в \
         списке кодировок.",
    ),
    (
        "{} entries were skipped, their names aren't valid {}. Pick another \
         encoding in the encoding selector.",
        "Пропущено элементов: {}, их имена недопустимы в кодировке {}. \
         Выберите другую кодировку в списке кодировок.",
    ),
    ("{} is not valid Unicode.", "{} не является корректным Unicode."),
    (
        "{}: Binary file contents can't be displayed.",
        "{}: Содержимое двоичного файла не может быть отображено.",
    ),
    (
        "{}: Unsupported file extension. If it's something that can be \
         displayed, open an issue in our GitHub repository.",
        "{}: Неподдерживаемое расширение файла. Если это что-то, что должно \
         отображаться, создайте обращение в нашем репозитории GitHub.",
    ),
];

pub fn lookup_russian(key: &'static str) -> Option<&'static str> {
    RUSSIAN
        .binary_search_by_key(&key, |&(en, _)| en)
        .ok()
        .map(|index| RUSSIAN[index].1)
}

macro_rules! tr {
    ($k:expr) => {{
        let key: &'static str = $k;
        if $crate::i18n::USE_RUSSIAN
            .load(::std::sync::atomic::Ordering::Relaxed)
        {
            $crate::i18n::lookup_russian(key).unwrap_or(key)
        } else {
            key
        }
    }};
}

pub fn fmt1(template: &str, arg: &str) -> String {
    template.replacen("{}", arg, 1)
}

/// Fills the first two `{}` of `template`.
pub fn fmt2(template: &str, first: &str, second: &str) -> String {
    let Some((prefix, rest)) = template.split_once("{}") else {
        return template.to_owned();
    };
    let Some((middle, suffix)) = rest.split_once("{}") else {
        return [prefix, first, rest].concat();
    };
    [prefix, first, middle, second, suffix].concat()
}

/// `template` with the path and the error filled in.
pub fn path_error(template: &str, path: &Path, err: &impl ToString) -> String {
    fmt2(template, &path.to_string_lossy(), &err.to_string())
}

pub fn write_error(path: &Path, err: &io::Error) -> String {
    path_error(tr!("Writing file {} failed: {}"), path, err)
}

pub(crate) use tr;
