#include "AudioPlayer.hpp"

#include "I18n.hpp"
#include "miniaudio.h"

struct AudioPlayer::Device {
    ma_device raw;
    bool ready = false;

    ~Device() {
        if (ready) {
            ma_device_uninit(&raw);
        }
    }
};

auto AudioPlayer::start(AudioTrack& track, const f32 volume) -> Result<unique_ptr<AudioPlayer>> {
    unique_ptr<AudioPlayer> player{ new AudioPlayer };
    player->device = make_unique<Device>();
    player->track = &track;

    ma_device_config config = ma_device_config_init(ma_device_type_playback);
    config.playback.format = ma_format_f32;
    config.playback.channels = track.channelCount();
    config.sampleRate = track.sampleRate();
    config.pUserData = player.get();
    config.dataCallback = [](ma_device* const device, void* const output, const void*, const ma_uint32 frames) -> void {
        auto& self = *static_cast<AudioPlayer*>(device->pUserData);
        self.render({ static_cast<f32*>(output), usize{ frames } * device->playback.channels });
    };
    config.notificationCallback = [](const ma_device_notification* const notification) -> void {
        auto& self = *static_cast<AudioPlayer*>(notification->pDevice->pUserData);

        // A stop from our own destructor also lands here, but nothing reads the player after that.
        if (notification->type == ma_device_notification_type_stopped) {
            self.lost.store(true, std::memory_order_release);
        }
    };

    ma_device& raw = player->device->raw;

    if (const ma_result result = ma_device_init(nullptr, &config, &raw); result != MA_SUCCESS) {
        if (result == MA_NO_DEVICE) {
            return Err(translate("Getting default output device failed."));
        }

        return Err(translated("Creating audio stream failed: {}", { ma_result_description(result) }));
    }

    player->device->ready = true;
    const u64 queued = u64{ raw.playback.internalPeriodSizeInFrames } * raw.playback.internalPeriods;
    player->latencyFrames = queued * raw.sampleRate / raw.playback.internalSampleRate;
    ma_device_set_master_volume(&raw, volume);

    if (const ma_result result = ma_device_start(&raw); result != MA_SUCCESS) {
        return Err(translated("Playing audio stream failed: {}", { ma_result_description(result) }));
    }

    return player;
}

AudioPlayer::~AudioPlayer() = default;

auto AudioPlayer::error() const -> string {
    if (failed.load(std::memory_order_acquire)) {
        return failure;
    }

    return lost.load(std::memory_order_acquire) ? translate("The audio device stopped.") : "";
}

void AudioPlayer::fail(string reason) {
    failure = std::move(reason);
    failed.store(true, std::memory_order_release);
}

void AudioPlayer::setVolume(const f32 value) {
    if (device != nullptr) {
        ma_device_set_master_volume(&device->raw, value);
    }
}

void AudioPlayer::render(const span<f32> out) {
    if (done.load(std::memory_order_relaxed) || failed.load(std::memory_order_relaxed) || isPaused()) {
        return;
    }

    if (const u64 target = seekRequest.exchange(NO_SEEK, std::memory_order_acq_rel); target != NO_SEEK) {
        track->seek(target);
        second.store(track->position(), std::memory_order_relaxed);
        draining = false;
    }

    const u64 frames = out.size() / track->channelCount();

    if (draining) {
        if (drainFrames <= frames) {
            done.store(true, std::memory_order_release);
        } else {
            drainFrames -= frames;
        }

        return;
    }

    const auto filled = track->fill(out);

    if (!filled) {
        fail(filled.error());
        return;
    }

    second.store(track->position(), std::memory_order_relaxed);

    if (filled->ended) {
        draining = true;
        drainFrames = latencyFrames + filled->frames;
    }
}
