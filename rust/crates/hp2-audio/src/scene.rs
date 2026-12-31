//! The sounds of the title's picture, the car's engine and the storm, and of the menus. All of them are the game's own, read from the
//! player's copy, and mixed over whatever the game itself is playing.

use crate::bank;
use std::path::Path;
use std::sync::Arc;

pub struct Sounds {
    /// A stretch of the engine running, to be played in pieces.
    engine: Vec<f32>,
    thunder: Vec<Vec<f32>>,
    rate: f32,
    /// The menus' own: moving on, taking and going back, with their rate. The banks' maker calls them GUI_CURSOR,
    /// GUI_EQUIP and GUI_NO.
    cues: [(Vec<f32>, f32); 3],
}

impl Sounds {
    pub fn load(game: &Path) -> Option<Self> {
        let read = |name: &str| std::fs::read(game.join("EASound").join(name)).ok();
        // The car's leaving Diagon Alley: for nine seconds of it there is its engine running and nothing else
        let (leaving, rate) = bank::sample(&read("Lev_Diagon_Alley.sdt")?, 57)?;
        let part = |s: f32| (s * rate as f32) as usize;
        let engine = leaving.get(part(5.9)..part(14.6))?.to_vec();
        let storm = read("Lev_Whomping_Willow.sdt")?;
        let thunder: Vec<_> = (0..5).filter_map(|n| bank::sample(&storm, n)).map(|s| s.0).collect();
        let generic = read("Harry_Generic.sdt")?;
        let cues = [55, 57, 60].map(|n| bank::sample(&generic, n).map_or((vec![], 1.0), |(s, rate)| (s, rate as f32)));
        (!thunder.is_empty()).then_some(Self { engine: level(&engine, part(0.15)), thunder, rate: rate as f32, cues })
    }
}

/// Made even: the recording grows louder all the way and beats twice a second, and both would be heard as a pattern.
/// Loudness is taken over `span` frames.
fn level(s: &[f32], span: usize) -> Vec<f32> {
    let mut sums = vec![0.0f64];
    for v in s {
        sums.push(sums[sums.len() - 1] + (*v as f64).powi(2));
    }
    let loud = |i: usize| {
        let (a, b) = (i.saturating_sub(span / 2), (i + span / 2).min(s.len()));
        (((sums[b] - sums[a]) / (b - a).max(1) as f64).sqrt() as f32).max(1e-3)
    };
    s.iter().enumerate().map(|(i, v)| (v * 0.1 / loud(i)).clamp(-1.0, 1.0)).collect()
}

/// How the engine is heard: how loud (0 to 1), from which side (-1 to 1), how fast it runs (1 as recorded),
/// and how nearly it runs the listener over (0 to 1).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Heard {
    pub near: f32,
    pub side: f32,
    pub pitch: f32,
    pub rush: f32,
}

/// The engine without end: pieces of the recording from chance places, each joined to the last where their beats meet,
/// so that no pattern comes round again.
#[derive(Default)]
struct Engine {
    at: f32,
    /// The piece going out, and how far the change to the new one is.
    before: f32,
    change: f32,
    left: f32,
    chance: u32,
    /// Seconds, for the slow wandering of its pace and loudness.
    time: f32,
}

impl Engine {
    fn random(&mut self) -> f32 {
        self.chance = self.chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.chance >> 16) as f32 / 65536.0
    }

    /// `step`: frames of the recording to go on by; `rate`: the recording's; `tick`: seconds gone by.
    fn next(&mut self, s: &[f32], step: f32, rate: f32, tick: f32) -> f32 {
        let over = (0.25 * rate).min(s.len() as f32 * 0.1);
        self.time += tick;
        let wander = |a: f32, b: f32| (self.time * a).sin() * 0.6 + (self.time * b).sin() * 0.4;
        let step = step * (1.0 + 0.05 * wander(0.83, 2.17));
        let loud = 1.0 + 0.1 * wander(1.31, 3.7);
        if self.left <= 0.0 {
            (self.before, self.change) = (self.at, 0.0);
            let room = s.len() as f32 - 2.0 * over;
            let near = self.random() * room * 0.55;
            self.at = meeting(s, self.before, near, (rate / 25.0).min(room * 0.1));
            self.left = (room - self.at) * (0.45 + 0.55 * self.random());
        }
        let mut v = between(s, self.at);
        if self.change < 1.0 {
            v = v * self.change.sqrt() + between(s, self.before) * (1.0 - self.change).sqrt();
            self.before += step;
            self.change += step / over;
        }
        self.at += step;
        self.left -= step;
        v * loud
    }
}

