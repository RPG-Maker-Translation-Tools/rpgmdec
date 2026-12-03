#pragma once

#include "Aliases.hpp"

struct AVCodecContext;
struct AVFormatContext;
struct AVFrame;
struct AVIOContext;
struct AVPacket;
struct SwrContext;

class AudioTrack {
   public:
    struct Fill {
        usize frames;
        bool ended;
    };

    [[nodiscard]] static auto open(vector<u8> data) -> Result<unique_ptr<AudioTrack>>;

    ~AudioTrack();
    AudioTrack(const AudioTrack&) = delete;
    auto operator=(const AudioTrack&) -> AudioTrack& = delete;
    AudioTrack(AudioTrack&&) = delete;
    auto operator=(AudioTrack&&) -> AudioTrack& = delete;

    [[nodiscard]] auto fill(span<f32> out) -> Result<Fill>;
    void seek(u64 second);

    [[nodiscard]] auto durationSeconds() const -> u64 { return duration; }

    [[nodiscard]] auto position() const -> u64 { return second; }

    [[nodiscard]] auto sampleRate() const -> u32 { return rate; }

    [[nodiscard]] auto channelCount() const -> u32 { return channels; }

   private:
    AudioTrack() = default;

    [[nodiscard]] auto decodeNext() -> Result<bool>;

    static auto readData(void* opaque, u8* buffer, i32 size) -> i32;
    static auto seekData(void* opaque, i64 offset, i32 whence) -> i64;

    // Vorbis packets decode to at most 4096 samples per channel and AAC to 2048 (SBR); 8 channels is 7.1.
    static constexpr usize MAX_CHANNELS = 8;
    static constexpr usize MAX_FRAME_SAMPLES = 4096;
    static constexpr usize PCM_CAPACITY = MAX_FRAME_SAMPLES * MAX_CHANNELS;

    // Holds one decoded frame until fill() consumes it, so it cannot be a local; inline, so no heap churn on the audio
    // thread.
    array<f32, PCM_CAPACITY> pcm;
    vector<u8> data;
    AVIOContext* stream = nullptr;
    AVFormatContext* format = nullptr;
    AVCodecContext* decoder = nullptr;
    SwrContext* resampler = nullptr;
    AVPacket* packet = nullptr;
    AVFrame* frame = nullptr;
    usize dataOffset = 0;
    usize pcmOffset = 0;
    usize pcmSize = 0;
    u64 duration = 0;
    u64 second = 0;
    u32 rate = 0;
    u32 channels = 0;
    i32 streamIndex = -1;
};
