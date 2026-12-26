//! What a sentence sounds like once it leaves the model: without the quiet the model puts around
//! it, which between two sentences is heard as waiting, and at the speed the person chose, with the
//! voice keeping its pitch. Sound goes through as it arrives.

use crate::protocol::{NORMAL_SPEED, SAMPLE_RATE};

/// A sample this small is quiet.
const QUIET: u16 = 250;
/// Quiet kept before the first sound and after the last, so that neither is clipped.
const LEAD: usize = SAMPLE_RATE as usize / 100;
const TAIL: usize = SAMPLE_RATE as usize * 3 / 100;

/// Of one stretched piece, and how far from its place one that fits better is looked for.
const PIECE: usize = SAMPLE_RATE as usize * 3 / 100;
const HOP: usize = PIECE / 2;
const SEARCH: usize = SAMPLE_RATE as usize / 100;

/// One sentence on its way out, in the samples of 16 bits that the model makes.
#[derive(Debug)]
pub(crate) struct Pace {
    /// A byte of a sample that arrived halved.
    half: Option<u8>,
    trim: Trim,
    stretch: Option<Stretch>,
}

impl Pace {
    pub(crate) fn new(speed: u16) -> Self {
        Self {
            half: None,
            trim: Trim::default(),
            stretch: (speed != NORMAL_SPEED).then(|| Stretch::new(speed)),
        }
    }

    /// What of this piece can go out now.
    pub(crate) fn push(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut whole: Vec<u8> = self.half.take().into_iter().collect();
        whole.extend_from_slice(bytes);
        let (pairs, rest) = whole.as_chunks::<2>();
        self.half = rest.first().copied();
        let samples = pairs.iter().map(|two| i16::from_le_bytes(*two));
        let kept = self.trim.push(samples);
        bytes_of(match &mut self.stretch {
            Some(stretch) => stretch.push(&kept),
            None => kept,
        })
    }

    /// What was held back, once the sentence ended.
    pub(crate) fn finish(mut self) -> Vec<u8> {
        let tail = self.trim.finish();
        bytes_of(match self.stretch.take() {
            Some(mut stretch) => {
                let mut out = stretch.push(&tail);
                out.extend(stretch.finish());
                out
            }
            None => tail,
        })
    }
}

fn bytes_of(samples: Vec<i16>) -> Vec<u8> {
    samples.iter().flat_map(|one| one.to_le_bytes()).collect()
}

/// Quiet held until it is known to be in the middle, and dropped when it was at an end.
#[derive(Debug, Default)]
struct Trim {
    began: bool,
    quiet: Vec<i16>,
}

impl Trim {
    fn push(&mut self, samples: impl Iterator<Item = i16>) -> Vec<i16> {
        let mut out = Vec::new();
        for sample in samples {
            if sample.unsigned_abs() <= QUIET {
                self.quiet.push(sample);
                // Before the first sound only the lead is kept, cut now and then, not at each sample.
                if !self.began && self.quiet.len() > 2 * LEAD {
                    self.quiet.drain(..self.quiet.len() - LEAD);
                }
                continue;
            }
            if !self.began {
                self.began = true;
                self.quiet.drain(..self.quiet.len().saturating_sub(LEAD));
            }
            out.append(&mut self.quiet);
            out.push(sample);
        }
        out
    }

    /// The quiet after the last sound, cut short. A sentence with no sound at all has none.
    fn finish(&mut self) -> Vec<i16> {
        let mut quiet = std::mem::take(&mut self.quiet);
        quiet.truncate(if self.began { TAIL } else { 0 });
        quiet
    }
}

/// Overlaps pieces taken further apart, or closer, than they are put down, each where it goes on
/// best from the one before: the length changes and the pitch does not.
#[derive(Debug)]
struct Stretch {
    /// How far apart the pieces are taken.
    step: usize,
    sound: Vec<i16>,
    /// Where the piece before was taken, and where the next one is wanted.
    before: Option<usize>,
    wanted: usize,
}

impl Stretch {
    fn new(speed: u16) -> Self {
        Self {
            step: HOP * usize::from(speed) / usize::from(NORMAL_SPEED),
            sound: Vec::new(),
            before: None,
            wanted: 0,
        }
    }