/// The place within `reach` after `near` where the recording goes on most like it does from `from`.
fn meeting(s: &[f32], from: f32, near: f32, reach: f32) -> f32 {
    let like = |at: usize| -> f32 { (0..200).map(|i| between(s, from + (i * 4) as f32) * s[(at + i * 4) % s.len()]).sum() };
    let near = near as usize;
    (near..=near + reach as usize).step_by(3).map(|at| (at, like(at))).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |b| b.0) as f32
}

fn between(s: &[f32], at: f32) -> f32 {
    let i = at as usize;
    let (a, b) = (s[i % s.len()], s[(i + 1) % s.len()]);
    a + (b - a) * at.fract()
}

/// The car going by within a metre: the air it pushes, and a blow when it is nearest.
#[derive(Default)]
struct Rush {
    chance: u32,
    /// The air's low part, and the lower part of that, which is taken away again.
    air: f32,
    deep: f32,
    /// The nearest it has been this time, and whether the blow for that has fallen.
    most: f32,
    struck: bool,
    /// Seconds since the blow, and how hard it was.
    blow: Option<(f32, f32)>,
    turn: f32,
}

impl Rush {
    /// `near`: how nearly it runs one over, 0 to 1.
    fn next(&mut self, near: f32, tick: f32) -> f32 {
        const TAU: f32 = std::f32::consts::TAU;
        self.chance = self.chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = (self.chance >> 16) as f32 / 32768.0 - 1.0;
        let through = |hertz: f32| 1.0 - (-TAU * hertz * tick).exp();
        self.air += (noise - self.air) * through(200.0 + 1800.0 * near * near);
        self.deep += (self.air - self.deep) * through(90.0);
        let mut v = (self.air - self.deep) * near * 0.9;

        self.most = self.most.max(near);
        if near < 0.1 {
            (self.most, self.struck) = (0.0, false);
        } else if !self.struck && self.most > 0.15 && near < self.most * 0.98 {
            (self.struck, self.blow, self.turn) = (true, Some((0.0, self.most.powf(1.3))), 0.0);
        }
        if let Some((t, hard)) = &mut self.blow {
            self.turn += TAU * (38.0 + 50.0 * (-*t / 0.06).exp()) * tick;
            v += self.turn.sin() * (*t / 0.004).min(1.0) * (-*t / 0.4).exp() * 0.9 * *hard;
            *t += tick;
            if *t > 2.0 {
                self.blow = None;
            }
        }
        v
    }
}

struct Clap {
    which: usize,
    /// Below nothing while the sound is still on its way.
    at: f32,
    loud: f32,
    side: f32,
    /// Far ones have lost their crack: how much of the next value is let through.
    open: f32,
    last: f32,
}

#[derive(Default)]
pub struct Player {
    sounds: Option<Arc<Sounds>>,
    aim: Heard,
    now: Heard,
    /// The whole, rising while the picture is shown.
    level: f32,
    volume: f32,
    engine: Engine,
    rush: Rush,
    claps: Vec<Clap>,
    /// The menu's sound going out: which, how far, how loud.
    cue: Option<(usize, f32, f32)>,
}

impl Player {
    pub fn set_sounds(&mut self, sounds: Arc<Sounds>) {
        self.sounds = Some(sounds);
    }

    /// `volume` 0 when the picture is not to be seen.
    pub fn hear(&mut self, engine: Heard, volume: f32) {
        (self.aim, self.volume) = (engine, volume.clamp(0.0, 1.0));
    }

    /// Thunder `far` from here, 0 overhead to 1 beyond the hills.
    pub fn thunder(&mut self, which: usize, far: f32, side: f32) {
        let Some(sounds) = &self.sounds else { return };
        let which = which % sounds.thunder.len();
        let wait = 0.25 + 2.4 * far;
        self.claps.push(Clap {
            which,
            at: -wait * sounds.rate,
            loud: 0.75 - 0.45 * far,
            side,
            open: 1.0 - 0.8 * far,
            last: 0.0,
        });
    }

