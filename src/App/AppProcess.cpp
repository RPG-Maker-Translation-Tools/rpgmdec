#include "App.hpp"
#include "I18n.hpp"
#include "Utils.hpp"

#include <cstdio>

namespace {
constexpr auto abortKey(const bool decrypt) -> const char* {
    return decrypt ? "Aborting decryption: {}" : "Aborting encryption: {}";
}
}  // namespace

template <class Work>
void App::publish(const fs::path& output, Work work) {
    const bool decrypt = isDecrypt(state);
    const auto started = chrono::steady_clock::now();

    tasks.run([output, decrypt, work = std::move(work)] -> Result<fs::path> {
        return runStagedOutput(output, work).transform_error([decrypt](const string& reason) -> string {
            return translated(abortKey(decrypt), { reason });
        });
    }, [this, decrypt, started](const Result<fs::path>& published) -> void {
        if (!published) {
            dialogs.message(published.error());
            return;
        }

        const chrono::duration<f64> elapsed = chrono::steady_clock::now() - started;
        array<char, 32> elapsedText{};
        std::snprintf(elapsedText.data(), elapsedText.size(), "%.1f", elapsed.count());

        dialogs.message(translated(
            decrypt ? "Decryption ended in {} s. Decrypted entries are put to the {}"
                    : "Encryption ended in {} s. Encrypted entries are put to the {}",
            { elapsedText.data(), pathToUtf8(*published) }
        ));
    });
}

void App::abortRun(const string_view reason) {
    dialogs.message(translated(abortKey(isDecrypt(state)), { reason }));
}

void App::process() {
    const vector<usize> rows = selectedRows();

    if (rows.empty()) {
        dialogs.message(translate("No files selected."));
        return;
    }

    if (outputDir.empty()) {
        dialogs.message(translate("Output directory not specified."));
        return;
    }

    const bool decrypt = isDecrypt(state);

    if (!decrypt && engine < 0) {
        dialogs.message(translate("Output engine not specified."));
        return;
    }

    const string archiveExtension = lowerExtension(archivePath);
    const string baseName = outputDirName(archiveExtension.empty() ? "www"sv : archiveExtension, decrypt);
    const fs::path outputRoot = outputDirPath ? *outputDirPath : pathFromUtf8(outputDir);
    fs::path output = outputRoot / baseName;
    error_code existsError;

    for (usize suffix = 2; fs::exists(output, existsError); suffix++) {
        output = outputRoot / (baseName + '-' + std::to_string(suffix));
    }

    if (state == State::DecryptArchive) {
        vector<ArchiveFile> entries;
        entries.reserve(rows.size());

        for (const usize row : rows) {
            entries.push_back(archiveFiles[row]);
        }

        publish(output, [raw = archive.get(), entries = std::move(entries)](const fs::path& staging) -> Result<void> {
            return checkDuplicateOutputs(entries, &ArchiveFile::path).and_then([&] -> Result<void> {
                return writeArchiveEntries(raw, entries, staging);
            });
        });
    } else if (state == State::EncryptArchive) {
        vector<ArchiveInput> inputs;
        inputs.reserve(rows.size());

        for (const usize row : rows) {
            inputs.push_back({ .file = assets[row].path, .relative = assets[row].relative });
        }

        publish(
            output,
            [inputs = std::move(inputs),
             target = archiveTarget(static_cast<usize>(engine)),
             encodingName = string_view{ encodings()[static_cast<usize>(encodingIndex)].name },
             chosen = encoding()](const fs::path& staging) -> Result<void> {
            const auto sources = archiveSources(inputs, chosen, encodingName);

            if (!sources) {
                return Err(sources.error());
            }

            fs::path path = staging / "Game.";
            path.replace_extension(fs::path{ target.extension });
            return writeArchive(path, *sources, target.vxace);
        }
        );
    } else {
        processAssets(rows, output);
    }
}

auto App::assetJobs(const vector<usize>& rows, const bool decrypt) const -> Result<vector<App::AssetJob>> {
    vector<AssetJob> jobs;
    jobs.reserve(rows.size());

    for (const usize row : rows) {
        const Asset& asset = assets[row];
        optional<AssetKind> kind;

        if (!decrypt) {
            kind = encryptedAssetKind(asset.path, engine == 1);
        } else if (const auto type = encryptedFileType(lowerExtension(asset.path))) {
            kind = AssetKind{ .extension = decryptedExtension(*type), .type = *type };
        }

        if (!kind) {
            continue;
        }

        auto relative = checkedAssetOutput(asset.relative, kind->extension);

        if (!relative) {
            return Err(relative.error());
        }

        jobs.push_back({ .path = asset.path, .relative = std::move(*relative), .type = kind->type });
    }

    if (const auto unique = checkDuplicateOutputs(jobs, &AssetJob::relative); !unique) {
        return Err(unique.error());
    }

    return jobs;
}

void App::askForKey(vector<AssetJob> pending, const fs::path& target) {
    dialogs.input(
        translate("Enter the encryption key"),
        {},
        [this, pending = std::move(pending), target](const i32 button, const string& input) -> void {
        if (button != 0) {
            return;
        }

        auto key = keyFromText(input);

        if (!key) {
            abortRun(key.error());
            return;
        }

        runAssetJobs(pending, target, std::move(*key));
    }
    );
}

void App::processAssets(const vector<usize>& rows, const fs::path& output) {
    const bool decrypt = state == State::DecryptAsset;
    auto jobs = assetJobs(rows, decrypt);

    if (!jobs) {
        abortRun(jobs.error());
        return;
    }

    if (decrypt) {
        if (!ranges::contains(*jobs, RpgFileType::M4a, &AssetJob::type)) {
            runAssetJobs(std::move(*jobs), output, nullptr);
            return;
        }

        dialogs.choice(
            translate(
                "M4A decryption without the game key reconstructs part of the header. Enter the game key for "
                "exact output."
            ),
            { translate("Enter Key"), translate("Reconstruct Header"), translate("Cancel") },
            [this, jobs = std::move(*jobs), output](const i32 button, const string&) -> void {
            if (button == 0) {
                askForKey(jobs, output);
            } else if (button == 1) {
                runAssetJobs(jobs, output, nullptr);
            }
        }
        );
        return;
    }

    dialogs.choice(
        translate("Asset encryption requires a key. Set it manually or from file?"),
        { translate("Manually"), translate("From File"), translate("Cancel") },
        [this, jobs = std::move(*jobs), output](const i32 button, const string&) -> void {
        if (button == 0) {
            askForKey(jobs, output);
            return;
        }

        if (button != 1) {
            return;
        }

        const auto file = pickFile(translate("Select Encrypted File"));

        if (!file) {
            return;
        }

        auto key = keyFromFile(*file);

        if (!key) {
            abortRun(key.error());
            return;
        }

        runAssetJobs(jobs, output, std::move(*key));
    }
    );
}

void App::runAssetJobs(vector<AssetJob> jobs, const fs::path& output, KeyPtr key) {
    const bool decrypt = state == State::DecryptAsset;

    publish(output, [jobs = std::move(jobs), key = std::move(key), decrypt](const fs::path& staging) -> Result<void> {
        for (const AssetJob& job : jobs) {
            const fs::path target = staging / job.relative;
            const auto done =
                decrypt ? decryptAssetTo(job.path, job.type, target, job.type == RpgFileType::M4a ? key.get() : nullptr)
                        : encryptAssetTo(job.path, key.get(), target);

            if (!done) {
                return done;
            }
        }

        return {};
    });
}
