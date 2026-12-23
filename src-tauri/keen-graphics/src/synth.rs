//! Plays what [`crate::audio`] reads: music and AdLib sounds on an emulated
//! OPL2 chip, PC speaker sounds as the square wave they are. Everything
//! comes out as 16-bit mono at [`RATE`].

use oplon::Opl2;

/// Samples per second of what comes out.
pub const RATE: u32 = 44_100;

/// How often a second music goes on, in Keen 4-6 and in TSRMUSIC, which
/// plays that of Keen 1-3 mods.
const MUSIC_RATE: f64 = 560.0;

/// How often a second a sound goes on in Keen 4-6 and Keen Dreams.
pub const GALAXY_RATE: f64 = 140.0;

/// The same in Keen 1-3, which set the timer to 8192.
pub const VORTICONS_RATE: f64 = TIMER / 8192.0;

/// The clock of the PC's timer, which the speaker's tones divide.
const TIMER: f64 = 1_193_181.0;

/// Damaged music may pause for days.
const LONGEST: usize = RATE as usize * 60 * 10;

/// The last notes fade out for this long. `FADE` in `src/inside/player.ts` is
/// the same.
const FADE: usize = RATE as usize / 4;

/// Chosen by ear (owner, 2026-12-23), so sounds of both kinds and music go
/// together.
const CHIP_GAIN: f32 = 2.5;
const SPEAKER_LEVEL: f32 = 5000.0;

/// Starts a new note, in the registers from 0xB0 on.
const KEY_ON: u8 = 0x20;

struct Chip {
    opl: Opl2,
    /// The registers from 0xA0 and 0xB0 on, by channel.
    low: [u8; 9],
    high: [u8; 9],
}

impl Chip {
    fn new() -> Chip {
        let mut opl = Opl2::new(RATE);
        // The games allow other waves than the sine first.
        opl.write_reg(0x01, 0x20);
        Chip {
            opl,
            low: [0; 9],
            high: [0; 9],
        }
    }

    fn write(&mut self, register: u8, value: u8) {
        let channel = usize::from(register & 0x0F);
        match register {
            0xA0..=0xA8 => self.low[channel] = value,
            0xB0..=0xB8 => {
                let before = std::mem::replace(&mut self.high[channel], value);
                if before & value & KEY_ON == 0 {
                    self.opl.write_reg(0xA0 + channel as u8, self.low[channel]);
                    self.opl.write_reg(register, value);
                    return;
                }
            }
            _ => return self.opl.write_reg(register, value),
        }
        // Only the pitch changes. oplon 1.0.0 would strike a note that
        // sounds already anew, which the chip doesn't.
        let high = self.high[channel];
        if high & KEY_ON != 0 {
            let number = u16::from(high & 3) << 8 | u16::from(self.low[channel]);
            self.opl.set_frequency(channel, number, high >> 2 & 7);
        }
    }

    fn sample(&mut self) -> f32 {
        // Both sides are the same.
        self.opl.render_frame().0 as f32 * CHIP_GAIN
    }

    /// Lets go of all notes and lets them fade.
    fn finish(mut self, mut out: Vec<f32>) -> Vec<i16> {
        for channel in 0..9 {
            self.write(0xB0 + channel, self.high[usize::from(channel)] & !KEY_ON);
        }
        self.write(0xBD, 0);
        out.extend((0..FADE).map(|n| self.sample() * (FADE - n) as f32 / FADE as f32));
        // Some mods' music is too loud: all of it gets quieter, not only
        // its peaks.
        let peak = out.iter().fold(0f32, |peak, s| peak.max(s.abs()));
        let fits = (f32::from(i16::MAX) / peak).min(1.0);
        out.into_iter().map(|s| (s * fits) as i16).collect()
    }
}

/// How many samples there are after `steps` at `rate` a second.
fn samples(steps: u64, rate: f64) -> usize {
    ((steps as f64 * f64::from(RATE) / rate) as usize).min(LONGEST)
}

