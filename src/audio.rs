//! Sound of Mint Warren, synthesized from code. No audio files are shipped.
//!
//! The "Ocean Pulse" sound set starts from a Sine voice around
//! 146.83 Hz at 96 beats per minute. The seed then
//! changes the key, the lead voice, how every effect is built and how the music is
//! composed (bass line, drums, melody), so two games rarely sound alike.

use crate::rng::Rng;

/// Samples per second of every sound.
pub const SAMPLE_RATE: u32 = 22_050;
/// Lowest note of the scale in hertz before the seed shifts the key.
pub const ROOT_HZ: f32 = 146.83;
/// Beats per minute of the music before the seed speeds it up or slows it down.
pub const TEMPO: u32 = 96;
/// Distances in semitones from the root that make up the scale.
pub const SCALE: &[i32] = &[0, 2, 4, 7, 9];
/// Beats in one loop of the music.
pub const LOOP_BEATS: u32 = 32;

const MASTER_VOLUME: f32 = 0.8;

/// Shape of a voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    /// A pure tone.
    Sine,
    /// A hollow, buzzing tone.
    Square,
    /// A soft tone with few overtones.
    Triangle,
    /// A bright, sharp tone.
    Saw,
    /// Random hiss, used for impacts.
    Noise,
}

/// The voice of the theme; the seed may swap it for a related one.
pub const THEME_LEAD: Wave = Wave::Sine;

/// A sound that can be played.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// The player moved.
    Move,
    /// A target was collected.
    Collect,
    /// Something hurt the player.
    Hit,
    /// The game was won.
    Win,
    /// The game was lost.
    Lose,
    /// The player jumped.
    Jump,
    /// A new level started.
    Level,
}

impl Effect {
    /// Every effect.
    pub const ALL: [Effect; 7] = [
        Self::Move,
        Self::Collect,
        Self::Hit,
        Self::Win,
        Self::Lose,
        Self::Jump,
        Self::Level,
    ];

    /// Name used in addresses such as `/audio/collect.wav`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Move => "move",
            Self::Collect => "collect",
            Self::Hit => "hit",
            Self::Win => "win",
            Self::Lose => "lose",
            Self::Jump => "jump",
            Self::Level => "level",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|e| *e == self).unwrap_or(0)
    }
}

/// The choices a seed makes for the sound of one game.
#[derive(Debug, Clone)]
pub struct Voice {
    /// Semitones the whole key is moved up or down.
    pub shift: i32,
    /// The voice of melodies and bright effects.
    pub lead: Wave,
    /// Which of three designs each effect uses.
    pub design: [u8; 7],
    /// Speed of the music compared to the theme tempo.
    pub tempo_scale: f32,
    /// Bass line style, 0 to 3.
    pub bass: u8,
    /// Drum style, 0 to 2.
    pub drums: u8,
    /// Share of steps that carry a melody note.
    pub density: f64,
    /// Notes in the repeated melody phrase.
    pub phrase: u32,
    /// Whether the melody is played an octave higher.
    pub high: bool,
}

/// The voice for a seed. The same seed always gives the same voice.
pub fn voice(seed: u64) -> Voice {
    let mut rng = Rng::from_parts(seed, 5150);
    let lead = if rng.chance(0.55) {
        THEME_LEAD
    } else {
        [Wave::Square, Wave::Triangle, Wave::Saw, Wave::Sine][rng.below(4) as usize]
    };
    let mut design = [0u8; 7];
    for slot in &mut design {
        *slot = rng.below(3) as u8;
    }
    Voice {
        shift: rng.range(-3, 4) as i32,
        lead,
        design,
        tempo_scale: 0.88 + rng.below(25) as f32 / 100.0,
        bass: rng.below(4) as u8,
        drums: rng.below(3) as u8,
        density: 0.5 + rng.below(36) as f64 / 100.0,
        phrase: [4, 6, 8][rng.below(3) as usize],
        high: rng.chance(0.4),
    }
}

/// Beats per minute of the music for a seed.
pub fn tempo(seed: u64) -> f32 {
    TEMPO as f32 * voice(seed).tempo_scale
}

/// One note to play.
#[derive(Debug, Clone, Copy)]
struct Note {
    start: f32,
    seconds: f32,
    hz: f32,
    slide: f32,
    wave: Wave,
    volume: f32,
}

/// Frequency of a scale degree in the unshifted key. Degrees above the scale continue in the next octave.
pub fn pitch(degree: i32) -> f32 {
    pitch_shifted(degree, 0)
}

fn pitch_shifted(degree: i32, shift: i32) -> f32 {
    let size = SCALE.len() as i32;
    let octave = degree.div_euclid(size);
    let step = SCALE[degree.rem_euclid(size) as usize];
    ROOT_HZ * 2f32.powf((step + shift + 12 * octave) as f32 / 12.0)
}

