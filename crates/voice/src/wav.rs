//! A recording as the page sends it: WAV, 16-bit, one channel, 16 kHz. Read a window at a time,
//! cut where it is quietest, so that a long one never stands whole in memory. And what is spoken,
//! written as a WAV for whoever takes only files.

use std::{
    fmt::Write,
    io::{self, Read},
};

/// What the page records at and the models hear at.
pub(crate) const RATE: u32 = 16_000;
const WINDOW: usize = 30 * RATE as usize;
/// The cut is looked for this far back from the end of a window.
const SEEK: usize = 5 * RATE as usize;
/// The same, where each window is a line with its time: shorter ones say when better.
const LINE_WINDOW: usize = 10 * RATE as usize;
const LINE_SEEK: usize = 3 * RATE as usize;
/// The quiet is measured over this much.
const BLOCK: usize = RATE as usize / 10;
/// Chunks before the sound that are not the sound are skipped, up to this.
const MOST_CHUNKS: usize = 16;

#[derive(Debug, thiserror::Error)]
pub enum WavError {
    #[error("this is not a recording that can be heard")]
    Unknown,
    #[error(transparent)]
    Read(#[from] io::Error),
}

#[derive(Debug)]
pub struct Wav<R> {
    input: R,
    /// Bytes of sound not read yet.
    left: u64,
    carried: Vec<f32>,
    window: usize,
    seek: usize,
    /// Samples given out already.
    given: u64,
}

impl<R: Read> Wav<R> {
    /// # Errors
    ///
    /// Fails when it is not a WAV of the one kind the page sends.
    pub fn open(mut input: R) -> Result<Self, WavError> {
        let riff: [u8; 12] = take(&mut input)?;
        if &riff[..4] != b"RIFF" || &riff[8..] != b"WAVE" {
            return Err(WavError::Unknown);
        }
        let mut known = false;
        for _ in 0..MOST_CHUNKS {
            let head: [u8; 8] = take(&mut input)?;
            let size = u64::from(u32::from_le_bytes([head[4], head[5], head[6], head[7]]));
            match &head[..4] {
                b"data" if known => {
                    return Ok(Self {
                        input,
                        left: size,
                        carried: Vec::new(),
                        window: WINDOW,
                        seek: SEEK,
                        given: 0,
                    });
                }
                b"fmt " => {
                    let format: [u8; 16] = take(&mut input)?;
                    let number = |at: usize| u16::from_le_bytes([format[at], format[at + 1]]);
                    let rate = u32::from_le_bytes([format[4], format[5], format[6], format[7]]);
                    if (number(0), number(2), rate, number(14)) != (1, 1, RATE, 16) {
                        return Err(WavError::Unknown);
                    }
                    known = true;
                    skip(&mut input, size.saturating_sub(16))?;
                }
                _ => skip(&mut input, size + size % 2)?,
            }
        }
        Err(WavError::Unknown)
    }

    /// Cuts into the shorter stretches of one line each.
    #[must_use]
    pub fn by_lines(mut self) -> Self {
        (self.window, self.seek) = (LINE_WINDOW, LINE_SEEK);
        self
    }

    /// The second the next stretch begins at.
    #[must_use]
    pub fn at(&self) -> u32 {
        u32::try_from(self.given / u64::from(RATE)).unwrap_or(u32::MAX)
    }

    /// The next stretch to hear, at most 30 seconds, or none at the end.
    ///
    /// # Errors
    ///
    /// Fails when the file cannot be read.
    pub fn window(&mut self) -> io::Result<Option<Vec<f32>>> {
        let mut samples = std::mem::take(&mut self.carried);
        let wanted = ((self.window - samples.len()) as u64 * 2).min(self.left);
        let mut bytes = Vec::new();
        self.input.by_ref().take(wanted).read_to_end(&mut bytes)?;
        // A file cut short ends where it was cut.
        self.left = if (bytes.len() as u64) < wanted {
            0
        } else {
            self.left - wanted
        };
        let (pairs, _) = bytes.as_chunks::<2>();
        samples.extend(
            pairs
                .iter()
                .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0),
        );
        if self.left > 0 && samples.len() > self.seek {
            self.carried = samples.split_off(quietest(&samples, self.seek));
        }
        self.given += samples.len() as u64;
        Ok((!samples.is_empty()).then_some(samples))
    }
}

/// What a WAV file of `bytes` of 16-bit sound of one channel, recorded at `rate`, begins with.
#[must_use]
pub fn wav_header(rate: u32, bytes: u32) -> Vec<u8> {
    let mut header = b"RIFF".to_vec();
    header.extend(bytes.saturating_add(36).to_le_bytes());
    header.extend(b"WAVEfmt ");
    // The length of what follows, PCM of one channel, and two bytes of 16 bits for each sample.
    for part in [16, 0x0001_0001, rate, rate.saturating_mul(2), 0x0010_0002] {
        header.extend(u32::to_le_bytes(part));
    }
    header.extend(b"data");
    header.extend(bytes.to_le_bytes());
    header
}

