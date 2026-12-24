// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 Waseem Anjum
//! Pictures and sound: sizes, conversion and the waveform.
use crate::error::{AppError, Result};
use image::{ImageDecoder, ImageEncoder, ImageReader};
use std::fs::File;
use std::path::Path;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, TrackType, probe::Hint};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

pub const IMAGES: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];
pub const AUDIO: [&str; 8] = ["mp3", "m4a", "wav", "ogg", "oga", "opus", "flac", "aac"];
pub const VIDEO: [&str; 6] = ["mp4", "m4v", "webm", "mov", "mkv", "ogv"];

fn bad(e: impl std::fmt::Display) -> AppError {
    AppError::format("This picture could not be read.").hint("Open it in Photos or Paint and save it as PNG or JPEG.").detail(e)
}

/// Width and height the way the picture is shown, with camera rotation applied.
pub fn image_size(path: &Path) -> Result<(i64, i64)> {
    use image::metadata::Orientation::*;
    let mut d = ImageReader::open(path)?.with_guessed_format()?.into_decoder().map_err(bad)?;
    let (w, h) = d.dimensions();
    let turned = matches!(d.orientation(), Ok(Rotate90 | Rotate270 | Rotate90FlipH | Rotate270FlipH));
    Ok(if turned { (h.into(), w.into()) } else { (w.into(), h.into()) })
}

pub fn to_png(path: &Path) -> Result<Vec<u8>> {
    let mut d = ImageReader::open(path)?.with_guessed_format()?.into_decoder().map_err(bad)?;
    let turn = d.orientation().map_err(bad)?;
    let mut img = image::DynamicImage::from_decoder(d).map_err(bad)?;
    img.apply_orientation(turn);
    let img = img.to_rgba8();
    png(img.width(), img.height(), img.as_raw())
}

pub fn png(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let mut out = Vec::with_capacity(rgba.len() / 6);
    PngEncoder::new_with_quality(&mut out, CompressionType::Fast, FilterType::Sub).write_image(rgba, w, h, image::ExtendedColorType::Rgba8).map_err(bad)?;
    Ok(out)
}

pub struct Wave {
    pub ms: i64,
    /// Loudest sample of each slice, 0 to 255.
    pub peaks: Vec<u8>,
}

/// Slices of 50 ms, joined later when there are too many to draw.
const SLICE: f64 = 0.05;
const MOST: usize = 4000;

/// Decodes the sound once. `keep_going` is asked now and then. `None` when this kind of
/// sound cannot be decoded here, which does not stop it from playing.
pub fn wave(path: &Path, keep_going: impl Fn() -> bool) -> Result<Option<Wave>> {
    let mut hint = Hint::new();
    if let Some(e) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(e);
    }
    let stream = MediaSourceStream::new(Box::new(File::open(path)?), Default::default());
    let Ok(mut format) = symphonia::default::get_probe().probe(&hint, stream, FormatOptions::default(), MetadataOptions::default()) else {
        return Ok(None);
    };
    let Some(track) = format.default_track(TrackType::Audio) else { return Ok(None) };
    let id = track.id;
    let Some(params) = track.codec_params.as_ref().and_then(|p| p.audio()) else { return Ok(None) };
    let Ok(mut decoder) = symphonia::default::get_codecs().make_audio_decoder(params, &AudioDecoderOptions::default()) else {
        return Ok(None);
    };
    let mut buf: Vec<f32> = vec![];
    let mut peaks: Vec<f32> = vec![];
    let (mut frames, mut rate, mut n) = (0u64, 0u32, 0u32);
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != id {
            continue;
        }
        n += 1;
        if n % 200 == 0 && !keep_going() {
            return Err(AppError::cancelled());
        }
        match decoder.decode(&packet) {
            Ok(a) => {
                rate = a.spec().rate();
                let channels = a.spec().channels().count().max(1);
                buf.resize(a.samples_interleaved(), 0.0);
                a.copy_to_slice_interleaved(&mut buf);
                let per = (f64::from(rate) * SLICE).max(1.0);
                for f in buf.chunks_exact(channels) {
                    let i = (frames as f64 / per) as usize;
                    if peaks.len() <= i {
                        peaks.resize(i + 1, 0.0);
                    }
                    let v = f.iter().fold(0.0f32, |m, s| m.max(s.abs()));
                    peaks[i] = peaks[i].max(v);
                    frames += 1;
                }
            }
            Err(Error::DecodeError(_)) => {}
            Err(_) => break,
        }
    }
    if rate == 0 || frames == 0 {
        return Ok(None);
    }
    let group = peaks.len().div_ceil(MOST).max(1);
    let joined: Vec<f32> = peaks.chunks(group).map(|c| c.iter().copied().fold(0.0, f32::max)).collect();
    let top = joined.iter().copied().fold(0.01f32, f32::max);
    Ok(Some(Wave { ms: (frames as f64 * 1000.0 / f64::from(rate)).round() as i64, peaks: joined.iter().map(|p| (p / top * 255.0) as u8).collect() }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wave_measures_length_and_loudness() {
        let dir = std::env::temp_dir().join(format!("themeloom-wave-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("a.wav");
        // One second of silence, then one second of tone, 8 kHz mono 16 bit.
        let mut data: Vec<u8> = vec![];
        for i in 0..16000 {
            let v = if i < 8000 { 0.0 } else { (i as f32 * 0.3).sin() * 12000.0 };
            data.extend((v as i16).to_le_bytes());
        }
        let mut b = b"RIFF".to_vec();
        b.extend((36 + data.len() as u32).to_le_bytes());
        b.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data");
        b.extend((data.len() as u32).to_le_bytes());
        b.extend(data);
        std::fs::write(&p, b).unwrap();
        let w = wave(&p, || true).unwrap().unwrap();
        assert!((w.ms - 2000).abs() < 5);
        assert!(w.peaks[..19].iter().all(|p| *p == 0) && w.peaks[21..].iter().all(|p| *p > 200));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
