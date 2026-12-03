#pragma once

#include "AudioTrack.hpp"

class AudioPlayer {
   public:
    [[nodiscard]] static auto start(AudioTrack& track, f32 volume) -> Result<unique_ptr<AudioPlayer>>;

    ~AudioPlayer();
    AudioPlayer(const AudioPlayer&) = delete;
    auto operator=(const AudioPlayer&) -> AudioPlayer& = delete;
    AudioPlayer(AudioPlayer&&) = delete;
    auto operator=(AudioPlayer&&) -> AudioPlayer& = delete;

    void render(span<f32> out);

    void fail(string reason);

    void setPaused(const bool value) { paused.store(value, std::memory_order_release); }

    void setVolume(f32 value);

    [[nodiscard]] auto isPaused() const -> bool { return paused.load(std::memory_order_acquire); }

    void seek(const u64 target) {
        second.store(target, std::memory_order_relaxed);
        seekRequest.store(target, std::memory_order_release);
    }

    [[nodiscard]] auto position() const -> u64 { return second.load(std::memory_order_relaxed); }

    [[nodiscard]] auto finished() const -> bool { return done.load(std::memory_order_acquire); }

    [[nodiscard]] auto error() const -> string;

   private:
    struct Device;

    AudioPlayer() = default;

    static constexpr u64 NO_SEEK = UINT64_MAX;

    string failure;
    AudioTrack* track = nullptr;
    unique_ptr<Device> device;
    atomicU64 seekRequest = NO_SEEK;
    atomicU64 second = 0;
    u64 latencyFrames = 0;
    u64 drainFrames = 0;
    atomicBool paused = false;
    atomicBool done = false;
    atomicBool failed = false;
    atomicBool lost = false;
    bool draining = false;
};
