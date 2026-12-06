//! Envelope checks shared by every bundle kind, and the measurement behind the size limits.

use super::{Envelope, Frame, HEADER_LEN};
use crate::AppError;
use crate::lang_pack::PackStringId;

const MAGIC: &[u8; 8] = b"EU5TST\0\x01";

const fn envelope(frame: Frame) -> Envelope {
    Envelope {
        magic: MAGIC,
        name: "test bundle",
        max_compressed: 4096,
        max_expanded: 1024,
        frame,
    }
}

/// Compresses a hand-built envelope at level 1.
fn frame(magic: &[u8], declared: u64, payload: &[u8]) -> Vec<u8> {
    let mut expanded = magic.to_vec();
    expanded.extend_from_slice(&declared.to_le_bytes());
    expanded.extend_from_slice(payload);
    zstd::bulk::compress(&expanded, 1).unwrap_or_default()
}

fn decode(bytes: &[u8]) -> Result<Vec<u32>, AppError> {
    envelope(Frame::Sized).decode(bytes)
}

#[test]
fn both_framings_round_trip() -> Result<(), AppError> {
    let value: Vec<u32> = (0..200).collect();
    for framing in [Frame::Streamed, Frame::Sized] {
        let envelope = envelope(framing);
        let encoded = envelope.encode(&value)?;
        assert_eq!(encoded, envelope.encode(&value)?);
        assert_eq!(envelope.decode::<Vec<u32>>(&encoded)?, value);
    }
    Ok(())
}

#[test]
fn malformed_envelopes_fail_by_family() {
    assert!(matches!(
        decode(b"not a zstd frame"),
        Err(AppError::Compression(_))
    ));
    assert!(decode(&[]).is_err());
    let wrong_magic = frame(b"EU5IDX\0\x01", 3, &[1, 2, 3]);
    assert!(matches!(
        decode(&wrong_magic),
        Err(AppError::InvalidData(_))
    ));
    let mut short = MAGIC.to_vec();
    short.extend_from_slice(&[3, 0]);
    let truncated_header = zstd::bulk::compress(&short, 1).unwrap_or_default();
    assert!(matches!(
        decode(&truncated_header),
        Err(AppError::InvalidData(_))
    ));
    for declared in [2, 4] {
        let wrong_length = frame(MAGIC, declared, &[1, 2, 3]);
        assert!(matches!(
            decode(&wrong_length),
            Err(AppError::InvalidData(_))
        ));
    }
    let garbage = frame(MAGIC, 3, &[1, 2, 3]);
    assert!(matches!(decode(&garbage), Err(AppError::Encoding(_))));
}

#[test]
fn limits_apply_before_the_payload_is_read() -> Result<(), AppError> {
    let spec = envelope(Frame::Sized);
    let oversized = vec![0_u8; 4097];
    assert!(matches!(decode(&oversized), Err(AppError::InvalidData(_))));
    // The header alone decides: the declared length is over the limit although the frame
    // holds no payload at all.
    let limit = spec.max_expanded - HEADER_LEN as u64;
    assert!(matches!(
        decode(&frame(MAGIC, limit + 1, &[])),
        Err(AppError::InvalidData(_))
    ));
    // A stream longer than its declared length is abandoned one byte past it.
    let long = frame(MAGIC, 8, &[0_u8; 500]);
    assert!(matches!(decode(&long), Err(AppError::InvalidData(_))));
    // A one-shot frame records its content size, so one larger than the envelope limit is
    // refused by the decoder before it produces any output.
    let wide = frame(MAGIC, 8, &[0_u8; 4000]);
    assert!(matches!(decode(&wide), Err(AppError::Compression(_))));
    let too_large: Vec<u32> = (0..10_000).collect();
    assert!(matches!(
        spec.encode(&too_large),
        Err(AppError::InvalidData(_))
    ));
    Ok(())
}

#[test]
fn a_one_shot_frame_decodes_up_to_a_limit_between_powers_of_two() -> Result<(), AppError> {
    // 48 KiB, like the index's 48 MiB. A one-shot frame's window is its content size, and the
    // native decoder takes its window limit as a power of two, so a limit rounded down to
    // 32 KiB would refuse this 40 KB frame although the envelope allows it.
    let spec = Envelope {
        max_compressed: 48 * 1024,
        max_expanded: 48 * 1024,
        ..envelope(Frame::Sized)
    };
    let value: Vec<u8> = (0..10_000_u32)
        .flat_map(|index| index.wrapping_mul(2_654_435_761).to_le_bytes())
        .collect();
    let encoded = spec.encode(&value)?;
    assert_eq!(spec.decode::<Vec<u8>>(&encoded)?, value);
    Ok(())
}

#[test]
#[ignore = "prints how many bytes bitcode decoding allocates per payload byte"]
fn measures_decoded_bytes_per_payload_byte() {
    const COUNT: usize = 1_000_000;
    let cases: [(&str, usize, usize); 3] = [
        (
            "Vec<Option<PackStringId>> of None",
            bitcode::encode(&vec![None::<PackStringId>; COUNT]).len(),
            COUNT * size_of::<Option<PackStringId>>(),
        ),
        (
            "Vec<u32> of zero",
            bitcode::encode(&vec![0_u32; COUNT]).len(),
            COUNT * size_of::<u32>(),
        ),
        (
            "Vec<String> of empty strings",
            bitcode::encode(&vec![String::new(); COUNT]).len(),
            COUNT * size_of::<String>(),
        ),
    ];
    for (name, encoded, decoded) in cases {
        eprintln!(
            "{name}: {encoded} payload bytes decode to {decoded} bytes, {:.1} per payload byte",
            decoded as f64 / encoded as f64
        );
        assert!(encoded > 0);
    }
}
