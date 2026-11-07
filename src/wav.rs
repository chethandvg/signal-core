// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! 16-bit PCM WAV files, written with deterministic TPDF dither and read back.

use crate::noise::tpdf_stream;
use crate::{Result, SignalError, all_finite, frames, rate, require};

const PCM: u16 = 1;
const EXTENSIBLE: u16 = 0xFFFE;
/// Full scale: a sample of 1.0 is written as 32767, as in `lifesound.write_wav`.
const FULL_SCALE: f64 = 32767.0;
/// One quantisation step of dither, in sample units (`lifesound.py` divides by 32768).
const DITHER_STEP: f64 = 32768.0;

/// A decoded WAV file.
#[derive(Debug, Clone, PartialEq)]
pub struct Wav {
    /// The samples, interleaved by frame, scaled so that 32767 reads as 1.0.
    pub samples: Vec<f64>,
    /// Channels per frame.
    pub channels: usize,
    /// Frames per second.
    pub sample_rate: u32,
}

fn invalid(name: &'static str, value: f64, requirement: &'static str) -> SignalError {
    SignalError {
        name,
        value,
        requirement,
    }
}

/// A 16-bit PCM WAV file holding `x` (`channels` interleaved channels at `sr`),
/// laid out as `lifesound.write_wav` writes it with Python's `wave` module: the
/// standard 44-byte header, then each sample as
/// `clip(round((x + d / 32768) · 32767), −32768, 32767)`, rounding halves to
/// even, where `d` is [`tpdf_noise`](crate::tpdf_noise)`(x.len(), seed)`. The
/// dither comes from SplitMix64, not numpy's PCG64, so the bytes equal those of
/// `lifesound.write_wav` with its generator swapped, not those of files it wrote.
/// Samples must be finite; values beyond ±1 are clipped.
pub fn write_wav(x: &[f64], channels: usize, sr: u32, seed: u64) -> Result<Vec<u8>> {
    frames("x", x, channels)?;
    rate(sr)?;
    require(
        channels <= usize::from(u16::MAX / 2),
        "channels",
        channels as f64,
        "at most 32767, so that a frame's size fits in a WAV header",
    )?;
    let byte_rate = u32::try_from(u64::from(sr) * 2 * channels as u64).map_err(|_| {
        invalid(
            "sr",
            f64::from(sr),
            "low enough that sr · channels · 2 fits in 32 bits",
        )
    })?;
    let data_len = u32::try_from(2 * x.len())
        .ok()
        .filter(|&n| n <= u32::MAX - 36)
        .ok_or_else(|| {
            invalid(
                "x",
                x.len() as f64,
                "short enough for a WAV file (under 4 GiB)",
            )
        })?;
    all_finite("x", x)?;

    let mut out = Vec::with_capacity(44 + 2 * x.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&PCM.to_le_bytes());
    out.extend_from_slice(&(channels as u16).to_le_bytes());
    out.extend_from_slice(&sr.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&(2 * channels as u16).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for (v, d) in x.iter().zip(tpdf_stream(x.len(), seed)) {
        let pcm = ((v + d / DITHER_STEP) * FULL_SCALE)
            .round_ties_even()
            .clamp(-32768.0, 32767.0);
        out.extend_from_slice(&(pcm as i16).to_le_bytes());
    }
    Ok(out)
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}

fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}

