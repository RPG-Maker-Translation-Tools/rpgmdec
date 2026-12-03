#include "AudioTrack.hpp"

#include "I18n.hpp"

extern "C" {
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libavutil/mem.h>
#include <libswresample/swresample.h>
}

namespace {
constexpr i32 IO_BUFFER = 32 * 1024;

auto avError(const i32 code) -> string {
    array<char, AV_ERROR_MAX_STRING_SIZE> text{};
    av_strerror(code, text.data(), text.size());
    return text.data();
}

auto unplayable() -> string {
    return translate("Unable to find playable track");
}

auto probeError(const i32 code) -> string {
    return translated("Probing format failed: {}", { avError(code) });
}

auto decodeError(const string_view reason) -> string {
    return translated("Decoding the format failed: {}", { reason });
}

auto copyPcm(const span<const f32> pcm, usize& offset, const span<f32> out) -> usize {
    const usize count = min(pcm.size() - offset, out.size());
    ranges::copy(pcm.subspan(offset, count), out.begin());
    offset += count;
    return count;
}

auto checkStream(const AVCodecParameters& parameters, const i64 seconds) -> Result<void> {
    if (parameters.codec_id != AV_CODEC_ID_VORBIS && parameters.codec_id != AV_CODEC_ID_AAC) {
        return Err(decodeError(avcodec_get_name(parameters.codec_id)));
    }

    if (seconds < 0) {
        return Err(unplayable());
    }

    return {};
}
}  // namespace

auto AudioTrack::readData(void* const opaque, u8* const buffer, const i32 size) -> i32 {
    auto& track = *static_cast<AudioTrack*>(opaque);
    const usize count = min(static_cast<usize>(size), track.data.size() - track.dataOffset);

    if (count == 0) {
        return AVERROR_EOF;
    }

    memcpy(buffer, track.data.data() + track.dataOffset, count);
    track.dataOffset += count;
    return static_cast<i32>(count);
}

auto AudioTrack::seekData(void* const opaque, const i64 offset, const i32 whence) -> i64 {
    auto& track = *static_cast<AudioTrack*>(opaque);
    const auto size = static_cast<i64>(track.data.size());

    if ((whence & AVSEEK_SIZE) != 0) {
        return size;
    }

    i64 target = offset;

    if ((whence & ~AVSEEK_FORCE) == SEEK_CUR) {
        target += static_cast<i64>(track.dataOffset);
    } else if ((whence & ~AVSEEK_FORCE) == SEEK_END) {
        target += size;
    }

    if (target < 0 || target > size) {
        return AVERROR(EINVAL);
    }

    track.dataOffset = static_cast<usize>(target);
    return target;
}

auto AudioTrack::open(vector<u8> data) -> Result<unique_ptr<AudioTrack>> {
    unique_ptr<AudioTrack> track{ new AudioTrack() };
    track->data = std::move(data);

    auto* const ioBuffer = static_cast<u8*>(av_malloc(IO_BUFFER));
    track->stream = avio_alloc_context(ioBuffer, IO_BUFFER, 0, track.get(), readData, nullptr, seekData);
    track->format = avformat_alloc_context();
    track->packet = av_packet_alloc();
    track->frame = av_frame_alloc();

    if (track->stream == nullptr) {
        av_free(ioBuffer);
    }

    if (track->stream == nullptr || track->format == nullptr || track->packet == nullptr || track->frame == nullptr) {
        return Err(translate("Out of memory."));
    }

    track->format->pb = track->stream;

    if (const i32 code = avformat_open_input(&track->format, nullptr, nullptr, nullptr); code < 0) {
        return Err(probeError(code));
    }

    if (const i32 code = avformat_find_stream_info(track->format, nullptr); code < 0) {
        return Err(probeError(code));
    }

    track->streamIndex = av_find_best_stream(track->format, AVMEDIA_TYPE_AUDIO, -1, -1, nullptr, 0);

    if (track->streamIndex < 0) {
        return Err(unplayable());
    }

    const AVStream& audio = *track->format->streams[track->streamIndex];
    const AVCodecParameters& parameters = *audio.codecpar;

    i64 duration = -1;

    if (audio.duration != AV_NOPTS_VALUE) {
        duration = av_rescale_q_rnd(audio.duration, audio.time_base, AVRational{ .num = 1, .den = 1 }, AV_ROUND_DOWN);
    } else if (track->format->duration != AV_NOPTS_VALUE) {
        duration = track->format->duration / AV_TIME_BASE;
    }

    if (const auto playable = checkStream(parameters, duration); !playable) {
        return Err(playable.error());
    }

    const AVCodec* const codec = avcodec_find_decoder(parameters.codec_id);

    if (codec == nullptr) {
        return Err(decodeError(avcodec_get_name(parameters.codec_id)));
    }

    track->decoder = avcodec_alloc_context3(codec);

    if (track->decoder == nullptr) {
        return Err(translate("Out of memory."));
    }

    if (i32 code = avcodec_parameters_to_context(track->decoder, &parameters);
        code < 0 || (code = avcodec_open2(track->decoder, codec, nullptr)) < 0) {
        return Err(decodeError(avError(code)));
    }

    const i32 sampleRate = track->decoder->sample_rate;
    const i32 channelCount = track->decoder->ch_layout.nb_channels;

    if (sampleRate <= 0 || channelCount <= 0 || std::cmp_greater(channelCount, MAX_CHANNELS)) {
        return Err(unplayable());
    }

    track->rate = static_cast<u32>(sampleRate);
    track->channels = static_cast<u32>(channelCount);
    track->duration = static_cast<u64>(duration);
    return track;
}

