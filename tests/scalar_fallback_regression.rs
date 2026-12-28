//! Portable scalar fallback regression tests for `kuku-gfx` (`BUG-CR-15`).
//!
//! Ensures lossless tile encoding/decoding and dirty-diff detection roundtrip bit-exact across
//! solid, bi-level, palette, and high-entropy tiles without requiring AVX2/AVX-512 instructions.

use kuku_gfx::{
    PixelFormat, SampleMode, TileDecoder, TileEncoder, TileMut, TileView, has_tile_changed,
};

fn assert_roundtrip(width: usize, height: usize, rgba: &[u8]) {
    let mut enc = TileEncoder::new();
    let mut dec = TileDecoder::new();
    let mut wire = Vec::new();
    let view = TileView {
        data: rgba,
        width,
        height,
        stride: width * 4,
        format: PixelFormat::Rgba8,
    };
    enc.encode(&view, &mut wire).expect("encode");

    let mut out = vec![0u8; width * height * 4];
    let info = dec
        .decode(
            &wire,
            &mut TileMut {
                data: &mut out,
                stride: width * 4,
                format: PixelFormat::Rgba8,
            },
        )
        .expect("decode");
    assert_eq!(info.width, width);
    assert_eq!(info.height, height);
    assert_eq!(out, rgba, "decoded pixels must be bit-exact lossless");
}

#[test]
fn bug_cr_15_portable_tile_codec_roundtrips_all_entropy_patterns() {
    let w = 64;
    let h = 64;

    // 1. Solid tile
    let solid: Vec<u8> = [0x12u8, 0x34, 0x56, 0xFF].repeat(w * h);
    assert_roundtrip(w, h, &solid);

    // 2. Bi-level text-like tile
    let mut bilevel = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let fg = ((x ^ y) & 3) == 0;
            let px = if fg { [0x11, 0x11, 0x11, 0xFF] } else { [0xF8, 0xF8, 0xF8, 0xFF] };
            bilevel[(y * w + x) * 4..(y * w + x + 1) * 4].copy_from_slice(&px);
        }
    }
    assert_roundtrip(w, h, &bilevel);

    // 3. Multi-color gradient / high-entropy tile (exercises QoiLz4 / Raw paths)
    let mut noisy = vec![0u8; w * h * 4];
    let mut state = 0x9E37_79B9u32;
    for chunk in noisy.as_chunks_mut::<4>().0 {
        state = state.wrapping_mul(1664525).wrapping_add(1013904223);
        chunk[0] = (state >> 24) as u8;
        chunk[1] = (state >> 16) as u8;
        chunk[2] = (state >> 8) as u8;
        chunk[3] = 0xFF;
    }
    assert_roundtrip(w, h, &noisy);

    // 4. Dirty tile comparison works cleanly without SIMD illegal instructions
    let v_solid = TileView {
        data: &solid,
        width: w,
        height: h,
        stride: w * 4,
        format: PixelFormat::Rgba8,
    };
    let v_bilevel = TileView {
        data: &bilevel,
        width: w,
        height: h,
        stride: w * 4,
        format: PixelFormat::Rgba8,
    };
    assert!(!has_tile_changed(&v_solid, &v_solid, SampleMode::Exact));
    assert!(has_tile_changed(&v_solid, &v_bilevel, SampleMode::Exact));
}