    /// One of the menus' sounds, in place of the last.
    pub fn cue(&mut self, which: usize, volume: f32) {
        self.cue = Some((which, 0.0, volume.clamp(0.0, 1.0)));
    }

    /// The next moment of it all, left and right, `rate` of them in a second.
    pub fn next(&mut self, rate: f32) -> [f32; 2] {
        let mut cue = 0.0;
        if let (Some(sounds), Some((which, at, volume))) = (&self.sounds, &mut self.cue) {
            let (s, own) = &sounds.cues[*which % 3];
            if *at + 1.0 < s.len() as f32 {
                cue = between(s, *at) * *volume;
                *at += own / rate;
            } else {
                self.cue = None;
            }
        }
        self.picture(rate).map(|v| v + cue)
    }

    fn picture(&mut self, rate: f32) -> [f32; 2] {
        let Some(sounds) = &self.sounds else { return [0.0; 2] };
        if self.volume == 0.0 && self.level < 1e-4 {
            self.claps.clear();
            return [0.0; 2];
        }
        let ease = |now: &mut f32, aim: f32, seconds: f32| *now += (aim - *now) / (seconds * rate);
        ease(&mut self.level, self.volume, 0.35);
        ease(&mut self.now.near, self.aim.near, 0.08);
        ease(&mut self.now.side, self.aim.side, 0.08);
        // Its tone falls just as it goes by
        ease(&mut self.now.pitch, self.aim.pitch, 0.15 - 0.1 * self.now.rush);
        ease(&mut self.now.rush, self.aim.rush, 0.03);

        let mut out = [0.0; 2];
        let mut add = |v: f32, side: f32| {
            let turn = (side.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
            out[0] += v * turn.cos();
            out[1] += v * turn.sin();
        };
        let step = self.now.pitch.max(0.0) * sounds.rate / rate;
        let rush = self.now.rush;
        let engine = self.engine.next(&sounds.engine, step, sounds.rate, 1.0 / rate) * self.now.near * (1.0 + 4.0 * rush);
        let by = engine + self.rush.next(rush, 1.0 / rate);
        // As it is, but for the loudest moment, which is rounded off
        let by = if rush > 0.01 { by + (by.tanh() - by) * (rush * 4.0).min(1.0) } else { by };
        // So near it is not on one side alone
        add(by, self.now.side * (1.0 - 0.5 * rush));
        self.claps.retain_mut(|c| {
            let s = &sounds.thunder[c.which];
            if c.at >= 0.0 {
                c.last += (between(s, c.at) - c.last) * c.open;
                add(c.last * c.loud, c.side * 0.7);
            }
            c.at += sounds.rate / rate;
            c.at + 1.0 < s.len() as f32
        });
        out.map(|v| v * self.level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player() -> Player {
        let sounds = Sounds { engine: vec![0.5; 100], thunder: vec![vec![1.0; 200]], rate: 1000.0, cues: [0.2, 0.4, 0.6].map(|v| (vec![v; 50], 500.0)) };
        Player { sounds: Some(Arc::new(sounds)), ..Default::default() }
    }

    #[test]
    fn it_is_heard_from_its_side_only_while_the_picture_is_shown() {
        let mut p = player();
        p.hear(Heard { near: 1.0, side: -1.0, pitch: 1.0, rush: 0.0 }, 1.0);
        let heard = (0..3000).map(|_| p.next(1000.0)).last().unwrap();
        assert!(heard[0] > 0.38 && heard[1].abs() < 0.01, "{heard:?}");
        p.hear(Heard::default(), 0.0);
        let gone = (0..6000).map(|_| p.next(1000.0)).last().unwrap();
        assert_eq!(gone, [0.0; 2]);
    }

    #[test]
    #[ignore = "needs the game; HP2_GAME_DIR=<dir>"]
    fn the_games_own_menu_sounds_are_found() {
        let sounds = Sounds::load(Path::new(&std::env::var("HP2_GAME_DIR").unwrap())).unwrap();
        for (s, rate) in &sounds.cues {
            let (long, peak) = (s.len() as f32 / rate, s.iter().fold(0.0f32, |a, v| a.max(v.abs())));
            println!("{long:.2} s, peak {peak:.2}");
            assert!((0.02..2.0).contains(&long) && peak > 0.05);
        }
    }

    #[test]
    fn a_menu_is_heard_without_the_picture_and_once() {
        let mut p = player();
        p.cue(1, 0.5);
        let heard: Vec<f32> = (0..200).map(|_| p.next(1000.0)[0]).collect();
        assert!((heard[0] - 0.2).abs() < 1e-6 && (heard[90] - 0.2).abs() < 1e-6 && heard[110] == 0.0);
    }

    #[test]
    fn a_car_that_nearly_hits_is_loud_and_strikes_once() {
        let mut p = player();
        let mut loud = |rush: f32, p: &mut Player| {
            p.hear(Heard { near: 1.0, side: 0.0, pitch: 1.0, rush }, 1.0);
            let heard: Vec<f32> = (0..1000).map(|_| p.next(1000.0)[0]).collect();
            assert!(heard.iter().all(|v| v.abs() <= 1.0));
            (heard.iter().map(|v| v * v).sum::<f32>() / 1000.0).sqrt()
        };
        let far = loud(0.0, &mut p);
        assert!(p.rush.blow.is_none());
        assert!(loud(0.9, &mut p) > far * 1.5 && p.rush.blow.is_none());
        loud(0.6, &mut p);
        assert!(p.rush.blow.is_some_and(|b| b.0 > 0.9), "struck again on the way out");
        loud(0.0, &mut p);
        loud(0.0, &mut p);
        loud(0.0, &mut p);
        assert!(p.rush.blow.is_none());
    }

    /// `HP2_PASS_WAV=<file>`: the way in to the title as heard, as 48000 pairs of f32 a second.
    #[test]
    #[ignore = "needs the game; HP2_GAME_DIR=<dir>"]
    fn write_the_pass() {
        let Ok(to) = std::env::var("HP2_PASS_WAV") else { return };
        let sounds = Sounds::load(Path::new(&std::env::var("HP2_GAME_DIR").unwrap())).unwrap();
        let mut p = Player { sounds: Some(Arc::new(sounds)), ..Default::default() };
        let mut out = Vec::new();
        for i in 0..48_000 * 5 {
            let (ahead, side) = (-14.0 + 10.5 * i as f32 / 48_000.0, 1.9f32);
            let far = ahead.hypot(side);
            let rush = 1.0 / (1.0 + (far / 4.5).powi(4));
            let pitch = 1.2 / (1.0 + ahead / far * 10.5 * (2.0 + 8.0 * rush) / 343.0);
            p.hear(Heard { near: 1.0 / (1.0 + (far / 17.0).powf(1.7)), side: side / far, pitch, rush }, 1.0);
            out.extend(p.next(48_000.0).iter().flat_map(|v| v.to_le_bytes()));
        }
        std::fs::write(to, out).unwrap();
    }

    #[test]
    fn thunder_comes_after_a_while_and_goes() {
        let mut p = player();
        p.hear(Heard::default(), 1.0);
        p.thunder(7, 0.0, 0.0);
        let heard: Vec<f32> = (0..1000).map(|_| p.next(1000.0)[0]).collect();
        assert!(heard[..240].iter().all(|v| *v == 0.0) && heard[300] > 0.1);
        assert!(p.claps.is_empty());
    }

    #[test]
    fn the_engine_runs_on_without_a_jump_or_a_pattern() {
        // A beat of 25 a second whose loudness tells where in the recording it is
        let s: Vec<f32> = (0..40_000).map(|i| (i as f32 / 22_050.0 * 25.0 * std::f32::consts::TAU).sin() * (0.2 + i as f32 / 80_000.0)).collect();
        let mut e = Engine::default();
        let (mut last, mut starts) = (0.0, std::collections::BTreeSet::new());
        for i in 0..2_000_000 {
            let begun = e.left <= 0.0;
            let v = e.next(&s, 1.0, 22_050.0, 1.0 / 22_050.0);
            assert!(i == 0 || (v - last).abs() < 0.03, "a jump of {} at {i}", v - last);
            assert!(e.at < s.len() as f32);
            last = v;
            if begun {
                starts.insert(e.at as usize);
            }
        }
        assert!(starts.len() > 40, "{}", starts.len());
    }
}