/// How long `music` plays, in samples, without the fading.
fn music_length(music: &[u8]) -> usize {
    let units = music.as_chunks::<4>().0.iter();
    let steps = units.map(|u| u64::from(u16::from_le_bytes([u[2], u[3]])));
    samples(steps.sum(), MUSIC_RATE)
}

/// How many seconds `music` plays.
pub fn music_seconds(music: &[u8]) -> u32 {
    (music_length(music) as u32).div_ceil(RATE)
}

/// Music as [`crate::audio::Audio`] has it: a register, its value and how
/// long to wait after.
pub fn music(music: &[u8]) -> Vec<i16> {
    let mut chip = Chip::new();
    let mut out = Vec::with_capacity(music_length(music) + FADE);
    let mut steps = 0;
    for &[register, value, low, high] in music.as_chunks::<4>().0 {
        chip.write(register, value);
        steps += u64::from(u16::from_le_bytes([low, high]));
        let end = samples(steps, MUSIC_RATE);
        while out.len() < end {
            out.push(chip.sample());
        }
        if end == LONGEST {
            break;
        }
    }
    chip.finish(out)
}

/// What of an AdLib sound sets up the chip: 16 bytes of the instrument, of
/// which the game uses 10, and the octave.
const INSTRUMENT: [u8; 10] = [0x20, 0x23, 0x40, 0x43, 0x60, 0x63, 0x80, 0x83, 0xE0, 0xE3];
const OCTAVE: usize = 16;

/// A sound as the AdLib card plays it: instrument, octave and a pitch for
/// every step, 0 for none.
pub fn adlib(sound: &[u8]) -> Vec<i16> {
    let Some((head, notes)) = sound.split_at_checked(OCTAVE + 1) else {
        return Vec::new();
    };
    let mut chip = Chip::new();
    for (register, value) in INSTRUMENT.into_iter().zip(head) {
        chip.write(register, *value);
    }
    let octave = (head[OCTAVE] & 7) << 2;
    let mut out = Vec::new();
    for (step, &note) in (1..).zip(notes) {
        if note == 0 {
            chip.write(0xB0, 0);
        } else {
            chip.write(0xA0, note);
            chip.write(0xB0, octave | KEY_ON);
        }
        let end = samples(step, GALAXY_RATE);
        while out.len() < end {
            out.push(chip.sample());
        }
    }
    chip.finish(out)
}

