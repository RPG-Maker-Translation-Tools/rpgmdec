#pragma once

#include "AudioPlayer.hpp"
#include "Crypto.hpp"
#include "Dialogs.hpp"
#include "ImageView.hpp"
#include "Task.hpp"
#include "imgui.h"

class App {
   public:
    App();

    void attach(GLFWwindow* window);
    void update();
    void draw();

    [[nodiscard]] auto animating() const -> bool { return tasks.busy() || (player != nullptr && !player->isPaused()); }

    [[nodiscard]] auto quitRequested() const -> bool { return quit; }

   private:
    enum class Pane : u8 {
        Message,
        Image,
        Audio,
        Font
    };

    struct Asset {
        fs::path path;
        fs::path relative;
        fs::path display;
        string label;
    };

    struct AssetJob {
        fs::path path;
        fs::path relative;
        RpgFileType type;
    };

    static constexpr const char* WELCOME_DECRYPT =
        "Select whether to decrypt an archive or assets, then drop files/folders into the window or press `Add files`. Switching operations clears the list. Opening a folder keeps its subdirectory structure; individual files are written directly to the output. Select files to decrypt only those, or select one to preview it. Set an output directory, then press Decrypt.";
    static constexpr const char* WELCOME_ENCRYPT =
        "Select whether to encrypt an archive or assets, then drop files/folders into the window or press `Add files`. Switching operations clears the list. For assets, opening a folder keeps its subdirectory structure and individual files are written directly to the output. To pack an archive, the input directory must have Audio, Graphics, Fonts, or Data subdirectories. Set an output directory and an engine, then press Encrypt.";

    [[nodiscard]] static auto label(const char* key) -> const string&;
    void drop(vector<fs::path> paths, ImVec2 position);
    void paste(string_view text);
    void drawMenu();
    void drawOptions();
    void drawFileList();
    void drawButtons();
    void drawAbout();
    void handleShortcuts();
    void clear();
    void removeSelected();
    void importPaths(vector<fs::path> paths);
    void chooseArchive(vector<ImportedFile> files);
    void applyImport(vector<ImportedFile> files);
    void openArchive(const fs::path& path);
    void changeEncoding(i32 index);
    void installArchiveIndex(ArchiveIndex index);
    [[nodiscard]] auto rowCount() const -> usize;
    [[nodiscard]] auto rowLabel(usize row) const -> const string&;
    [[nodiscard]] auto selectedRows() const -> vector<usize>;
    [[nodiscard]] auto currentSelection() const -> optional<usize>;

    [[nodiscard]] auto encoding() const -> TextEncoding { return static_cast<TextEncoding>(encodingIndex); }

    void preview(usize row, bool autoplay = false);
    void resetPreview();
    void showMessage(string text);
    void previewError(string text);
    void showFont(vector<u8> bytes);
    void startPlayback();
    void stopPlayback();
    void play();
    void drawPreview();
    void drawAudioControls();

    void process();
    [[nodiscard]] auto assetJobs(const vector<usize>& rows, bool decrypt) const -> Result<vector<AssetJob>>;
    void askForKey(vector<AssetJob> pending, const fs::path& target);
    void processAssets(const vector<usize>& rows, const fs::path& output);
    void runAssetJobs(vector<AssetJob> jobs, const fs::path& output, KeyPtr key);
    template <class Work>
    void publish(const fs::path& output, Work work);
    void abortRun(string_view reason);

    Dialogs dialogs;
    ImGuiSelectionBasicStorage selection;
    unordered_set<usize> removedEntries;
    optional<string> paneMessage;
    vector<ArchiveFile> archiveFiles;
    vector<Asset> assets;
    fs::path archivePath;
    optional<fs::path> outputDirPath;
    string outputDir;
    string searchText;
    /// Real row indices that pass the search filter, rebuilt every frame by drawFileList.
    vector<usize> visibleRows;
    ImageView image;
    ImageView logo;
    ArchivePtr archive;

    ImFont* fontPreview = nullptr;
    /// Declared before `player` so the player stops its audio callback before the track is destroyed.
    unique_ptr<AudioTrack> openedTrack;
    unique_ptr<AudioPlayer> player;
    ImVec2 outputDirMin;
    ImVec2 outputDirMax;

    i32 currentRow = -1;
    i32 encodingIndex = 0;
    i32 engine = -1;
    i32 sliderSecond = 0;
    i32 volumePercent = 100;
    State state = State::DecryptArchive;
    Pane pane = Pane::Message;
    bool matchCase = false;
    bool aboutOpen = false;
    bool quit = false;

    /// Last, so that its worker joins before what it uses is destroyed.
    TaskRunner tasks;
};