/// Reads a 16-bit PCM WAV file (plain or `WAVE_FORMAT_EXTENSIBLE`), skipping
/// any chunks other than `fmt ` and `data`. Samples are divided by 32767, the
/// inverse of [`write_wav`], so −32768 reads as slightly below −1.
pub fn read_wav(bytes: &[u8]) -> Result<Wav> {
    let size = bytes.len() as f64;
    require(
        bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WAVE",
        "bytes",
        size,
        "a RIFF WAVE file (at least 12 bytes, starting RIFF....WAVE)",
    )?;
    let (mut fmt, mut data) = (None, None);
    let mut pos = 12;
    while bytes.len() - pos >= 8 {
        let len = u32_at(bytes, pos + 4) as usize;
        let body = bytes
            .get(pos + 8..)
            .and_then(|rest| rest.get(..len))
            .ok_or_else(|| invalid("chunk size", len as f64, "within the file"))?;
        match &bytes[pos..pos + 4] {
            b"fmt " => fmt = Some(body),
            b"data" => data = Some(body),
            _ => {}
        }
        pos += 8 + len + (len & 1);
        if pos > bytes.len() {
            break; // a missing pad byte after the last chunk
        }
    }
    let fmt = fmt
        .filter(|f| f.len() >= 16)
        .ok_or_else(|| invalid("bytes", size, "a WAV file with a 16-byte fmt chunk"))?;
    let tag = match u16_at(fmt, 0) {
        EXTENSIBLE if fmt.len() >= 26 => u16_at(fmt, 24), // the sub-format GUID starts with the tag
        tag => tag,
    };
    require(tag == PCM, "format", f64::from(tag), "1 (integer PCM)")?;
    let bits = u16_at(fmt, 14);
    require(bits == 16, "bits_per_sample", f64::from(bits), "16")?;
    let channels = usize::from(u16_at(fmt, 2));
    require(channels > 0, "channels", 0.0, "at least 1")?;
    let sample_rate = u32_at(fmt, 4);
    rate(sample_rate)?;
    let data = data.ok_or_else(|| invalid("bytes", size, "a WAV file with a data chunk"))?;
    require(
        data.len() % (2 * channels) == 0,
        "data size",
        data.len() as f64,
        "a whole number of frames",
    )?;
    let samples = data
        .chunks_exact(2)
        .map(|b| f64::from(i16::from_le_bytes([b[0], b[1]])) / FULL_SCALE)
        .collect();
    Ok(Wav {
        samples,
        channels,
        sample_rate,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn header_is_the_standard_44_bytes() {
        let wav = write_wav(&[0.0, 0.5, -0.5, 1.0], 2, 8000, 3).unwrap();
        assert_eq!(wav.len(), 52);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(u32_at(&wav, 4), 44);
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(
            (u16_at(&wav, 22), u32_at(&wav, 24), u32_at(&wav, 28)),
            (2, 8000, 32000)
        );
        assert_eq!(
            (u16_at(&wav, 32), u16_at(&wav, 34), u32_at(&wav, 40)),
            (4, 16, 8)
        );
    }

    #[test]
    fn reads_extensible_and_skips_other_chunks() {
        let plain = write_wav(&[0.25, -0.75], 1, 22050, 1).unwrap();
        let mut ext = plain[..12].to_vec();
        ext.extend_from_slice(b"LIST\x03\x00\x00\x00abc\x00"); // odd chunk with its pad byte
        ext.extend_from_slice(b"fmt \x28\x00\x00\x00");
        ext.extend_from_slice(&EXTENSIBLE.to_le_bytes());
        ext.extend_from_slice(&plain[22..36]);
        ext.extend_from_slice(&[22, 0, 16, 0, 4, 0, 0, 0, 1, 0]); // cbSize, valid bits, mask, tag
        ext.extend_from_slice(&[0; 14]);
        ext.extend_from_slice(&plain[36..]);
        assert_eq!(read_wav(&ext).unwrap(), read_wav(&plain).unwrap());
    }

    #[test]
    fn rejects_what_it_cannot_read() {
        assert_eq!(read_wav(b"RIFF").unwrap_err().name(), "bytes");
        let mut wav = write_wav(&[0.0; 4], 1, 8000, 0).unwrap();
        wav[34] = 24;
        assert_eq!(read_wav(&wav).unwrap_err().name(), "bits_per_sample");
        wav[34] = 16;
        wav[20] = 3; // IEEE float
        assert_eq!(read_wav(&wav).unwrap_err().name(), "format");
        assert_eq!(read_wav(&wav[..47]).unwrap_err().name(), "chunk size");
        assert_eq!(write_wav(&[f64::NAN], 1, 8000, 0).unwrap_err().name(), "x");
    }
}
