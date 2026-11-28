//! Audio preview: opening a track, playing it on the default device, and the playback controls.

use crate::{
    Application,
    audio::{AudioPlayer, AudioReport, AudioTrack, PlayableError, output_callback},
    dialog::alert_default,
    file_task,
    i18n::{fmt1, tr},
    mmss,
};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use fltk::{button::Button, enums::Event, prelude::*, valuator::HorNiceSlider};
use std::{
    io::Cursor,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
use symphonia::core::{
    codecs::audio::AudioDecoderOptions,
    formats::{FormatOptions, FormatReader, Track, TrackType, probe::Hint},
    io::{MediaSourceStream, MediaSourceStreamOptions},
    meta::MetadataOptions,
};

impl Application {
    pub(crate) fn stop_playback(&mut self) {
        self.audio_player = None;
        self.progress_slider_locked = false;

        self.progress_label.set_label("00:00 / 00:00");
        self.progress_slider.set_range(0f64, 0f64);
        self.progress_slider.set_value(0f64);
    }

    /// Decodes nothing yet: opens the container of `audio_data` and finds its track.
    pub(crate) fn open_track(
        audio_data: Vec<u8>,
    ) -> Result<Box<dyn FormatReader + 'static>, String> {
        let mut hint = Hint::new();

        if audio_data.starts_with(b"OggS") {
            hint.with_extension("ogg");
        } else {
            hint.with_extension("mp4");
        }

        let src = Box::new(Cursor::new(audio_data));
        let mss =
            MediaSourceStream::new(src, MediaSourceStreamOptions::default());

        symphonia::default::get_probe()
            .probe(
                &hint,
                mss,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|err| {
                fmt1(tr!("Probing format failed: {}"), &err.to_string())
            })
    }

    /// Opens the audio file at `index` of the list, ready to be decoded. The error is ready to show.
    pub(crate) fn open_audio(&mut self, index: usize) -> Result<AudioTrack, String> {
        let audio_data = self.file_data(index)?;
        Self::busy(self.window.clone(), || {
            file_task(move || {
                let format = Self::open_track(audio_data)?;
                // The format owns the track and moves into the player.
                let track = format
                    .default_track(TrackType::Audio)
                    .ok_or_else(|| {
                        tr!("Unable to find playable track").to_owned()
                    })?
                    .clone();
                Self::playable_audio(&track, format).map_err(String::from)
            })
        })
    }

    /// Checks that the probed `track` of `format` can be played, and builds its decoder.
    pub(crate) fn playable_audio(
        track: &Track,
        format: Box<dyn FormatReader>,
    ) -> Result<AudioTrack, PlayableError> {
        let track_id = track.id;
        let parameters = track
            .codec_params
            .as_ref()
            .and_then(|parameters| parameters.audio())
            .ok_or(PlayableError::Unplayable)?;

        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(parameters, &AudioDecoderOptions::default())
            .map_err(|err| PlayableError::Decoder(err.to_string()))?;

        // Not every stream declares its timing or format.
        let (Some(time_base), Some(sample_rate), Some(channels)) = (
            track.time_base,
            parameters.sample_rate,
            parameters.channels.as_ref(),
        ) else {
            return Err(PlayableError::Unplayable);
        };
        let Some(duration) = track
            .duration
            .and_then(|duration| time_base.calc_duration(duration))
        else {
            return Err(PlayableError::Unplayable);
        };
        let channels = channels.count() as u16;
        // Zero channels divides by zero in `fill`; a zero rate makes the tail duration infinite.
        if channels == 0 || sample_rate == 0 {
            return Err(PlayableError::Unplayable);
        }

        Ok(AudioTrack {
            duration,
            channels,
            format,
            decoder,
            track_id,
            time_base,
            sample_rate,
            pcm_buffer: Vec::new(),
            pcm_offset: 0,
            last_playback_second: 0,
        })
    }

    pub(crate) fn play_button_cb(&mut self, _: &mut Button) {
        // Playing or paused already: Play only resumes.
        if let Some(player) = &self.audio_player {
            player.paused.store(false, Ordering::Release);
            return;
        }

        let Some(index) = self.selected_index() else {
            return;
        };

        let track = match self.opened_track.take() {
            Some((opened_index, track)) if opened_index == index => track,
            _ => match self.open_audio(index) {
                Ok(track) => track,
                Err(err) => {
                    alert_default(&err);
                    return;
                }
            },
        };

        let Some(output_device) = cpal::default_host().default_output_device()
        else {
            alert_default(tr!("Getting default output device failed."));
            return;
        };

        // The samples keep the track's own rate and channels. WASAPI converts them to the device's format.
        let config = cpal::StreamConfig {
            channels: track.channels,
            sample_rate: track.sample_rate,
            buffer_size: cpal::BufferSize::Default,
        };

        let paused = Arc::new(AtomicBool::new(false));
        let seek_pos = Arc::new(AtomicU64::new(u64::MAX));
        self.next_player_id += 1;
        let player_id = self.next_player_id;
        let duration = track.duration;

        // The callback runs on the audio thread: it mustn't block or print. The Ogg reader still allocates one buffer per packet, which is accepted.
        let stream = match output_device.build_output_stream(
            config,
            output_callback::<cpal::OutputCallbackInfo>(
                track,
                paused.clone(),
                seek_pos.clone(),
                self.audio_sender,
                player_id,
                cpal::OutputCallbackInfo::timestamp,
            ),
            {
                let reports = self.audio_sender;
                move |err| {
                    reports.send(AudioReport::Error {
                        id: player_id,
                        reason: err.to_string(),
                    });
                }
            },
            None,
        ) {
            Ok(stream) => stream,
            Err(err) => {
                alert_default(&fmt1(
                    tr!("Creating audio stream failed: {}"),
                    &err.to_string(),
                ));
                return;
            }
        };

        if let Err(err) = stream.play() {
            alert_default(&fmt1(
                tr!("Playing audio stream failed: {}"),
                &err.to_string(),
            ));
            return;
        }

        self.audio_player = Some(AudioPlayer {
            id: player_id,
            _stream: Some(stream),
            paused,
            seek_pos,
            duration,
        });

        self.audio_sender.send(AudioReport::Position {
            id: player_id,
            second: 0,
        });
    }

    pub(crate) fn pause_button_cb(&self, _: &mut Button) {
        if let Some(player) = &self.audio_player {
            player.paused.store(true, Ordering::Release);
        }
    }

    pub(crate) fn stop_button_cb(&mut self, _: &mut Button) {
        self.stop_playback();
    }

    pub(crate) fn progress_slider_handle(
        &mut self,
        this: &HorNiceSlider,
        event: Event,
    ) -> bool {
        let Some(player) = &self.audio_player else {
            return false;
        };

        // Always `false`: the slider must handle the mouse itself to follow it. The lock only stops `poll_audio` moving it while held.
        match event {
            Event::Push => self.progress_slider_locked = true,
            Event::Released if self.progress_slider_locked => {
                self.progress_slider_locked = false;
                player
                    .seek_pos
                    .store(this.value() as u64, Ordering::Release);
            }
            _ => {}
        }

        false
    }

    /// Applies what the audio thread reported: the playback position, and that the track has ended.
    pub(crate) fn poll_audio(&mut self) {
        // A report can outlive its track: it may arrive after Stop or after loading another track.
        while let Some(report) = self.audio_receiver.recv() {
            match report {
                AudioReport::Position { id, second } => {
                    let Some(audio_player) = self
                        .audio_player
                        .as_ref()
                        .filter(|player| player.id == id)
                    else {
                        continue;
                    };

                    self.progress_label.set_label(&format!(
                        "{} / {}",
                        mmss(second),
                        mmss(audio_player.duration.as_secs() as u64)
                    ));

                    if !self.progress_slider_locked {
                        self.progress_slider.set_range(
                            0f64,
                            audio_player.duration.as_secs() as f64,
                        );
                        self.progress_slider.set_value(second as f64);
                    }
                }

                AudioReport::Error { id, reason } => {
                    if self
                        .audio_player
                        .as_ref()
                        .is_some_and(|player| player.id == id)
                    {
                        self.stop_playback();
                        alert_default(&fmt1(
                            tr!("Audio playback failed: {}"),
                            &reason,
                        ));
                    }
                }
                AudioReport::End { id } => {
                    if self
                        .audio_player
                        .as_ref()
                        .is_some_and(|player| player.id == id)
                    {
                        self.stop_playback();
                    }
                }
            }
        }
    }
}
