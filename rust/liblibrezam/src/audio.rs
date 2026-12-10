use std::io::{Cursor, Write};
use std::num::NonZero;
use std::path::Path;

use songrec::core::fingerprinting::algorithm::SignatureGenerator;
use songrec::core::fingerprinting::signature_format::DecodedSignature;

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
    // SongRec builds megabyte FFT tables with `Box::new([0.0; N])`, which
    // materializes the arrays on the stack before moving them. Tokio worker
    // threads are too small for that, so the generator runs on its own stack.
    let owned_bytes = bytes.to_vec();
    let owned_path = path.map(Path::to_path_buf);
    let handle = std::thread::Builder::new()
        .name("songrec-signature".to_string())
        .stack_size(8 * 1024 * 1024)
        .spawn(move || generate_signature(&owned_bytes, owned_path.as_deref()))
        .map_err(|error| RecognitionError::new("shazam", format!("Failed to generate a Shazam signature: {error}")))?;
    match handle.join() {
        Ok(result) => result,
        Err(_) => Err(RecognitionError::new("shazam", "Failed to generate a Shazam signature")),
    }
}

fn generate_signature(bytes: &[u8], path: Option<&Path>) -> Result<DecodedSignature, RecognitionError> {
    let generated = if let Some(path) = path {
        SignatureGenerator::make_signature_from_file(path)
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
        SignatureGenerator::make_signature_from_file(file.path())
    };
    generated.map_err(|error| {
        RecognitionError::new("shazam", format!("Failed to generate a Shazam signature: {error}"))
    })
}
