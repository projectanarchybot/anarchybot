//! The codes of an authenticator app (RFC 6238), made from the key a site shows beside its square
//! code: written alone, or as the whole `otpauth://` address of that square.

use ring::hmac::{self, Algorithm};
use zeroize::Zeroizing;

use crate::vault::Secret;

/// Shorter keys could be guessed, and no site gives one.
const SHORTEST_KEY: usize = 10;
const LONGEST_KEY: usize = 128;
const LONGEST_TEXT: usize = 1_000;
const USUAL_DIGITS: u32 = 6;
const MOST_DIGITS: u32 = 8;
const USUAL_STEP: u64 = 30;
/// A longer step would have a sign-in wait longer than a tool may take.
const LONGEST_STEP: u64 = 120;
const SCHEME: &str = "otpauth://";

/// What the codes are made of.
pub(crate) struct Key {
    algorithm: Algorithm,
    digits: u32,
    /// Seconds each code lasts.
    step: u64,
    bytes: Zeroizing<Vec<u8>>,
}

impl Key {
    /// Which code holds at this time, counted from the beginning of the clock.
    pub(crate) fn step_at(&self, at_ms: i64) -> u64 {
        u64::try_from(at_ms / 1000).unwrap_or_default() / self.step
    }

    /// When the code of a step begins to hold, in milliseconds.
    pub(crate) fn begins(&self, step: u64) -> i64 {
        let seconds = step.saturating_mul(self.step);
        i64::try_from(seconds.saturating_mul(1000)).unwrap_or(i64::MAX)
    }

    /// The code of a step.
    pub(crate) fn code(&self, step: u64) -> Secret {
        let key = hmac::Key::new(self.algorithm, &self.bytes);
        let signed = hmac::sign(&key, &step.to_be_bytes());
        let signed = signed.as_ref();
        // RFC 4226: the last half byte says where the four bytes that make the number are.
        let from = usize::from(signed.last().copied().unwrap_or_default() & 0x0f);
        let number = signed
            .iter()
            .skip(from)
            .take(4)
            .fold(0_u32, |number, byte| (number << 8) | u32::from(*byte));
        let number = (number & 0x7fff_ffff) % 10_u32.pow(self.digits);
        Secret::new(format!("{number:0width$}", width = self.digits as usize))
    }
}

/// The key as a person pasted it, or `None` when it is not one.
pub(crate) fn read(text: &str) -> Option<Key> {
    let text = text.trim();
    if text.len() > LONGEST_TEXT {
        return None;
    }
    match text.split_at_checked(SCHEME.len()) {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case(SCHEME) => of_address(rest),
        _ => of_letters(text),
    }
}

/// A key written alone, which takes the usual of everything else.
fn of_letters(text: &str) -> Option<Key> {
    Some(Key {
        algorithm: hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
        digits: USUAL_DIGITS,
        step: USUAL_STEP,
        bytes: base32(text)?,
    })
}

/// What follows `otpauth://`: only codes by time, not those counted by use.
fn of_address(rest: &str) -> Option<Key> {
    let (kind, rest) = rest.split_once('/')?;
    if !kind.eq_ignore_ascii_case("totp") {
        return None;
    }
    let (_, query) = rest.split_once('?')?;
    let mut bytes = None;
    let mut algorithm = hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY;
    let mut digits = USUAL_DIGITS;
    let mut step = USUAL_STEP;
    for pair in query.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        match name.to_ascii_lowercase().as_str() {
            // Two keys say nothing of which is the one.
            "secret" if bytes.is_some() => return None,
            "secret" => bytes = Some(base32(&decoded(value)?)?),
            "algorithm" => {
                algorithm = match value.to_ascii_uppercase().as_str() {
                    "SHA1" => hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY,
                    "SHA256" => hmac::HMAC_SHA256,
                    "SHA512" => hmac::HMAC_SHA512,
                    _ => return None,
                };
            }
            "digits" => {
                digits = value.parse().ok()?;
                if !(USUAL_DIGITS..=MOST_DIGITS).contains(&digits) {
                    return None;
                }
            }
            "period" => {
                step = value.parse().ok()?;
                if !(1..=LONGEST_STEP).contains(&step) {
                    return None;
                }
            }
            _ => {}
        }
    }
    Some(Key {
        algorithm,
        digits,
        step,
        bytes: bytes?,
    })
}

