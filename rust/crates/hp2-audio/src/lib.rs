use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

pub mod adpcm;

pub const MIX_RATE: u32 = 48_000;
pub const MAX_VOICES: usize = 256;

#[derive(Debug, Clone, Copy)]
pub struct VoiceSample {
    pub data: i16,
}

#[derive(Default)]
struct SharedMixer {
    queue: VecDeque<f32>,
    channels: usize,
    dst_rate: u32,
    resample_phase: f64,
    prev_lr: [f32; 2],
    muted: bool,
    master_volume: f32,
}

impl SharedMixer {
    fn new(channels: usize, dst_rate: u32) -> Self {
        let dst_rate = dst_rate.max(8_000);
        Self {
            queue: VecDeque::with_capacity(dst_rate as usize * channels / 2),
            channels: channels.max(2),
            dst_rate,
            resample_phase: 0.0,
            prev_lr: [0.0; 2],
            muted: false,
            master_volume: 1.0,
        }
    }

    fn fill(&mut self, out: &mut [f32]) {
        if self.muted {
            out.fill(0.0);
            return;
        }
        let vol = self.master_volume;
        for sample in out.iter_mut() {
            *sample = self.queue.pop_front().unwrap_or(0.0) * vol;
        }
    }

    fn push_frame(&mut self, l: f32, r: f32) {
        let max_len = self.dst_rate as usize * self.channels / 2; // 500ms cap avoids runaway latency
        if self.queue.len() >= max_len {
            return;
        }
        for ch in 0..self.channels {
            let val = match ch {
                0 => l,
                1 => r,
                2 => 0.5 * (l + r), // center (5.1)
                3 => 0.0,           // LFE
                4 => l * 0.5,       // surround L
                _ => r * 0.5,       // surround R
            };
            self.queue.push_back(val);
        }
    }

    fn push_pcm_i16(&mut self, samples: &[i16], src_channels: usize) {
        if src_channels == 0 {
            return;
        }
        let frames = samples.len() / src_channels;
        let step = self.dst_rate as f64 / MIX_RATE as f64;
        let same_rate = self.dst_rate == MIX_RATE;
        for f in 0..frames {
            let l = samples[f * src_channels] as f32 / 32768.0;
            let r = if src_channels >= 2 {
                samples[f * src_channels + 1] as f32 / 32768.0
            } else {
                l
            };
            if same_rate {
                self.push_frame(l, r);
            } else {
                let mut ph = self.resample_phase;
                let prev = self.prev_lr;
                let next_ph = ph + step;
                while ph < 1.0 && next_ph >= 1.0 {
                    // Fractional lerp between previous and current 48 kHz input frame.
                    let t = ((1.0 - ph) / step).clamp(0.0, 1.0) as f32;
                    let ol = prev[0] + (l - prev[0]) * t;
                    let or = prev[1] + (r - prev[1]) * t;
                    self.push_frame(ol, or);
                    ph += 1.0;
                }
                self.resample_phase = next_ph - next_ph.floor();
                self.prev_lr = [l, r];
            }
        }
    }
}

/// Thread-safe handle for submitting PCM frames into the `cpal` output stream.
#[derive(Clone)]
pub struct AudioSink {
    mixer: Arc<Mutex<SharedMixer>>,
}

impl AudioSink {
    pub fn push_pcm_i16(&self, samples: &[i16], src_channels: usize) {
        if let Ok(mut m) = self.mixer.lock() {
            m.push_pcm_i16(samples, src_channels);
        }
    }

    pub fn set_volume(&self, volume: f32) {
        if let Ok(mut m) = self.mixer.lock() {
            m.master_volume = volume.clamp(0.0, 1.0);
        }
    }
}

/// Real-time audio output backed by `cpal` (PipeWire/ALSA/Pulse on Linux).
pub struct AudioOutput {
    mixer: Arc<Mutex<SharedMixer>>,
    _stream: Option<Stream>,
    pub sample_rate: u32,
    pub channels: u16,
}