fn render(notes: &[Note], seconds: f32, seed: u64) -> Vec<f32> {
    let total = (seconds * SAMPLE_RATE as f32) as usize;
    let mut buffer = vec![0.0f32; total];
    let mut noise = Rng::new(seed);
    for note in notes {
        let first = (note.start * SAMPLE_RATE as f32) as usize;
        let length = (note.seconds * SAMPLE_RATE as f32) as usize;
        let mut phase = 0.0f32;
        for index in 0..length {
            let Some(slot) = buffer.get_mut(first + index) else {
                break;
            };
            let progress = index as f32 / length as f32;
            let attack = (index as f32 / (0.004 * SAMPLE_RATE as f32)).min(1.0);
            let envelope = attack * (1.0 - progress).powf(1.4);
            let hz = note.hz * (1.0 + note.slide * progress);
            phase = (phase + hz / SAMPLE_RATE as f32).fract();
            *slot += oscillate(note.wave, phase, &mut noise) * envelope * note.volume;
        }
    }
    buffer
}

fn oscillate(wave: Wave, phase: f32, noise: &mut Rng) -> f32 {
    match wave {
        Wave::Sine => (phase * std::f32::consts::TAU).sin(),
        Wave::Square => {
            if phase < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        Wave::Triangle => 4.0 * (phase - 0.5).abs() - 1.0,
        Wave::Saw => 2.0 * phase - 1.0,
        Wave::Noise => noise.below(2001) as f32 / 1000.0 - 1.0,
    }
}

/// Encode samples between -1 and 1 as a 16 bit mono WAV file.
pub fn to_wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * MASTER_VOLUME * f32::from(i16::MAX)) as i16;
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

fn blip(
    voice: &Voice,
    start: f32,
    seconds: f32,
    degree: i32,
    slide: f32,
    wave: Wave,
    volume: f32,
) -> Note {
    Note {
        start,
        seconds,
        hz: pitch_shifted(degree, voice.shift),
        slide,
        wave,
        volume,
    }
}