/// A value of an address with its `%xx` read.
fn decoded(value: &str) -> Option<Zeroizing<String>> {
    let mut decoded = Zeroizing::new(Vec::with_capacity(value.len()));
    let mut bytes = value.bytes();
    while let Some(byte) = bytes.next() {
        if byte != b'%' {
            decoded.push(byte);
            continue;
        }
        let mut digit = || char::from(bytes.next()?).to_digit(16);
        let (high, low) = (digit()?, digit()?);
        decoded.push(u8::try_from(high * 16 + low).ok()?);
    }
    String::from_utf8(decoded.to_vec()).ok().map(Zeroizing::new)
}

/// The bytes of a key written in base 32 (RFC 4648), as sites show it: in any case, in groups, with
/// or without the padding.
fn base32(text: &str) -> Option<Zeroizing<Vec<u8>>> {
    let written = text.trim_end_matches(['=', ' ']);
    let mut bytes = Zeroizing::new(Vec::with_capacity(written.len() * 5 / 8));
    let (mut held, mut bits) = (0_u32, 0_u32);
    for letter in written.chars().filter(|one| !matches!(one, ' ' | '-')) {
        let value = match letter.to_ascii_uppercase() {
            letter @ 'A'..='Z' => u32::from(letter) - u32::from('A'),
            digit @ '2'..='7' => u32::from(digit) - u32::from('2') + 26,
            _ => return None,
        };
        held = (held << 5 | value) & 0xfff;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from(held >> bits & 0xff).ok()?);
        }
    }
    // Five bits left over are a letter that made no byte: the key was cut.
    (bits < 5 && (SHORTEST_KEY..=LONGEST_KEY).contains(&bytes.len())).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

    fn encoded(bytes: &[u8]) -> String {
        let (mut held, mut bits) = (0_u32, 0_u32);
        let mut text = String::new();
        for byte in bytes {
            held = (held << 8 | u32::from(*byte)) & 0xffff;
            bits += 8;
            while bits >= 5 {
                bits -= 5;
                text.push(char::from(LETTERS[(held >> bits & 31) as usize]));
            }
        }
        if bits > 0 {
            text.push(char::from(LETTERS[(held << (5 - bits) & 31) as usize]));
        }
        text
    }

    /// Numbers that look like chance and come the same at every run, so a failure can be seen
    /// again.
    struct Chance(u64);

    impl Chance {
        fn below(&mut self, limit: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % limit
        }

        fn pick<T: Copy>(&mut self, from: &[T]) -> T {
            from[self.below(from.len() as u64) as usize]
        }
    }

    /// The published examples of RFC 6238, of eight digits and steps of thirty seconds.
    #[test]
    fn the_codes_of_the_published_examples_are_made() -> Result<()> {
        let digits = "1234567890".repeat(7);
        for (algorithm, length, codes) in [
            (
                "SHA1",
                20,
                [
                    "94287082", "07081804", "14050471", "89005924", "69279037", "65353130",
                ],
            ),
            (
                "SHA256",
                32,
                [
                    "46119246", "68084774", "67062674", "91819424", "90698825", "77737706",
                ],
            ),
            (
                "SHA512",
                64,
                [
                    "90693936", "25091201", "99943326", "93441116", "38618901", "47863826",
                ],
            ),
        ] {
            let secret = encoded(&digits.as_bytes()[..length]);
            let address =
                format!("otpauth://totp/a?secret={secret}&algorithm={algorithm}&digits=8");
            let key = read(&address).context("not read")?;
            let times = [
                59,
                1_111_111_109,
                1_111_111_111,
                1_234_567_890,
                2_000_000_000,
                20_000_000_000_i64,
            ];
            for (seconds, code) in times.into_iter().zip(codes) {
                let made = key.code(key.step_at(seconds * 1000));
                ensure!(made.expose() == code, "{algorithm} at {seconds}: {made:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn any_key_written_in_any_way_is_read_back() -> Result<()> {
        let mut chance = Chance(0x9e37_79b9_7f4a_7c15);
        for _ in 0..2_000 {
            let length = SHORTEST_KEY as u64 + chance.below(60);
            let bytes: Vec<u8> = (0..length).map(|_| chance.below(256) as u8).collect();
            let letters = encoded(&bytes);
            // As sites show it: in groups, in small letters, with padding.
            let mut shown = String::new();
            for (at, letter) in letters.chars().enumerate() {
                if at > 0 && at % 4 == 0 {
                    shown.push_str(chance.pick(&["", " ", "-"]));
                }
                let small = chance.below(2) == 0;
                shown.push(if small {
                    letter.to_ascii_lowercase()
                } else {
                    letter
                });
            }
            shown.push_str(chance.pick(&["", "=", "=="]));
            let alone = read(&shown).with_context(|| format!("not read: {shown}"))?;
            ensure!(*alone.bytes == bytes, "{shown}");
            ensure!((alone.digits, alone.step) == (USUAL_DIGITS, USUAL_STEP));

            let digits = 6 + chance.below(3) as u32;
            let step = 1 + chance.below(LONGEST_STEP);
            let algorithm = chance.pick(&["SHA1", "sha256", "Sha512"]);
            let padding = chance.pick(&["", "%3D", "="]);
            let mut pairs = [
                format!("secret={letters}{padding}"),
                format!("digits={digits}"),
                format!("period={step}"),
                format!("algorithm={algorithm}"),
                "issuer=Loja%20Um".to_owned(),
            ];
            pairs.rotate_left(chance.below(5) as usize);
            let address = format!("OtpAuth://TOTP/Loja:ana?{}", pairs.join("&"));
            let key = read(&address).with_context(|| format!("not read: {address}"))?;
            ensure!(
                *key.bytes == bytes && key.digits == digits && key.step == step,
                "{address}"
            );
            ensure!(key.code(chance.below(u64::MAX)).expose().len() == digits as usize);
        }
        Ok(())
    }

    #[test]
    fn what_is_no_key_is_refused_and_nothing_falls() -> Result<()> {
        let good = "JBSWY3DPEHPK3PXPJBSWY3DP";
        for bad in [
            "",
            "short",
            "JBSWY3DP",
            "a password with 1 8 9 0",
            "otpauth://",
            "otpauth://totp/a",
            "otpauth://totp/a?issuer=x",
            &format!("otpauth://hotp/a?secret={good}&counter=1"),
            &format!("otpauth://totp/a?secret={good}&secret={good}"),
            &format!("otpauth://totp/a?secret={good}&digits=5"),
            &format!("otpauth://totp/a?secret={good}&digits=9"),
            &format!("otpauth://totp/a?secret={good}&period=0"),
            &format!("otpauth://totp/a?secret={good}&period=121"),
            &format!("otpauth://totp/a?secret={good}&algorithm=MD5"),
            &format!("otpauth://totp/a?secret={good}%2"),
            &"A".repeat(LONGEST_TEXT + 1),
        ] {
            ensure!(read(bad).is_none(), "{bad}");
        }
        let mut chance = Chance(0x2545_f491_4f6c_dd1d);
        let pieces = [
            "otpauth://",
            "totp",
            "hotp",
            "/",
            "?",
            "&",
            "=",
            "%",
            "%g",
            "secret",
            "digits",
            "period",
            "algorithm",
            "SHA1",
            "6",
            "99999999999999999999",
            "é",
            " ",
            "-",
            "A",
            "7",
        ];
        for _ in 0..20_000 {
            let text: String = (0..chance.below(12))
                .map(|_| chance.pick(&pieces))
                .collect();
            // Only that it ends, without falling.
            let _ = read(&text).map(|key| key.code(1));
        }
        Ok(())
    }
}
