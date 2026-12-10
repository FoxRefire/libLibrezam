use std::io::{Cursor, Write};
use std::num::NonZero;
use std::path::Path;

use songrec::DecodedSignature;
use songrec::SignatureGenerator;

use crate::error::RecognitionError;

pub(crate) fn js_round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

pub(crate) fn float_to_s16le(samples: &[f32]) -> Vec<u8> {
    let mut output = Vec::with_capacity(samples.len() * 2);
    for sample in samples {
        let scaled = f64::from(*sample) * 32767.0;
        let rounded = js_round(scaled).clamp(-32768, 32767) as i16;
        output.extend_from_slice(&rounded.to_le_bytes());
    }
    output
}

pub(crate) fn float32_le(samples: &[f32]) -> Vec<u8> {
    let mut output = Vec::with_capacity(samples.len() * 4);
    for sample in samples {
        output.extend_from_slice(&sample.to_le_bytes());
    }
    output
}

pub(crate) fn decode_mono(bytes: &[u8], sample_rate: u32, backend: &str) -> Result<Vec<f32>, RecognitionError> {
    let cursor = Cursor::new(bytes.to_vec());
    let decoder = rodio::Decoder::new(cursor).map_err(|error| {
        RecognitionError::new(backend, format!("Failed to decode audio: {error}"))
    })?;
    let rate = NonZero::new(sample_rate).ok_or_else(|| {
        RecognitionError::new(backend, "Failed to decode audio")
    })?;
    let source = rodio::source::UniformSourceIterator::new(decoder, rodio::nz!(1), rate);
    let mut samples = Vec::new();
    for sample in source {
        samples.push(sample);
    }
    if samples.is_empty() {
        return Err(RecognitionError::new(backend, "Failed to decode audio"));
    }
    Ok(samples)
}

pub(crate) fn shazam_signature(bytes: &[u8], path: Option<&Path>) -> Result<DecodedSignature, RecognitionError> {
    generate_signature(bytes, path)
}

fn signature_path(path: &Path) -> Result<&str, RecognitionError> {
    path.to_str().ok_or_else(|| {
        RecognitionError::new(
            "shazam",
            "Failed to generate a Shazam signature: the audio path is not UTF-8",
        )
    })
}

fn generate_signature(bytes: &[u8], path: Option<&Path>) -> Result<DecodedSignature, RecognitionError> {
    let generated = if let Some(path) = path {
        SignatureGenerator::make_signature_from_file(signature_path(path)?)
    } else {
        let mut file = match tempfile::NamedTempFile::new() {
            Ok(file) => file,
            Err(error) => {
                return Err(RecognitionError::new(
                    "shazam",
                    format!("Failed to generate a Shazam signature: {error}"),
                ))
            }
        };
        if let Err(error) = file.write_all(bytes).and_then(|_| file.flush()) {
            return Err(RecognitionError::new(
                "shazam",
                format!("Failed to generate a Shazam signature: {error}"),
            ));
        }
        SignatureGenerator::make_signature_from_file(signature_path(file.path())?)
    };
    generated.map_err(|error| {
        RecognitionError::new("shazam", format!("Failed to generate a Shazam signature: {error}"))
    })
}
