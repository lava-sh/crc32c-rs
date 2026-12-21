// Based on:
// * https://github.com/MuntasirSZN/crc-fast-rust/tree/e3f3c613c3e158b2b82d576347ffc6e5e07ac5ba
// * https://create.stephan-brumme.com/crc32/#slicing-by-16-overview

use super::table::CRC32C_TABLE;

#[rustfmt::skip]
macro_rules! slice_by_16 {
    ($current:expr, $crc:expr) => {{
        let raw = unsafe { $current.cast::<[u32; 4]>().read_unaligned() };
        let [mut a, b, c, d] = raw.map(u32::from_le);
        a ^= $crc;

        $current = unsafe { $current.add(4) };

        let bytes = [d.to_be_bytes(), c.to_be_bytes(), b.to_be_bytes(), a.to_be_bytes()];
        let mut acc = 0_u32;
        for (i, &byte) in bytes.iter().flatten().enumerate() {
            acc ^= CRC32C_TABLE[i][byte as usize];
        }
        $crc = acc;
    }}
}

#[inline]
pub fn crc32c(crc0: u32, buf: &[u8], len: usize) -> u32 {
    const UNROLL: usize = 4;
    const BYTES_AT_ONCE: usize = 16 * UNROLL;
    const PREFETCH_AHEAD: usize = 256;

    let bytes = &buf[..len];
    let mut crc = !crc0;
    #[allow(clippy::cast_ptr_alignment)]
    let mut current = bytes.as_ptr().cast::<u32>();
    let mut length = bytes.len();

    while length >= BYTES_AT_ONCE + PREFETCH_AHEAD {
        // SAFETY: length >= 320 keeps the prefetch in bounds.
        core::hint::prefetch_read(
            unsafe { current.byte_add(PREFETCH_AHEAD) },
            core::hint::Locality::L1,
        );

        for _ in 0..UNROLL {
            slice_by_16!(current, crc);
        }

        length -= BYTES_AT_ONCE;
    }

    while length >= 16 {
        slice_by_16!(current, crc);

        length -= 16;
    }

    let mut current_char = current.cast::<u8>();

    while length != 0 {
        if length >= 8 {
            return !tail(crc, current_char, length);
        }

        let byte = unsafe { current_char.read() };
        crc = (crc >> 8) ^ CRC32C_TABLE[0][(crc as u8 ^ byte) as usize];

        current_char = unsafe { current_char.add(1) };
        length -= 1;
    }

    !crc
}

#[inline(always)]
fn tail(crc: u32, ptr: *const u8, len: usize) -> u32 {
    // SAFETY: `len >= 8`, so the 8 bytes at `ptr` are inside the buffer.
    let head = unsafe { ptr.cast::<u64>().read_unaligned() };
    let bytes = (u64::from_le(head) ^ u64::from(crc)).to_le_bytes();
    let mut crc = 0;

    for k in 0..8 {
        crc ^= CRC32C_TABLE[len - 1 - k][bytes[k] as usize];
    }

    for i in 8..len {
        // SAFETY: `i < len`, so the byte is inside the buffer.
        let byte = unsafe { ptr.add(i).read() };
        crc ^= CRC32C_TABLE[len - 1 - i][byte as usize];
    }

    crc
}
