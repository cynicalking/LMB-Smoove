//! Evens out the tone DTS Headphone:X gives the title's speakers (`LARP_SOUND_TONE`).
//!
//! Measured on 2026-12-25 in the running title: its last buffer for each of twelve speakers against what the PC
//! sends to the headphones, solved for each speaker's own filter (97 to 100 % explained, twice). Over all speakers,
//! against 500 to 8,000 Hz, the format takes 4 dB away at 120 to 250 Hz and 2 at 250 to 500, and adds 2 above
//! 12,000. Two filters even that out to within half a dB below 8,000 Hz. They are the same for every speaker, for
//! the differences between the speakers are what tells the direction.
//!
//! Other formats have a tone of their own, so this is off unless asked for.

use std::f64::consts::PI;
use std::sync::OnceLock;

/// More at 190 Hz, less from 14,000 Hz up: decibels at full strength.
const WARMTH: (f64, f64, f64) = (190.0, 5.0, 1.0);
const TOP: (f64, f64) = (14_000.0, -3.0);

/// The strength `LARP_SOUND_TONE` asks for: `dtsx` is as measured, a number from 0.1 to 2 is so many times that.
fn asked(value: Option<&str>) -> Option<f64> {
    let word = value?.trim().to_ascii_lowercase();
    if word == "dtsx" { Some(1.0) } else { word.parse::<f64>().ok().filter(|n| (0.1..=2.0).contains(n)) }
}

pub(super) fn strength() -> Option<f64> {
    static ASKED: OnceLock<Option<f64>> = OnceLock::new();
    *ASKED.get_or_init(|| asked(std::env::var("LARP_SOUND_TONE").ok().as_deref()))
}

/// A filter of second order: `b0 b1 b2 a1 a2` over `a0`.
type Filter = [f64; 5];

fn normal(b: [f64; 3], a: [f64; 3]) -> Filter {
    [b[0] / a[0], b[1] / a[0], b[2] / a[0], a[1] / a[0], a[2] / a[0]]
}

/// More or less around `hz` (R. Bristow-Johnson's formulas, as the next).
fn bell(rate: f64, hz: f64, db: f64, q: f64) -> Filter {
    let (w, g) = (2.0 * PI * hz / rate, 10f64.powf(db / 40.0));
    let (c, s) = (w.cos(), w.sin() / (2.0 * q));
    normal([1.0 + s * g, -2.0 * c, 1.0 - s * g], [1.0 + s / g, -2.0 * c, 1.0 - s / g])
}

/// More or less from `hz` up.
fn shelf(rate: f64, hz: f64, db: f64) -> Filter {
    let (w, g) = (2.0 * PI * hz / rate, 10f64.powf(db / 40.0));
    let (c, s) = (w.cos(), 2.0 * g.sqrt() * w.sin() / 2.0 * 2f64.sqrt());
    let (up, down) = (g + 1.0, g - 1.0);
    normal(
        [g * (up + down * c + s), -2.0 * g * (down + up * c), g * (up + down * c - s)],
        [up - down * c + s, 2.0 * (down - up * c), up - down * c - s],
    )
}

/// The filters of one speaker and what they remember of the samples before.
pub(super) struct Tone {
    filters: [Filter; 2],
    memory: [[f64; 2]; 2],
}

impl Tone {
    /// `None` for a rate the filters do not fit.
    pub(super) fn new(rate: u32, strength: f64) -> Option<Self> {
        let rate = f64::from(rate);
        (TOP.0 < rate * 0.45).then(|| Self {
            filters: [bell(rate, WARMTH.0, WARMTH.1 * strength, WARMTH.2), shelf(rate, TOP.0, TOP.1 * strength)],
            memory: [[0.0; 2]; 2],
        })
    }

    pub(super) fn apply(&mut self, samples: &mut [f32]) {
        for sample in samples {
            let mut x = f64::from(*sample);
            for (f, m) in self.filters.iter().zip(&mut self.memory) {
                let y = f[0] * x + m[0];
                *m = [f[1] * x - f[3] * y + m[1], f[2] * x - f[4] * y];
                x = y;
            }
            *sample = x as f32;
        }
        // Silence must not leave ever smaller numbers behind (slow to work with), and one bad sample not a bad filter.
        for value in self.memory.iter_mut().flatten() {
            if !value.is_finite() || value.abs() < 1e-15 {
                *value = 0.0;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How much louder a tone of `hz` comes out, in decibels, in blocks as Windows asks for them.
    fn gain(strength: f64, hz: f64) -> f64 {
        let mut tone = Tone::new(48_000, strength).unwrap();
        let mut sound: Vec<f32> = (0..48_000).map(|i| (0.1 * (2.0 * PI * hz * f64::from(i) / 48_000.0).sin()) as f32).collect();
        let power = |s: &[f32]| s[24_000..].iter().map(|&x| f64::from(x) * f64::from(x)).sum::<f64>();
        let before = power(&sound);
        sound.chunks_mut(480).for_each(|block| tone.apply(block));
        10.0 * (power(&sound) / before).log10()
    }

    #[test]
    fn the_upper_bass_comes_up_the_very_top_down_and_the_middle_stays() {
        for (hz, db, off) in [(30.0, 0.1, 0.2), (190.0, 5.0, 0.05), (1_000.0, 0.1, 0.15), (4_000.0, 0.0, 0.15), (18_000.0, -3.0, 0.5)] {
            assert!((gain(1.0, hz) - db).abs() < off, "{hz} Hz: {}", gain(1.0, hz));
        }
        assert!((gain(0.5, 190.0) - 2.5).abs() < 0.05);
    }

    #[test]
    fn it_is_off_unless_asked_for() {
        assert_eq!([None, Some("off"), Some(""), Some("0"), Some("3"), Some("nan"), Some("on")].map(asked), [None; 7]);
        assert_eq!((asked(Some(" DTSX ")), asked(Some("0.5")), asked(Some("2"))), (Some(1.0), Some(0.5), Some(2.0)));
    }

    #[test]
    fn silence_stays_silence_and_a_bad_sample_does_not_last() {
        let mut tone = Tone::new(48_000, 1.0).unwrap();
        let mut block = [0f32; 480];
        tone.apply(&mut block);
        assert!(block.iter().all(|&x| x == 0.0));
        block[7] = f32::NAN;
        tone.apply(&mut block);
        let mut next = [0.25f32; 480];
        tone.apply(&mut next);
        assert!(next.iter().all(|x| x.is_finite()));
        assert!(Tone::new(16_000, 1.0).is_none());
    }
}
