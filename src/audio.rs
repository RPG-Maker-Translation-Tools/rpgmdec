use crate::i18n::{fmt1, tr};
use fltk::app::Sender;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Duration,
};
use symphonia::core::{
    codecs::audio::AudioDecoder,
    formats::{FormatReader, SeekMode, SeekTo},
    units::{Time, TimeBase},
};

/// What the audio thread reports. One channel carries both kinds: fltk's channels share one queue, and a receiver pops and drops a message of another type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AudioReport {
    /// Playback of the track of player `id` is at `second`.
    Position {
        id: u64,
        second: u64,
    },
    Error {
        id: u64,
        reason: String,
    },
    /// The track of player `id` has run out.
    End {
        id: u64,
    },
}

pub struct AudioPlayer {
    /// Tags this track's stream messages, so messages from an earlier track are ignored.
    pub id: u64,
    /// Dropping it stops the stream, and with it the audio callback. `None` in tests, which have no device.
    pub _stream: Option<cpal::Stream>,
    pub paused: Arc<AtomicBool>,
    pub seek_pos: Arc<AtomicU64>,
    pub duration: Time,
}

/// An opened audio file, ready to be decoded.
pub struct AudioTrack {
    pub format: Box<dyn FormatReader>,
    pub decoder: Box<dyn AudioDecoder>,
    pub track_id: u32,
    pub time_base: TimeBase,
    pub duration: Time,
    pub sample_rate: u32,
    pub channels: u16,
    /// Decoded samples not copied out yet, and how far they were copied.
    pub pcm_buffer: Vec<f32>,
    pub pcm_offset: usize,
    pub last_playback_second: u64,
}

impl AudioTrack {
    /// Fills `out` with the next interleaved samples, silence once the track runs out.
    /// `seek_second` moves the track first. `on_second` gets each new playback second, `on_end` is called once when the track runs out.
    pub fn fill(
        &mut self,
        out: &mut [f32],
        seek_second: Option<u64>,
        mut on_second: impl FnMut(u64),
        mut on_end: impl FnMut(usize),
    ) -> symphonia::core::errors::Result<()> {
        let channels = self.channels as usize;
        let needed_frames = out.len() / channels;
        let mut written_frames = 0;
        let mut skipped_packets = 0;

        if let Some(second) = seek_second
            && let Some(time) = Time::try_new(second as i64, 0)
            && self
                .format
                .seek(
                    SeekMode::Coarse,
                    SeekTo::Time {
                        time,
                        track_id: Some(self.track_id),
                    },
                )
                .is_ok()
        {
            self.decoder.reset();
            self.pcm_buffer.clear();
            self.pcm_offset = 0;
        }

        while written_frames < needed_frames {
            if self.pcm_offset >= self.pcm_buffer.len() {
                let Some(packet) = self.format.next_packet()? else {
                    // End of the track. What is left of the buffer is silence.
                    on_end(written_frames);
                    break;
                };

                let decoded = (packet.track_id == self.track_id)
                    .then(|| self.decoder.decode(&packet).ok())
                    .flatten()
                    .filter(|decoded| decoded.samples_interleaved() != 0);
                let Some(decoded_buf) = decoded else {
                    skipped_packets += 1;
                    if skipped_packets == 64 {
                        break;
                    }
                    continue;
                };

                decoded_buf.copy_to_vec_interleaved(&mut self.pcm_buffer);
                self.pcm_offset = 0;

                let second = self
                    .time_base
                    .calc_time(packet.pts)
                    .map_or(0, |pos| pos.as_secs().max(0) as u64);

                if second != self.last_playback_second {
                    on_second(second);
                    self.last_playback_second = second;
                }
            }

            written_frames += copy_pcm(
                &self.pcm_buffer,
                &mut self.pcm_offset,
                &mut out[written_frames * channels..needed_frames * channels],
                channels,
            );
        }

        out[written_frames * channels..].fill(0.0);
        Ok(())
    }
}

/// Fills the first `{}` of `template`.
/// Why a track can't be played. The message is made only when shown.
#[derive(Debug)]
pub enum PlayableError {
    /// The track lacks the codec parameters, timing or format it needs to play.
    Unplayable,
    /// The decoder for the track's codec could not be built.
    Decoder(String),
}

impl std::fmt::Display for PlayableError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unplayable => {
                f.write_str(tr!("Unable to find playable track"))
            }
            Self::Decoder(reason) => f.write_str(&fmt1(
                tr!("Decoding the format failed: {}"),
                reason,
            )),
        }
    }
}

impl From<PlayableError> for String {
    fn from(err: PlayableError) -> Self {
        err.to_string()
    }
}

/// Copies from `pcm` at `offset` into `out` as far as both reach, and advances `offset`. Returns the whole frames copied.
pub fn copy_pcm(
    pcm: &[f32],
    offset: &mut usize,
    out: &mut [f32],
    channels: usize,
) -> usize {
    let samples = (pcm.len() - *offset).min(out.len());
    out[..samples].copy_from_slice(&pcm[*offset..*offset + samples]);
    *offset += samples;
    samples / channels
}

/// Report EOF after the device has played the last queued samples.
pub fn output_callback<I>(
    mut track: AudioTrack,
    paused: Arc<AtomicBool>,
    seek_pos: Arc<AtomicU64>,
    audio_sender: Sender<AudioReport>,
    player_id: u64,
    timestamp: impl Fn(&I) -> cpal::OutputStreamTimestamp + Send + 'static,
) -> impl FnMut(&mut [f32], &I) + Send + 'static {
    let sample_rate = f64::from(track.sample_rate);
    let mut end_at = None;
    let mut ended = false;
    move |data, info| {
        if ended || paused.load(Ordering::Acquire) {
            data.fill(0.0);
            return;
        }

        let seek = seek_pos.swap(u64::MAX, Ordering::AcqRel);
        let seek_second = (seek != u64::MAX).then_some(seek);
        if seek_second.is_some() {
            end_at = None;
        }
        if let Some(deadline) = end_at {
            data.fill(0.0);
            if timestamp(info).callback >= deadline {
                ended = true;
                audio_sender.send(AudioReport::End { id: player_id });
            }
            return;
        }

        if let Err(err) = track.fill(
            data,
            seek_second,
            |second| {
                audio_sender.send(AudioReport::Position {
                    id: player_id,
                    second,
                });
            },
            |frames| {
                let time = timestamp(info);
                let tail = Duration::from_secs_f64(frames as f64 / sample_rate);
                end_at = Some(
                    time.playback
                        .max(time.callback)
                        .checked_add(tail)
                        .unwrap_or(time.playback),
                );
            },
        ) {
            data.fill(0.0);
            ended = true;
            audio_sender.send(AudioReport::Error {
                id: player_id,
                reason: err.to_string(),
            });
        }
    }
}