    fn push(&mut self, samples: &[i16]) -> Vec<i16> {
        self.sound.extend_from_slice(samples);
        let mut out = Vec::new();
        loop {
            let Some(before) = self.before else {
                if self.sound.len() < PIECE {
                    break;
                }
                out.extend_from_slice(&self.sound[..HOP]);
                (self.before, self.wanted) = (Some(0), self.step);
                continue;
            };
            if self.sound.len() < (self.wanted + SEARCH).max(before) + PIECE {
                break;
            }
            let follows = &self.sound[before + HOP..before + PIECE];
            let at = best(&self.sound, self.wanted, follows);
            let taken = &self.sound[at..at + HOP];
            out.extend(
                follows
                    .iter()
                    .zip(taken)
                    .enumerate()
                    .map(|(place, (&old, &new))| fade(old, new, place)),
            );
            self.wanted += self.step;
            let spent = at.min(self.wanted.saturating_sub(SEARCH));
            self.sound.drain(..spent);
            self.before = Some(at - spent);
            self.wanted -= spent;
        }
        out
    }

    /// What follows the last piece, as it is.
    fn finish(self) -> Vec<i16> {
        let from = self.before.map_or(0, |at| at + HOP);
        self.sound.get(from..).unwrap_or_default().to_vec()
    }
}

/// Where, near `wanted`, the sound looks most like `follows`.
fn best(sound: &[i16], wanted: usize, follows: &[i16]) -> usize {
    let from = wanted.saturating_sub(SEARCH);
    let alike = |at: usize| -> i64 {
        sound[at..at + follows.len()]
            .iter()
            .zip(follows)
            .map(|(&one, &other)| i64::from(one) * i64::from(other))
            .sum()
    };
    // Of the ones alike, the nearest to where it was wanted.
    (from..=wanted + SEARCH)
        .max_by_key(|&at| (alike(at), usize::MAX - at.abs_diff(wanted)))
        .unwrap_or(wanted)
}

/// From `old` to `new`, `place` samples into the overlap.
fn fade(old: i16, new: i16, place: usize) -> i16 {
    // An overlap is a few hundred samples.
    let (place, whole) = (
        i32::try_from(place).unwrap_or(i32::MAX),
        i32::try_from(HOP).unwrap_or(i32::MAX),
    );
    let mixed = (i32::from(old) * (whole - place) + i32::from(new) * place) / whole;
    // Between two samples of 16 bits there is nothing that is not one.
    i16::try_from(mixed).unwrap_or(old)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tone of 200 Hz, as long as asked.
    fn tone(samples: usize) -> Vec<i16> {
        (0..samples)
            .map(|at| if at % 120 < 60 { 4_000 } else { -4_000 })
            .collect()
    }

    fn through(speed: u16, sound: &[i16], piece: usize) -> Vec<i16> {
        let mut pace = Pace::new(speed);
        let bytes = bytes_of(sound.to_vec());
        let mut out: Vec<u8> = bytes.chunks(piece).flat_map(|one| pace.push(one)).collect();
        out.extend(pace.finish());
        let (pairs, _) = out.as_chunks::<2>();
        pairs.iter().map(|two| i16::from_le_bytes(*two)).collect()
    }

    fn crossings(sound: &[i16]) -> usize {
        sound
            .windows(2)
            .filter(|two| (two[0] < 0) != (two[1] < 0))
            .count()
    }

    #[test]
    fn the_quiet_around_a_sentence_goes_and_the_quiet_within_stays() {
        let quiet = vec![0_i16; SAMPLE_RATE as usize / 2];
        let said = tone(2_400);
        let sound = [&quiet[..], &said, &quiet, &said, &quiet].concat();
        let out = through(NORMAL_SPEED, &sound, 777);
        assert_eq!(out.len(), LEAD + said.len() * 2 + quiet.len() + TAIL);
        assert_eq!(out[LEAD..LEAD + said.len()], said);
        assert!(through(NORMAL_SPEED, &quiet, 4_800).is_empty());
    }

    #[test]
    fn another_speed_changes_how_long_it_takes_and_not_the_pitch() {
        let sound = tone(SAMPLE_RATE as usize * 2);
        for speed in [80_u16, 125, 150] {
            let out = through(speed, &sound, 4_801);
            let wanted = sound.len() * 100 / usize::from(speed);
            assert!(
                out.len().abs_diff(wanted) < wanted / 12,
                "{speed}: {}",
                out.len()
            );
            // As many turns of the wave in each stretch of time as before.
            let turns = crossings(&out) * 1_000 / out.len();
            let before = crossings(&sound) * 1_000 / sound.len();
            assert!(turns.abs_diff(before) <= 1, "{speed}: {turns} and {before}");
        }
    }

    #[test]
    fn how_the_sound_is_cut_into_pieces_changes_nothing() {
        let sound = [vec![0; 1_000], tone(20_000), vec![0; 5_000]].concat();
        for speed in [NORMAL_SPEED, 125] {
            assert_eq!(through(speed, &sound, 311), through(speed, &sound, 48_000));
        }
    }
}
