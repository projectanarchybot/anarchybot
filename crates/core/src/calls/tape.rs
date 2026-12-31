//! The sound of a call being recorded: what the microphone takes and what the bot says, each in
//! its place in time, mixed at the rate of what is heard.

use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
};

use anarchy_voice::HEARD_RATE;
use tokio::time::Instant;

/// A position in the recording, counted in samples from its beginning.
type At = u64;

/// A microphone piece this late for where its track ended is a pause, and not the delay of the line.
const SLACK: At = HEARD_RATE as At / 5;
/// How far behind the present the sound is given out, so that a late piece still finds its place.
const LAG: At = HEARD_RATE as At;

/// One side of the talk, from the first sample not given out yet.
#[derive(Debug, Default)]
struct Track(VecDeque<i16>);

impl Track {
    /// Silence up to `len` samples.
    fn pad(&mut self, len: usize) {
        if len > self.0.len() {
            self.0.resize(len, 0);
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct Mixer {
    microphone: Track,
    voice: Track,
    /// What of the voice did not make a whole step of the change of rate.
    carried: Vec<i16>,
    /// Samples given out already.
    given: At,
}

impl Mixer {
    /// Takes what the microphone took until `now`, as 16-bit samples at [`HEARD_RATE`].
    pub(super) fn heard(&mut self, sound: &[u8], now: At) {
        let samples = samples_of(sound);
        let began = now.saturating_sub(samples.len() as At);
        let ends = self.given + self.microphone.0.len() as At;
        if began > ends + SLACK {
            self.microphone.pad(self.since_given(began));
        }
        self.microphone.0.extend(samples);
    }

    /// Takes what the bot says from `now` on, as 16-bit samples at 24 kHz, after what of it is
    /// still to be heard.
    pub(super) fn said(&mut self, sound: &[u8], now: At) {
        self.voice.pad(self.since_given(now));
        let mut all = std::mem::take(&mut self.carried);
        all.extend(samples_of(sound));
        let (threes, rest) = all.as_chunks::<3>();
        // Two of every three: the ear does not miss what a phone never carried.
        for [first, second, third] in threes {
            let between = (i32::from(*second) + i32::from(*third)) / 2;
            // The mean of two samples is one.
            let between = i16::try_from(between).unwrap_or_default();
            self.voice.0.extend([*first, between]);
        }
        self.carried = rest.to_vec();
    }

    /// What was to be said after `now` is not: it was spoken over.
    pub(super) fn hush(&mut self, now: At) {
        self.voice.0.truncate(self.since_given(now));
        self.carried.clear();
    }

    /// What is settled by `now`, to be written down, as bytes of 16-bit samples.
    pub(super) fn settled(&mut self, now: At) -> Vec<u8> {
        self.give(self.since_given(now.saturating_sub(LAG)))
    }

    /// All that is left of a recording that ends at `now`. What of the voice was still to be heard
    /// is not in it.
    pub(super) fn rest(&mut self, now: At) -> Vec<u8> {
        self.hush(now);
        let left = self.microphone.0.len().max(self.voice.0.len());
        self.give(left)
    }

    fn since_given(&self, at: At) -> usize {
        // A call ends long before this does not fit.
        usize::try_from(at.saturating_sub(self.given)).unwrap_or(usize::MAX)
    }

    fn give(&mut self, count: usize) -> Vec<u8> {
        self.microphone.pad(count);
        self.voice.pad(count);
        self.given += count as At;
        let microphone = self.microphone.0.drain(..count);
        let voice = self.voice.0.drain(..count);
        microphone
            .zip(voice)
            .flat_map(|(one, other)| one.saturating_add(other).to_le_bytes())
            .collect()
    }
}

/// The mixer of one recording, on the clock of when it began, which the microphone and the
/// session write on.
#[derive(Debug)]
pub(super) struct Tape {
    began: Instant,
    mixer: Mutex<Mixer>,
}

impl Tape {
    pub(super) fn new() -> Self {
        Self {
            began: Instant::now(),
            mixer: Mutex::default(),
        }
    }

    pub(super) fn began(&self) -> Instant {
        self.began
    }

    pub(super) fn heard(&self, sound: &[u8]) {
        let now = self.now();
        self.mixer().heard(sound, now);
    }

    pub(super) fn said(&self, sound: &[u8]) {
        let now = self.now();
        self.mixer().said(sound, now);
    }

    pub(super) fn hush(&self) {
        let now = self.now();
        self.mixer().hush(now);
    }

    pub(super) fn settled(&self) -> Vec<u8> {
        let now = self.now();
        self.mixer().settled(now)
    }

    pub(super) fn rest(&self) -> Vec<u8> {
        let now = self.now();
        self.mixer().rest(now)
    }

    fn now(&self) -> At {
        let millis = u64::try_from(self.began.elapsed().as_millis()).unwrap_or(u64::MAX);
        millis.saturating_mul(u64::from(HEARD_RATE / 1_000))
    }

    fn mixer(&self) -> MutexGuard<'_, Mixer> {
        // Nothing done under this lock can panic.
        self.mixer.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn samples_of(sound: &[u8]) -> Vec<i16> {
    let (pairs, _) = sound.as_chunks::<2>();
    pairs.iter().map(|two| i16::from_le_bytes(*two)).collect()
}

#[cfg(test)]
mod tests {
    use super::{At, HEARD_RATE, Mixer, samples_of};

    const SECOND: At = HEARD_RATE as At;

    fn sound(value: i16, count: usize) -> Vec<u8> {
        std::iter::repeat_n(value, count)
            .flat_map(i16::to_le_bytes)
            .collect()
    }

    fn all(mixer: &mut Mixer, now: At) -> Vec<i16> {
        samples_of(&mixer.rest(now))
    }

    /// Catches a recording where one side pushes the other later in time.
    #[test]
    fn both_sides_are_heard_at_the_same_time() {
        let mut mixer = Mixer::default();
        mixer.said(&sound(100, 3), 0);
        mixer.heard(&sound(7, 2), 2);
        assert_eq!(all(&mut mixer, 2), [107, 107]);
    }

    /// Catches a pause in the microphone, as when muted, being closed up.
    #[test]
    fn a_pause_of_the_microphone_stays_a_pause() {
        let mut mixer = Mixer::default();
        mixer.heard(&sound(1, 1), 1);
        mixer.heard(&sound(2, 1), SECOND);
        let heard = all(&mut mixer, SECOND);
        assert_eq!(heard.len() as At, SECOND);
        assert_eq!((heard[0], heard[1], heard.last()), (1, 0, Some(&2)));
    }

    /// Catches the small delays of the line becoming clicks of silence.
    #[test]
    fn a_piece_a_little_late_goes_right_after_the_one_before() {
        let mut mixer = Mixer::default();
        mixer.heard(&sound(1, 800), 800);
        mixer.heard(&sound(2, 800), 2_600);
        assert_eq!(all(&mut mixer, 2_600).len(), 1_600);
    }

    /// Catches the voice recorded at its own rate, which would play slow.
    #[test]
    fn the_voice_takes_the_rate_of_what_is_heard_whatever_its_pieces() {
        let mut mixer = Mixer::default();
        for _ in 0..4 {
            mixer.said(&sound(5, 600), 0);
        }
        mixer.said(&sound(5, 1), 0);
        assert_eq!(all(&mut mixer, SECOND).len(), 1_600);
    }

    /// Catches what the person never heard being in the recording.
    #[test]
    fn what_was_spoken_over_or_not_yet_heard_is_left_out() {
        let mut mixer = Mixer::default();
        mixer.said(&sound(9, 2_400), 0);
        mixer.hush(100);
        assert_eq!(all(&mut mixer, SECOND).len(), 100);
        mixer.said(&sound(9, 2_400), SECOND);
        assert_eq!(all(&mut mixer, SECOND + 10).len() as At, SECOND - 100 + 10);
    }

    /// Catches sound written down before a late piece of the microphone could reach it.
    #[test]
    fn the_last_second_is_held_back_until_the_end() {
        let mut mixer = Mixer::default();
        mixer.heard(&sound(3, 100), 100);
        assert_eq!(mixer.settled(SECOND), Vec::<u8>::new());
        assert_eq!(mixer.settled(SECOND + 100).len(), 200);
    }

    /// Catches the two sides together wrapping around into noise.
    #[test]
    fn what_is_too_loud_together_stops_at_the_loudest() {
        let mut mixer = Mixer::default();
        mixer.said(&sound(30_000, 3), 0);
        mixer.heard(&sound(30_000, 2), 2);
        assert_eq!(all(&mut mixer, 2), [i16::MAX, i16::MAX]);
    }
}