/// A sound as the PC speaker plays it, `rate` steps a second: what the
/// timer's clock is divided by, 0 for silence.
pub fn speaker(tones: &[u16], rate: f64) -> Vec<i16> {
    /// Averaged into each sample, so high tones don't whistle.
    const PARTS: u32 = 16;
    let mut out = Vec::new();
    let mut phase = 0.0;
    for (step, &tone) in (1..).zip(tones) {
        let turn = match tone {
            0 => 0.0,
            _ => TIMER / f64::from(tone) / f64::from(RATE * PARTS),
        };
        let end = samples(step, rate);
        while out.len() < end {
            let mut up = 0i32;
            if tone != 0 {
                for _ in 0..PARTS {
                    phase = (phase + turn).fract();
                    up += if phase < 0.5 { 1 } else { -1 };
                }
            }
            out.push((up as f32 / PARTS as f32 * SPEAKER_LEVEL) as i16);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How often a second it goes from below to above the middle.
    fn pitch(samples: &[i16]) -> f64 {
        let rises = samples.windows(2).filter(|w| w[0] <= 0 && w[1] > 0).count();
        rises as f64 * f64::from(RATE) / samples.len() as f64
    }

    fn loudness(samples: &[i16]) -> f64 {
        let sum: f64 = samples.iter().map(|s| f64::from(*s).powi(2)).sum();
        (sum / samples.len() as f64).sqrt()
    }

    #[test]
    fn the_speaker_divides_the_timers_clock() {
        // A second of 1000 Hz, one of silence.
        let tones = [[1193; 140], [0; 140]].concat();
        let out = speaker(&tones, GALAXY_RATE);
        let (tone, silence) = out.split_at(RATE as usize);
        assert!((pitch(tone) - 1000.0).abs() < 2.0, "{}", pitch(tone));
        assert_eq!(silence.len(), RATE as usize);
        assert!(silence.iter().all(|s| *s == 0));
        // Keen 1-3 go faster.
        let quick = speaker(&tones, VORTICONS_RATE).len() as f64;
        assert!((out.len() as f64 / quick - 145.65 / 140.0).abs() < 0.001);
    }

    /// A tone that is held as long as the key is.
    const HELD: [u8; 16] = [
        0x21, 0x21, 0x3F, 0, 0xFF, 0xF4, 0x0F, 0x4F, 0, 0, 0, 0, 0, 0, 0, 0,
    ];

    #[test]
    fn an_adlib_note_goes_on_until_a_zero() {
        // 0x80 in octave 4: 128 * 49716 / 2^16.
        let sound = [&HELD[..], &[4], &[0x80; 140], &[0; 140]].concat();
        let out = adlib(&sound);
        let second = RATE as usize;
        assert_eq!(out.len(), second * 2 + FADE);
        let pitch = pitch(&out[..second]);
        assert!((pitch - 97.0).abs() < 2.0, "{pitch}");
        assert!(loudness(&out[second * 3 / 2..second * 2]) < 1.0);
        // It isn't struck anew at each step: it has faded to its held level.
        let start = loudness(&out[..second / 50]);
        let held = loudness(&out[second / 2..second]);
        assert!(held > 100.0 && held < start * 0.8, "{start} {held}");
        assert!(adlib(&HELD).is_empty());
    }

    #[test]
    fn music_waits_560_times_a_second() {
        let unit = |register, value, wait: u16| {
            let [low, high] = wait.to_le_bytes();
            [register, value, low, high]
        };
        let mut song: Vec<u8> = INSTRUMENT
            .iter()
            .zip(HELD)
            .flat_map(|(r, v)| unit(*r, v, 0))
            .collect();
        song.extend(unit(0xA0, 0x80, 0));
        song.extend(unit(0xB0, 4 << 2 | KEY_ON, 280));
        // An octave higher without a new note.
        song.extend(unit(0xB0, 5 << 2 | KEY_ON, 280));
        // Rests of an unfinished unit don't matter.
        song.extend([1, 2]);
        let out = music(&song);
        let second = RATE as usize;
        assert_eq!(out.len(), second + FADE);
        assert_eq!(music_seconds(&song), 1);
        assert!((pitch(&out[..second / 2]) - 97.0).abs() < 3.0);
        assert!((pitch(&out[second / 2..second]) - 194.0).abs() < 4.0);
    }

    #[test]
    fn loud_music_gets_quieter_as_a_whole() {
        // All nine channels at once.
        let operators = [0, 1, 2, 8, 9, 10, 16, 17, 18];
        let mut song = Vec::new();
        for (channel, operator) in (0u8..).zip(operators) {
            for (register, value) in INSTRUMENT.into_iter().zip(HELD) {
                song.extend([register + operator, value, 0, 0]);
            }
            song.extend([0xA0 + channel, 0x80, 0, 0]);
            song.extend([0xB0 + channel, 4 << 2 | KEY_ON, 0, 0]);
        }
        song.extend([0, 0, 0x30, 2]);
        let out = music(&song);
        let peak = out.iter().map(|s| s.unsigned_abs()).max().unwrap();
        let there = out.iter().filter(|s| s.unsigned_abs() == peak).count();
        assert!(peak >= 32766 && there < 5, "{peak} {there}");
    }

    #[test]
    fn endless_music_ends() {
        let song = [0, 0, 0xFF, 0xFF].repeat(1000);
        assert_eq!(music_seconds(&song), 600);
        assert_eq!(music(&song).len(), LONGEST + FADE);
    }
}
