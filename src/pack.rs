//! Two dodecets in three bytes, in the three orders that are in use.
//!
//! ```
//! use dodecet_encoder::pack::{pack, unpack, Order};
//! use dodecet_encoder::Dodecet;
//!
//! let two = [Dodecet::from_hex(0xABC), Dodecet::from_hex(0xDEF)];
//! let mut bytes = [0; 3];
//!
//! pack(&two, Order::Big, &mut bytes).unwrap();
//! assert_eq!(bytes, [0xAB, 0xCD, 0xEF]); // reads like the hex digits
//!
//! pack(&two, Order::Little, &mut bytes).unwrap();
//! assert_eq!(bytes, [0xBC, 0xFA, 0xDE]); // the one floppy disks use (FAT12)
//!
//! pack(&two, Order::Camera, &mut bytes).unwrap();
//! assert_eq!(bytes, [0xAB, 0xDE, 0xFC]); // camera sensors (MIPI RAW12)
//!
//! let mut back = [Dodecet::from_hex(0); 2];
//! unpack(&bytes, Order::Camera, &mut back).unwrap();
//! assert_eq!(back, two);
//! ```

use crate::{Dodecet, DodecetError};

/// Who comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Order {
    /// High bits first. A hex dump reads like the numbers.
    Big,
    /// Low bits first, as in FAT12.
    Little,
    /// Both high bytes, then both low halves, as in MIPI RAW12.
    Camera,
}

/// The number of bytes for `count` dodecets. An odd one takes two bytes.
pub const fn bytes_for(count: usize) -> usize {
    count / 2 * 3 + count % 2 * 2
}

/// The number of dodecets in `bytes` bytes, or `None` if no number of dodecets
/// takes that many.
pub const fn dodecets_in(bytes: usize) -> Option<usize> {
    match bytes % 3 {
        0 => Some(bytes / 3 * 2),
        2 => Some(bytes / 3 * 2 + 1),
        _ => None,
    }
}

const fn split(a: u16, b: u16, order: Order) -> [u8; 3] {
    match order {
        Order::Big => [(a >> 4) as u8, (a << 4) as u8 | (b >> 8) as u8, b as u8],
        Order::Little => [a as u8, (a >> 8) as u8 | (b << 4) as u8, (b >> 4) as u8],
        Order::Camera => [
            (a >> 4) as u8,
            (b >> 4) as u8,
            (b << 4) as u8 | (a & 15) as u8,
        ],
    }
}

const fn join(t: [u8; 3], order: Order) -> [u16; 2] {
    let (x, y, z) = (t[0] as u16, t[1] as u16, t[2] as u16);
    match order {
        Order::Big => [x << 4 | y >> 4, (y & 15) << 8 | z],
        Order::Little => [x | (y & 15) << 8, y >> 4 | z << 4],
        Order::Camera => [x << 4 | z & 15, y << 4 | z >> 4],
    }
}

/// Packs `from` into `to`, which must be exactly [`bytes_for`] long.
///
/// An odd last one is packed as if a zero came after it, without the third byte.
/// `Order::Camera` has its low half in that byte, so it takes only even numbers.
pub fn pack(from: &[Dodecet], order: Order, to: &mut [u8]) -> Result<(), DodecetError> {
    if to.len() != bytes_for(from.len()) || (order == Order::Camera && from.len() % 2 == 1) {
        return Err(DodecetError::InvalidLength);
    }
    for (two, three) in from.chunks(2).zip(to.chunks_mut(3)) {
        let b = two.get(1).map_or(0, |d| d.value());
        let bytes = split(two[0].value(), b, order);
        three.copy_from_slice(&bytes[..three.len()]);
    }
    Ok(())
}

/// Unpacks `from` into `to`. The lengths must fit as in [`pack`]. Bits left over
/// after an odd last one must be zero.
pub fn unpack(from: &[u8], order: Order, to: &mut [Dodecet]) -> Result<(), DodecetError> {
    if from.len() != bytes_for(to.len()) || (order == Order::Camera && to.len() % 2 == 1) {
        return Err(DodecetError::InvalidLength);
    }
    for (three, two) in from.chunks(3).zip(to.chunks_mut(2)) {
        let mut bytes = [0; 3];
        bytes[..three.len()].copy_from_slice(three);
        let values = join(bytes, order);
        if two.len() == 1 && values[1] != 0 {
            return Err(DodecetError::Overflow);
        }
        for (d, v) in two.iter_mut().zip(values) {
            *d = Dodecet::from_hex(v);
        }
    }
    Ok(())
}
