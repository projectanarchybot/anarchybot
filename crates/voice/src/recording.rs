//! What comes by a chat as a recording: WAV, taken as it is, or Opus in an Ogg file, which is made
//! the same WAV before anyone hears it. What it says of its own length and rate is not believed:
//! what is decoded is counted.

use std::io::Cursor;

use ogg::PacketReader;
use opus_decoder::OpusDecoder;

use crate::{wav::RATE, wav_file};

/// As long as the page records, in samples.
const LONGEST: usize = 10 * 60 * RATE as usize;
/// The longest packet of Opus, 120 ms.
const PACKET: usize = RATE as usize * 120 / 1000;

/// The recording as the WAV that is heard, or none for what nothing here reads.
#[must_use]
pub fn recording(bytes: Vec<u8>) -> Option<Vec<u8>> {
    match bytes.get(..4)? {
        b"RIFF" if bytes.get(8..12) == Some(b"WAVE") => Some(bytes),
        b"OggS" => from_opus(&bytes, LONGEST),
        _ => None,
    }
}

/// Nothing for more than `longest` samples.
fn from_opus(bytes: &[u8], longest: usize) -> Option<Vec<u8>> {
    let mut packets = PacketReader::new(Cursor::new(bytes));
    let head = packets.read_packet().ok()??;
    // Version, channels, what to leave out at the start, and how the channels are laid out.
    let &[version, channels, low, high, _, _, _, _, _, _, mapping, ..] =
        head.data.strip_prefix(b"OpusHead")?
    else {
        return None;
    };
    if version >= 16 || !(1..=2).contains(&channels) || mapping != 0 {
        return None;
    }
    if !packets.read_packet().ok()??.data.starts_with(b"OpusTags") {
        return None;
    }
    let mut decoder = OpusDecoder::new(RATE, 1).ok()?;
    let mut decoded = [0; PACKET];
    let mut sound = Vec::new();
    while let Some(packet) = packets.read_packet().ok()? {
        if packet.stream_serial() != head.stream_serial() {
            continue;
        }
        let samples = decoder.decode(&packet.data, &mut decoded, false).ok()?;
        if sound.len() / 2 + samples > longest {
            return None;
        }
        sound.extend(
            decoded
                .get(..samples)?
                .iter()
                .flat_map(|one| one.to_le_bytes()),
        );
    }
    // Counted at 48 kHz in the file.
    let skipped = usize::from(u16::from_le_bytes([low, high])) / 3 * 2;
    let sound = sound.get(skipped..).filter(|sound| !sound.is_empty())?;
    Some(wav_file(RATE, sound))
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result};
    use ogg::{PacketWriteEndInfo, PacketWriter};

    use super::*;
    use crate::Wav;

    /// One second of a tone, as a phone records its voice messages.
    const TONE: &[u8] = include_bytes!("../testdata/tone.ogg");

    /// A file that says nothing of its length and holds this many packets of 120 ms of silence.
    fn silence(packets: usize) -> Result<Vec<u8>> {
        let mut file = Vec::new();
        let mut writer = PacketWriter::new(&mut file);
        let head = b"OpusHead\x01\x01\0\0\x80\x3e\0\0\0\0\0".to_vec();
        // Six frames of 20 ms with nothing in them.
        let quiet = vec![0xfb, 0x06];
        for data in [head, b"OpusTags".to_vec()]
            .into_iter()
            .chain(std::iter::repeat_n(quiet, packets))
        {
            writer.write_packet(data, 1, PacketWriteEndInfo::NormalPacket, 0)?;
        }
        writer.write_packet(vec![0xfb, 0x06], 1, PacketWriteEndInfo::EndStream, 0)?;
        drop(writer);
        Ok(file)
    }

    #[test]
    fn a_voice_message_is_made_the_wav_that_is_heard() -> Result<()> {
        let file = recording(TONE.to_vec()).context("heard")?;
        let samples = Wav::open(&file[..])?.window()?.context("sound")?;
        // A second, give or take the last packet.
        assert!(samples.len().abs_diff(RATE as usize) <= PACKET);
        assert!(samples.iter().any(|one| one.abs() > 0.05));
        Ok(())
    }

    #[test]
    fn what_is_broken_is_not_taken() -> Result<()> {
        for file in [
            b"".to_vec(),
            b"OggS\0\x02".to_vec(),
            b"ID3 something else".to_vec(),
            TONE.get(..200).context("a piece")?.to_vec(),
        ] {
            assert_eq!(recording(file), None);
        }
        Ok(())
    }

    /// With a small limit: ten minutes take minutes to read in a program that is not optimized.
    #[test]
    fn what_is_too_long_is_not_taken() -> Result<()> {
        let file = silence(10)?;
        let samples = 11 * PACKET;

        assert!(from_opus(&file, samples).is_some());
        assert_eq!(from_opus(&file, samples - 1), None);
        Ok(())
    }
}
