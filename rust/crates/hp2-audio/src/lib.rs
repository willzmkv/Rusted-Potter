use std::sync::atomic::{AtomicBool, Ordering};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

pub mod adpcm;
pub mod bank;
pub mod scene;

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
    /// Whether the speakers beyond the front two are to sound.
    surround: bool,
    dst_rate: u32,
    resample_phase: f64,
    prev_lr: [f32; 2],
    muted: bool,
    master_volume: f32,
    scene: scene::Player,
    /// The title's music is brought forward: whether, and how much louder the game is just now.
    forward: bool,
    louder: f32,
    /// The moment of the scene being given out, and to which channel next.
    scene_now: [f32; 2],
    channel: usize,
}

// Where 5.1 has its centre and rear left: ALSA puts the rear before the centre.
const CENTRE: usize = if cfg!(target_os = "linux") { 4 } else { 2 };
const REAR: usize = if cfg!(target_os = "linux") { 2 } else { 4 };

/// How much louder the game's own sound is while the title's picture is up: only its music plays then, and with the
/// slider where it starts that is an eighth of what is on the disc. At its loudest it still stays below full scale.
const FORWARD: f32 = 5.0;
/// How loud the picture's own sounds are under it.
const SCENE: f32 = 0.6;

impl SharedMixer {
    fn new(channels: usize, dst_rate: u32, surround: bool) -> Self {
        let dst_rate = dst_rate.max(8_000);
        Self {
            surround,
            queue: VecDeque::with_capacity(dst_rate as usize * channels / 2),
            channels: channels.max(2),
            dst_rate,
            resample_phase: 0.0,
            prev_lr: [0.0; 2],
            scene: scene::Player::default(),
            forward: false,
            louder: 1.0,
            scene_now: [0.0; 2],
            channel: 0,
            muted: false,
            master_volume: 1.0,
        }
    }

    fn next_sample(&mut self) -> f32 {
        let game = self.queue.pop_front().unwrap_or(0.0);
        if self.channel == 0 {
            self.scene_now = self.scene.next(self.dst_rate as f32);
            let aim = if self.forward { FORWARD } else { 1.0 };
            self.louder += (aim - self.louder) / (0.7 * self.dst_rate as f32);
        }
        let scene = self.scene_now.get(self.channel).copied().unwrap_or(0.0);
        self.channel = (self.channel + 1) % self.channels;
        if self.muted { 0.0 } else { (game * self.louder + scene * SCENE) * self.master_volume }
    }

    fn fill(&mut self, out: &mut [f32]) {
        out.fill_with(|| self.next_sample());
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
                _ if !self.surround => 0.0,
                c if c == CENTRE => 0.5 * (l + r),
                c if c == REAR => l * 0.5,
                c if c == REAR + 1 => r * 0.5,
                _ => 0.0,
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

    /// Brings the music forward, for the title.
    pub fn bring_forward(&self, on: bool) {
        if let Ok(mut m) = self.mixer.lock() {
            m.forward = on;
        }
    }

    pub fn set_volume(&self, volume: f32) {
        if let Ok(mut m) = self.mixer.lock() {
            m.master_volume = volume.clamp(0.0, 1.0);
        }
    }

    /// The title's picture's own sounds.
    pub fn with_scene(&self, act: impl FnOnce(&mut scene::Player)) {
        if let Ok(mut m) = self.mixer.lock() {
            act(&mut m.scene);
        }
    }
}

/// Real-time audio output backed by `cpal` (PipeWire/ALSA/Pulse on Linux).
pub struct AudioOutput {
    mixer: Arc<Mutex<SharedMixer>>,
    stream: Option<Stream>,
    /// Set by the stream when its device is gone.
    lost: Arc<AtomicBool>,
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
                mixer: Arc::new(Mutex::new(SharedMixer::new(wanted_ch, MIX_RATE, false))),
                stream: None,
                lost: Arc::default(),
                sample_rate: MIX_RATE,
                channels: wanted_ch as u16,
            };
        };
        let Ok(default_cfg) = device.default_output_config() else {
            log::warn!("[AUDIO] failed to query output config; running silent");
            return Self {
                mixer: Arc::new(Mutex::new(SharedMixer::new(wanted_ch, MIX_RATE, false))),
                stream: None,
                lost: Arc::default(),
                sample_rate: MIX_RATE,
                channels: wanted_ch as u16,
            };
        };
        // As many channels as were asked for, where the device has them at its own rate
        let fits = |c: &cpal::SupportedStreamConfigRange| {
            c.channels() as usize == wanted_ch
                && c.sample_format() == default_cfg.sample_format()
                && (c.min_sample_rate()..=c.max_sample_rate()).contains(&default_cfg.sample_rate())
        };
        let default_cfg = match device.supported_output_configs().ok().and_then(|mut all| all.find(fits)) {
            Some(c) => c.with_sample_rate(default_cfg.sample_rate()),
            None => default_cfg,
        };
        if wanted_ch == 6 && default_cfg.channels() < 6 {
            log::warn!("[AUDIO] this device has no 5.1; playing in {} channels", default_cfg.channels());
        }
        let sample_rate = default_cfg.sample_rate().0;
        let channels = default_cfg.channels();
        let config: StreamConfig = default_cfg.clone().into();
        let mixer = Arc::new(Mutex::new(SharedMixer::new(channels as usize, sample_rate, wanted_ch == 6 && channels >= 6)));
        let mixer_cb = Arc::clone(&mixer);

        // A device that is gone says so without end, thousands of times a second: once is enough
        let lost = Arc::new(AtomicBool::new(false));
        let lost_cb = Arc::clone(&lost);
        let err_fn = move |err| {
            if !lost_cb.swap(true, Ordering::Relaxed) {
                log::error!("[AUDIO] stream error: {err}");
            }
        };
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
                            let v = m.next_sample();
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
                            let v = m.next_sample();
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
                    stream: None,
                lost: Arc::default(),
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
            stream,
            lost,
            sample_rate,
            channels,
        }
    }

    /// Whether the device went away and the sound has to be started again.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::Relaxed)
    }

    /// Started again after its device was lost; still lost if there is none to be had yet.
    pub fn restart(&mut self, requested_speakers: u32) {
        // The old stream first: it may hold the device
        self.stream = None;
        *self = Self::start(requested_speakers);
        self.lost.fetch_or(self.stream.is_none(), Ordering::Relaxed);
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
        let mut m = SharedMixer::new(6, MIX_RATE, true);
        m.push_pcm_i16(&[16384, -16384], 2);
        let mut out = [0.0f32; 6];
        m.fill(&mut out);
        assert!((out[0] - 0.5).abs() < 0.001);
        assert!((out[1] + 0.5).abs() < 0.001);
        assert!(out[CENTRE].abs() < 0.001);
        assert!((out[REAR] - 0.25).abs() < 0.001);
        assert!((out[REAR + 1] + 0.25).abs() < 0.001);
        m.surround = false;
        m.push_pcm_i16(&[16384, -16384], 2);
        m.fill(&mut out);
        assert_eq!(out[2..], [0.0; 4]);
    }

    #[test]
    fn mixer_resamples_48k_to_44k1() {
        let mut m = SharedMixer::new(2, 44_100, false);
        let input = vec![8192i16; 480 * 2];
        m.push_pcm_i16(&input, 2);
        let frames = m.queue.len() / 2;
        assert!((440..=442).contains(&frames), "got {frames} frames");
    }
}