impl AudioOutput {
    pub fn start(requested_speakers: u32) -> Self {
        let host = cpal::default_host();
        let wanted_ch = if requested_speakers >= 6 { 6 } else { 2 };
        let Some(device) = host.default_output_device() else {
            log::warn!("[AUDIO] no default output device; running silent");
            return Self {
                mixer: Arc::new(Mutex::new(SharedMixer::new(wanted_ch, MIX_RATE))),
                _stream: None,
                sample_rate: MIX_RATE,
                channels: wanted_ch as u16,
            };
        };
        let Ok(default_cfg) = device.default_output_config() else {
            log::warn!("[AUDIO] failed to query output config; running silent");
            return Self {
                mixer: Arc::new(Mutex::new(SharedMixer::new(wanted_ch, MIX_RATE))),
                _stream: None,
                sample_rate: MIX_RATE,
                channels: wanted_ch as u16,
            };
        };
        let sample_rate = default_cfg.sample_rate().0;
        let channels = default_cfg.channels();
        let config: StreamConfig = default_cfg.clone().into();
        let mixer = Arc::new(Mutex::new(SharedMixer::new(channels as usize, sample_rate)));
        let mixer_cb = Arc::clone(&mixer);

        let err_fn = |err| log::error!("[AUDIO] stream error: {err}");
        let stream = match default_cfg.sample_format() {
            SampleFormat::F32 => device.build_output_stream(
                &config,
                move |data: &mut [f32], _| {
                    if let Ok(mut m) = mixer_cb.lock() {
                        m.fill(data);
                    } else {
                        data.fill(0.0);
                    }
                },
                err_fn,
                None,
            ),
            SampleFormat::I16 => device.build_output_stream(
                &config,
                move |data: &mut [i16], _| {
                    if let Ok(mut m) = mixer_cb.lock() {
                        for s in data.iter_mut() {
                            let v = if m.muted {
                                0.0
                            } else {
                                m.queue.pop_front().unwrap_or(0.0) * m.master_volume
                            };
                            *s = (v.clamp(-1.0, 1.0) * 32767.0) as i16;
                        }
                    } else {
                        data.fill(0);
                    }
                },
                err_fn,
                None,
            ),
            SampleFormat::U16 => device.build_output_stream(
                &config,
                move |data: &mut [u16], _| {
                    if let Ok(mut m) = mixer_cb.lock() {
                        for s in data.iter_mut() {
                            let v = if m.muted {
                                0.0
                            } else {
                                m.queue.pop_front().unwrap_or(0.0) * m.master_volume
                            };
                            *s = ((v.clamp(-1.0, 1.0) * 0.5 + 0.5) * 65535.0) as u16;
                        }
                    } else {
                        data.fill(32768);
                    }
                },
                err_fn,
                None,
            ),
            _ => {
                log::warn!("[AUDIO] unsupported sample format; running silent");
                return Self {
                    mixer,
                    _stream: None,
                    sample_rate,
                    channels,
                };
            }
        };

        let stream = match stream {
            Ok(s) => {
                if let Err(e) = s.play() {
                    log::error!("[AUDIO] failed to start stream: {e}");
                    None
                } else {
                    log::info!("[AUDIO] cpal active ({sample_rate} Hz, {channels} ch)");
                    Some(s)
                }
            }
            Err(e) => {
                log::error!("[AUDIO] failed to build stream: {e}");
                None
            }
        };

        Self {
            mixer,
            _stream: stream,
            sample_rate,
            channels,
        }
    }

    pub fn sink(&self) -> AudioSink {
        AudioSink {
            mixer: Arc::clone(&self.mixer),
        }
    }

    pub fn push_pcm_i16(&self, samples: &[i16], src_channels: usize) {
        if let Ok(mut m) = self.mixer.lock() {
            m.push_pcm_i16(samples, src_channels);
        }
    }

    pub fn set_volume(&self, volume: f32) {
        if let Ok(mut m) = self.mixer.lock() {
            m.master_volume = volume.clamp(0.0, 1.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_upmixes_stereo_to_51() {
        let mut m = SharedMixer::new(6, MIX_RATE);
        m.push_pcm_i16(&[16384, -16384], 2);
        let mut out = [0.0f32; 6];
        m.fill(&mut out);
        assert!((out[0] - 0.5).abs() < 0.001);
        assert!((out[1] + 0.5).abs() < 0.001);
        assert!(out[2].abs() < 0.001);
        assert!((out[4] - 0.25).abs() < 0.001);
        assert!((out[5] + 0.25).abs() < 0.001);
    }

    #[test]
    fn mixer_resamples_48k_to_44k1() {
        let mut m = SharedMixer::new(2, 44_100);
        let input = vec![8192i16; 480 * 2];
        m.push_pcm_i16(&input, 2);
        let frames = m.queue.len() / 2;
        assert!((440..=442).contains(&frames), "got {frames} frames");
    }
}
