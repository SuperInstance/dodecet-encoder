//! A whole three-phase state in one dodecet: one cell of a honeycomb.
//!
//! The voltages an inverter can make fill a hexagon. A honeycomb of 3,997 cells
//! fills the same hexagon without a gap, and 3,997 fits into 12 bits. So one
//! word, three hex digits in a log, holds an arrow with its length and
//! direction. For the same 12 bits, 6 for x and 6 for y have 37% more squared
//! error: they waste words on corners that no inverter reaches.
//!
//! 99 words are left over. They stand for events, such as a fault, in the same log.
//!
//! ```
//! use dodecet_encoder::comb::Word;
//! use dodecet_encoder::phases::Phases;
//!
//! let supply = 3000;
//! let word = Word::of(Phases::new(1200, -300, -900), supply).unwrap();
//! assert_eq!(word.dodecet().to_hex_string(), "C5E");
//!
//! // Back again, to the middle of the cell.
//! let [a, b, c] = word.phases(supply).unwrap().readings();
//! assert!((a - 1200).abs() < 40 && (b + 300).abs() < 40 && (c + 900).abs() < 40);
//!
//! // An event in the same log.
//! let fault = Word::event(7).unwrap();
//! assert_eq!(fault.as_event(), Some(7));
//! assert!(fault.phases(supply).is_none());
//! ```

use crate::phases::Phases;
use crate::Dodecet;

/// Cells from the middle of the honeycomb to its edge.
pub const RADIUS: i32 = 36;

/// Cells in the honeycomb.
pub const CELLS: u16 = 3997;

/// Words left over for events.
pub const EVENTS: u16 = 4096 - CELLS;

/// One cell of the honeycomb, or an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Word(u16);

/// The number of the first cell in row `r`, -36 to 37.
const fn row_start(r: i32) -> i32 {
    let rows = r + RADIUS;
    // Rows grow from 37 to 73 cells, then shrink again.
    if r <= 0 {
        rows * (RADIUS + 1) + rows * (rows - 1) / 2
    } else {
        CELLS as i32 - row_start(1 - r)
    }
}

const fn abs(x: i32) -> i32 {
    x.abs()
}

/// `x / y` to the nearest whole number, for `y > 0`.
const fn nearest(x: i32, y: i32) -> i32 {
    (2 * x + y).div_euclid(2 * y)
}

impl Word {
    /// The cell of these phases, if a supply of `supply` counts can reach them:
    /// if the highest and the lowest are no further apart than that. One count more
    /// is let through, because whole counts cannot hit the edge exactly. `None`
    /// otherwise, or if `supply` is 0.
    ///
    /// What is added to all three alike drops out.
    pub const fn of(phases: Phases, supply: u16) -> Option<Word> {
        let [a, b, c] = phases.readings();
        let full = supply as i32;
        // The three differences add up to zero, and each is at most `supply`.
        let (p, q, r) = (a - b, b - c, c - a);
        if full == 0 || abs(p) > full + 1 || abs(q) > full + 1 || abs(r) > full + 1 {
            return None;
        }
        let (np, nq, nr) = (RADIUS * p, RADIUS * q, RADIUS * r);
        let (mut x, mut y, z) = (nearest(np, full), nearest(nq, full), nearest(nr, full));
        // Rounding may break the sum. Mend the one that was rounded furthest.
        let (ex, ey, ez) = (abs(x * full - np), abs(y * full - nq), abs(z * full - nr));
        if ex > ey && ex > ez {
            x = -y - z;
        } else if ey > ez {
            y = -x - z;
        }
        if abs(x) > RADIUS || abs(y) > RADIUS || abs(x + y) > RADIUS {
            return None;
        }
        Some(Word::cell(x, y))
    }

    const fn cell(x: i32, y: i32) -> Word {
        let first = if x < 0 { -RADIUS - x } else { -RADIUS };
        Word((row_start(x) + y - first) as u16)
    }

    /// The word of event number 0 to 98.
    pub const fn event(number: u8) -> Option<Word> {
        if number as u16 >= EVENTS {
            return None;
        }
        Some(Word(CELLS + number as u16))
    }

    /// The number of the event, if it is one.
    pub const fn as_event(self) -> Option<u8> {
        if self.0 < CELLS {
            None
        } else {
            Some((self.0 - CELLS) as u8)
        }
    }

    /// The word as a dodecet.
    pub fn dodecet(self) -> Dodecet {
        Dodecet::from_hex(self.0)
    }

    /// Every dodecet is a word.
    pub fn from_dodecet(d: Dodecet) -> Word {
        Word(d.value())
    }

    /// The middle of the cell, as phases that add up to zero, each to the nearest
    /// count. `None` for an event.
    pub const fn phases(self, supply: u16) -> Option<Phases> {
        if self.0 >= CELLS {
            return None;
        }
        let n = self.0 as i32;
        let (mut low, mut high) = (-RADIUS, RADIUS + 1);
        while high - low > 1 {
            let middle = (low + high).div_euclid(2);
            if row_start(middle) <= n {
                low = middle;
            } else {
                high = middle;
            }
        }
        let x = low;
        let first = if x < 0 { -RADIUS - x } else { -RADIUS };
        let y = n - row_start(x) + first;
        let z = -x - y;
        // a = (p - r) / 3 and b = (q - p) / 3
        let full = supply as i32;
        Some(Phases::from_two(
            nearest((x - z) * full, 3 * RADIUS),
            nearest((y - x) * full, 3 * RADIUS),
        ))
    }
}