/// A WAV file of 16-bit sound of one channel, recorded at `rate`.
#[must_use]
pub fn wav_file(rate: u32, sound: &[u8]) -> Vec<u8> {
    let mut file = wav_header(rate, u32::try_from(sound.len()).unwrap_or(u32::MAX));
    file.extend_from_slice(sound);
    file
}

/// Adds what was said in a stretch: after the one before, or on a line of its own after the second
/// it begins at.
pub fn join(heard: &mut String, said: &str, at: Option<u32>) {
    if said.is_empty() {
        return;
    }
    if !heard.is_empty() {
        heard.push(if at.is_some() { '\n' } else { ' ' });
    }
    if let Some(at) = at {
        let (hours, minutes, seconds) = (at / 3600, at / 60 % 60, at % 60);
        let hours = match hours {
            0 => String::new(),
            hours => format!("{hours}:"),
        };
        // Writing to a string never fails.
        let _ = write!(heard, "[{hours}{minutes:02}:{seconds:02}] ");
    }
    heard.push_str(said);
}

/// The middle of the quietest block near the end.
fn quietest(samples: &[f32], seek: usize) -> usize {
    let from = samples.len() - seek;
    let energy = |block: &[f32]| block.iter().map(|one| one * one).sum::<f32>();
    let (blocks, _) = samples[from..].as_chunks::<BLOCK>();
    let found = blocks
        .iter()
        .enumerate()
        .min_by(|a, b| energy(a.1).total_cmp(&energy(b.1)));
    found.map_or(samples.len(), |(block, _)| from + block * BLOCK + BLOCK / 2)
}

fn take<const N: usize>(input: &mut impl Read) -> Result<[u8; N], WavError> {
    let mut read = [0; N];
    input.read_exact(&mut read).map_err(|error| {
        if error.kind() == io::ErrorKind::UnexpectedEof {
            WavError::Unknown
        } else {
            error.into()
        }
    })?;
    Ok(read)
}

fn skip(input: &mut impl Read, bytes: u64) -> io::Result<()> {
    io::copy(&mut input.take(bytes), &mut io::sink()).map(drop)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};

    use super::*;

    fn wav(rate: u32, samples: &[i16]) -> Vec<u8> {
        let sound: Vec<u8> = samples.iter().flat_map(|one| one.to_le_bytes()).collect();
        wav_file(rate, &sound)
    }

    #[test]
    fn a_long_recording_is_cut_where_it_is_quiet() -> Result<()> {
        let mut samples = vec![10_000_i16; WINDOW + RATE as usize];
        let quiet = WINDOW - 2 * RATE as usize;
        samples[quiet..quiet + BLOCK].fill(0);
        let file = wav(RATE, &samples);
        let mut read = Wav::open(&file[..])?;
        let first = read.window()?.context("a window")?;
        assert_eq!(first.len(), quiet + BLOCK / 2);
        let rest = read.window()?.context("the rest")?;
        assert_eq!(first.len() + rest.len(), samples.len());
        assert_eq!(read.window()?, None);
        Ok(())
    }

    #[test]
    fn by_lines_the_stretches_are_shorter_and_each_says_when_it_begins() -> Result<()> {
        let file = wav(RATE, &vec![10_000_i16; 25 * RATE as usize]);
        let mut read = Wav::open(&file[..])?.by_lines();
        let mut begins = Vec::new();
        loop {
            let at = read.at();
            if read.window()?.is_none() {
                break;
            }
            begins.push(at);
        }
        assert_eq!(begins.first(), Some(&0));
        assert!(begins.len() >= 3, "{begins:?}");
        assert!(
            begins.windows(2).all(|two| two[1] - two[0] <= 10),
            "{begins:?}"
        );
        Ok(())
    }

    #[test]
    fn what_was_said_is_one_sentence_or_lines_with_their_times() {
        let mut plain = String::new();
        let mut timed = String::new();
        for (said, at) in [("Oi.", 0), ("", 8), ("Até já.", 75), ("Tchau.", 3_700)] {
            join(&mut plain, said, None);
            join(&mut timed, said, Some(at));
        }
        assert_eq!(plain, "Oi. Até já. Tchau.");
        assert_eq!(timed, "[00:00] Oi.\n[01:15] Até já.\n[1:01:40] Tchau.");
    }

    #[test]
    fn only_the_recording_of_the_page_is_taken() {
        for file in [
            b"".to_vec(),
            b"ID3 not a wav at all".to_vec(),
            wav(44_100, &[0]),
        ] {
            assert!(Wav::open(&file[..]).is_err());
        }
    }
}