/// Samples of one effect. The seed decides which of three designs the effect uses.
pub fn effect_samples(effect: Effect, seed: u64) -> Vec<f32> {
    let v = voice(seed);
    let lead = v.lead;
    let design = v.design[effect.index()];
    let b = |start, seconds, degree, slide, wave, volume| {
        blip(&v, start, seconds, degree, slide, wave, volume)
    };
    let (notes, length): (Vec<Note>, f32) = match (effect, design) {
        (Effect::Move, 0) => (vec![b(0.0, 0.06, 2, 0.15, lead, 0.35)], 0.06),
        (Effect::Move, 1) => (
            vec![
                b(0.0, 0.04, 0, 0.0, Wave::Noise, 0.12),
                b(0.0, 0.05, -4, -0.1, Wave::Sine, 0.4),
            ],
            0.05,
        ),
        (Effect::Move, _) => (
            vec![
                b(0.0, 0.03, 3, 0.0, lead, 0.3),
                b(0.03, 0.04, 5, 0.0, lead, 0.3),
            ],
            0.07,
        ),
        (Effect::Collect, 0) => (
            vec![
                b(0.0, 0.08, 4, 0.0, lead, 0.5),
                b(0.07, 0.16, 7, 0.0, lead, 0.5),
            ],
            0.24,
        ),
        (Effect::Collect, 1) => (
            (0..3)
                .map(|i| b(i as f32 * 0.06, 0.12, 3 + i * 2, 0.0, lead, 0.45))
                .collect(),
            0.3,
        ),
        (Effect::Collect, _) => (
            vec![
                b(0.0, 0.2, 3, 1.0, Wave::Square, 0.35),
                b(0.1, 0.12, 8, 0.0, Wave::Sine, 0.3),
            ],
            0.22,
        ),
        (Effect::Hit, 0) => (
            vec![
                b(0.0, 0.28, 0, -0.7, Wave::Noise, 0.7),
                b(0.0, 0.2, -3, -0.5, Wave::Square, 0.35),
            ],
            0.3,
        ),
        (Effect::Hit, 1) => (
            vec![
                b(0.0, 0.3, 1, -0.6, Wave::Saw, 0.5),
                b(0.05, 0.2, 0, 0.0, Wave::Noise, 0.3),
            ],
            0.32,
        ),
        (Effect::Hit, _) => (
            vec![
                b(0.0, 0.35, -2, -0.8, Wave::Sine, 0.7),
                b(0.0, 0.12, 0, 0.0, Wave::Noise, 0.5),
            ],
            0.36,
        ),
        (Effect::Win, 0) => (
            (0..5)
                .map(|i| b(i as f32 * 0.1, 0.22, i * 2, 0.0, lead, 0.45))
                .collect(),
            0.75,
        ),
        (Effect::Win, 1) => (
            vec![
                b(0.0, 0.15, 0, 0.0, lead, 0.4),
                b(0.15, 0.15, 2, 0.0, lead, 0.4),
                b(0.3, 0.45, 4, 0.0, lead, 0.4),
                b(0.3, 0.45, 7, 0.0, Wave::Triangle, 0.3),
            ],
            0.8,
        ),
        (Effect::Win, _) => (
            vec![
                b(0.0, 0.08, 4, 0.0, lead, 0.4),
                b(0.08, 0.08, 5, 0.0, lead, 0.4),
                b(0.16, 0.08, 4, 0.0, lead, 0.4),
                b(0.24, 0.08, 5, 0.0, lead, 0.4),
                b(0.32, 0.4, 9, 0.0, lead, 0.5),
            ],
            0.75,
        ),
        (Effect::Lose, 0) => (
            (0..4)
                .map(|i| b(i as f32 * 0.16, 0.3, 4 - i * 2, -0.08, Wave::Saw, 0.4))
                .collect(),
            0.95,
        ),
        (Effect::Lose, 1) => (
            vec![
                b(0.0, 0.8, 5, -0.7, Wave::Sine, 0.6),
                b(0.0, 0.8, 2, -0.5, Wave::Triangle, 0.3),
            ],
            0.85,
        ),
        (Effect::Lose, _) => (
            vec![
                b(0.0, 0.2, 3, 0.0, Wave::Square, 0.35),
                b(0.25, 0.2, 1, 0.0, Wave::Square, 0.35),
                b(0.5, 0.45, -2, -0.2, Wave::Square, 0.35),
            ],
            0.95,
        ),
        (Effect::Jump, 0) => (vec![b(0.0, 0.14, 1, 1.4, Wave::Square, 0.3)], 0.14),
        (Effect::Jump, 1) => (
            vec![
                b(0.0, 0.05, 3, 0.0, lead, 0.35),
                b(0.06, 0.07, 6, 0.0, lead, 0.35),
            ],
            0.14,
        ),
        (Effect::Jump, _) => (
            vec![
                b(0.0, 0.16, 0, 1.6, Wave::Sine, 0.5),
                b(0.05, 0.1, 4, 0.5, Wave::Triangle, 0.2),
            ],
            0.16,
        ),
        (Effect::Level, 0) => (
            (0..4)
                .map(|i| b(i as f32 * 0.07, 0.14, i * 2 + 2, 0.0, lead, 0.4))
                .collect(),
            0.45,
        ),
        (Effect::Level, 1) => (
            vec![
                b(0.0, 0.12, 2, 0.0, lead, 0.4),
                b(0.12, 0.12, 4, 0.0, lead, 0.4),
                b(0.24, 0.3, 7, 0.0, lead, 0.4),
            ],
            0.6,
        ),
        (Effect::Level, _) => (
            vec![
                b(0.0, 0.14, 0, 0.0, Wave::Triangle, 0.45),
                b(0.14, 0.34, 5, 0.0, Wave::Triangle, 0.45),
            ],
            0.5,
        ),
    };
    render(&notes, length, seed.wrapping_add(effect.index() as u64))
}

/// A looping tune composed from `seed`: a bass line, optional drums and a repeating melody phrase.
pub fn music_samples(seed: u64) -> Vec<f32> {
    let v = voice(seed);
    let beat = 60.0 / tempo(seed);
    let total = LOOP_BEATS as f32 * beat;
    let size = SCALE.len() as i32;
    let mut rng = Rng::from_parts(seed, 77);
    let mut notes = Vec::new();
    let mut add = |note: Note| {
        let seconds = note.seconds.min(total - note.start - 0.03);
        if seconds > 0.01 {
            notes.push(Note { seconds, ..note });
        }
    };
    let phrase: Vec<i32> = (0..v.phrase)
        .map(|_| rng.below(size as u64 + 3) as i32 + if v.high { size } else { 0 })
        .collect();
    for step in 0..LOOP_BEATS * 2 {
        let start = step as f32 * beat / 2.0;
        match v.bass {
            0 if step % 4 == 0 => {
                let degree = if step % 8 == 0 { 0 } else { 2 };
                add(blip(
                    &v,
                    start,
                    beat * 1.6,
                    degree - size,
                    0.0,
                    Wave::Triangle,
                    0.5,
                ));
            }
            1 if step % 2 == 0 => {
                let degree = (step as i32 / 2) % 4 * 2 % size;
                add(blip(
                    &v,
                    start,
                    beat * 0.8,
                    degree - size,
                    0.0,
                    Wave::Triangle,
                    0.45,
                ));
            }
            2 if step % 16 == 0 => add(blip(&v, start, beat * 7.5, -size, 0.0, Wave::Sine, 0.5)),
            3 if step % 2 == 1 => add(blip(
                &v,
                start,
                beat * 0.4,
                if step % 8 < 4 { -size } else { 2 - size },
                0.0,
                Wave::Square,
                0.2,
            )),
            _ => {}
        }
        if v.drums >= 1 && step % 2 == 1 {
            add(blip(&v, start, 0.04, 0, 0.0, Wave::Noise, 0.12));
        }
        if v.drums == 2 && step % 8 == 0 {
            add(Note {
                start,
                seconds: 0.12,
                hz: 90.0,
                slide: -0.6,
                wave: Wave::Sine,
                volume: 0.6,
            });
        }
        if rng.chance(v.density) {
            let mut degree = phrase[(step % v.phrase) as usize];
            if rng.chance(0.2) {
                degree += rng.range(-1, 1) as i32;
            }
            add(blip(
                &v,
                start,
                beat * 0.45,
                degree.max(0),
                0.0,
                v.lead,
                0.22,
            ));
        }
    }
    render(&notes, total, seed)
}