AudioTrack::~AudioTrack() {
    swr_free(&resampler);
    av_frame_free(&frame);
    av_packet_free(&packet);
    avcodec_free_context(&decoder);
    avformat_close_input(&format);

    if (stream != nullptr) {
        av_freep(&stream->buffer);
        avio_context_free(&stream);
    }
}

auto AudioTrack::decodeNext() -> Result<bool> {
    while (true) {
        i32 code = avcodec_receive_frame(decoder, frame);

        if (code == 0) {
            if (frame->nb_samples <= 0 || std::cmp_greater(frame->nb_samples, MAX_FRAME_SAMPLES)) {
                return Err(unplayable());
            }

            if (resampler == nullptr) {
                code = swr_alloc_set_opts2(
                    &resampler,
                    &frame->ch_layout,
                    AV_SAMPLE_FMT_FLT,
                    frame->sample_rate,
                    &frame->ch_layout,
                    static_cast<AVSampleFormat>(frame->format),
                    frame->sample_rate,
                    0,
                    nullptr
                );

                if (code < 0 || (code = swr_init(resampler)) < 0) {
                    return Err(avError(code));
                }
            }

            auto* output = reinterpret_cast<u8*>(pcm.data());  // NOLINT(misc-const-correctness)
            const i32 converted = swr_convert(
                resampler,
                &output,
                frame->nb_samples,
                const_cast<const u8**>(frame->extended_data),
                frame->nb_samples
            );

            if (converted < 0) {
                return Err(avError(converted));
            }

            pcmSize = static_cast<usize>(converted) * channels;
            pcmOffset = 0;

            if (frame->best_effort_timestamp != AV_NOPTS_VALUE) {
                const AVStream& audio = *format->streams[streamIndex];
                const i64 start = audio.start_time == AV_NOPTS_VALUE ? 0 : audio.start_time;
                const i64 time = av_rescale_q_rnd(
                    frame->best_effort_timestamp - start,
                    audio.time_base,
                    AVRational{ .num = 1, .den = 1 },
                    AV_ROUND_DOWN
                );
                second = static_cast<u64>(max<i64>(time, 0));
            }

            if (pcmSize == 0) {
                continue;
            }

            return true;
        }

        if (code == AVERROR_EOF) {
            return false;
        }

        if (code != AVERROR(EAGAIN)) {
            return Err(avError(code));
        }

        code = av_read_frame(format, packet);

        if (code == AVERROR_EOF) {
            code = avcodec_send_packet(decoder, nullptr);

            if (code < 0 && code != AVERROR_EOF) {
                return Err(avError(code));
            }

            continue;
        }

        if (code < 0) {
            return Err(avError(code));
        }

        if (packet->stream_index == streamIndex) {
            code = avcodec_send_packet(decoder, packet);

            if (code < 0 && code != AVERROR(EAGAIN)) {
                av_packet_unref(packet);
                return Err(avError(code));
            }
        }

        av_packet_unref(packet);
    }
}

auto AudioTrack::fill(const span<f32> out) -> Result<AudioTrack::Fill> {
    const usize needed = out.size() / channels * channels;
    usize written = 0;

    while (written < needed) {
        if (pcmOffset >= pcmSize) {
            const auto decoded = decodeNext();

            if (!decoded) {
                return Err(decoded.error());
            }

            if (!*decoded) {
                return Fill{ .frames = written / channels, .ended = true };
            }
        }

        written += copyPcm({ pcm.data(), pcmSize }, pcmOffset, out.subspan(written, needed - written));
    }

    return Fill{ .frames = written / channels, .ended = false };
}

void AudioTrack::seek(const u64 targetSecond) {
    if (targetSecond > duration) {
        return;
    }

    const AVStream& audio = *format->streams[streamIndex];
    const i64 start = audio.start_time == AV_NOPTS_VALUE ? 0 : audio.start_time;
    const i64 timestamp =
        av_rescale_q(static_cast<i64>(targetSecond), AVRational{ .num = 1, .den = 1 }, audio.time_base) + start;

    if (av_seek_frame(format, streamIndex, timestamp, AVSEEK_FLAG_BACKWARD) < 0) {
        return;
    }

    avcodec_flush_buffers(decoder);
    pcmSize = 0;
    pcmOffset = 0;
    second = targetSecond;
}