/// WAV data for a clip name such as `move`, `win` or `music`.
pub fn clip(name: &str, seed: u64) -> Option<Vec<u8>> {
    if name == "music" {
        return Some(to_wav(&music_samples(seed)));
    }
    Effect::ALL
        .iter()
        .find(|effect| effect.name() == name)
        .map(|effect| to_wav(&effect_samples(*effect, seed)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0f32, |max, s| max.max(s.abs()))
    }

    #[test]
    fn wav_files_have_a_valid_header() {
        let wav = to_wav(&[0.0, 0.5, -0.5]);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(wav.len(), 44 + 6);
        assert_eq!(u32::from_le_bytes([wav[40], wav[41], wav[42], wav[43]]), 6);
    }

    #[test]
    fn every_effect_makes_audible_finite_sound_for_many_seeds() {
        for seed in 0..40 {
            for effect in Effect::ALL {
                let samples = effect_samples(effect, seed);
                assert!(samples.len() > 500, "{} is too short", effect.name());
                assert!(samples.iter().all(|s| s.is_finite()));
                assert!(loudest(&samples) > 0.05, "{} is silent", effect.name());
            }
        }
    }

    #[test]
    fn seeds_change_how_the_game_sounds() {
        let sounds = |seed: u64| -> Vec<Vec<f32>> {
            Effect::ALL
                .iter()
                .map(|e| effect_samples(*e, seed))
                .collect()
        };
        let distinct = (0..24u64)
            .map(|seed| {
                format!(
                    "{:?}",
                    sounds(seed)
                        .iter()
                        .map(|s| (s.len(), (s.iter().sum::<f32>() * 1000.0) as i64))
                        .collect::<Vec<_>>()
                )
            })
            .collect::<std::collections::BTreeSet<_>>();
        assert!(
            distinct.len() >= 20,
            "only {} distinct sound sets in 24 seeds",
            distinct.len()
        );
        let music = (0..24u64)
            .map(|seed| music_samples(seed).len())
            .collect::<std::collections::BTreeSet<_>>();
        assert!(music.len() >= 6, "the music tempo barely varies");
    }

    #[test]
    fn music_is_a_deterministic_loop_that_depends_on_the_seed() {
        for seed in [1, 2, 3, 4, 5, 6] {
            let a = music_samples(seed);
            assert_eq!(a, music_samples(seed));
            let seconds = a.len() as f32 / SAMPLE_RATE as f32;
            let expected = LOOP_BEATS as f32 * 60.0 / tempo(seed);
            assert!((seconds - expected).abs() < 0.01);
            assert!(loudest(&a) > 0.05);
            assert!(
                a.last().is_some_and(|s| s.abs() < 0.05),
                "the loop must end quietly"
            );
        }
        assert_ne!(music_samples(1), music_samples(2));
    }

    #[test]
    fn pitches_rise_with_the_scale_degree() {
        assert!((pitch(0) - ROOT_HZ).abs() < 0.01);
        for degree in 0..SCALE.len() as i32 * 2 {
            assert!(pitch(degree + 1) > pitch(degree));
        }
        assert!((pitch(SCALE.len() as i32) - ROOT_HZ * 2.0).abs() < 0.1);
    }

    #[test]
    fn clips_are_found_by_name() {
        assert!(clip("collect", 1).is_some());
        assert!(clip("jump", 1).is_some());
        assert!(clip("level", 1).is_some());
        assert!(clip("music", 1).is_some());
        assert!(clip("nothing", 1).is_none());
    }
}
