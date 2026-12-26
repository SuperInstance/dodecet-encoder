//! Three phases, in whole numbers: motor currents, or three Hall sensors around
//! a magnet.
//!
//! Three signals a third of a turn apart are one arrow in a plane. The usual way
//! measures two and takes the third for granted. This uses all three, so
//! whatever is added to all of them alike (a drifting supply, a stray field, a
//! wrong zero) drops out completely.
//!
//! ```
//! use dodecet_encoder::phases::Phases;
//! use dodecet_encoder::turn::Turn;
//!
//! // Three 12-bit readings. The same 300 too much on all of them changes nothing.
//! let clean = Phases::new(2048 + 500, 2048 - 250, 2048 - 250);
//! let shifted = Phases::new(2348 + 500, 2348 - 250, 2348 - 250);
//! assert_eq!(clean.seen_from(Turn::new(700)), shifted.seen_from(Turn::new(700)));
//!
//! // The arrow points along the first phase, and is 500 long.
//! assert_eq!(clean.angle(), Some(Turn::new(0)));
//! assert!(!clean.longer_than(500));
//! assert!(clean.longer_than(499));
//! ```

use crate::sine::{sine, ONE};
use crate::turn::Turn;

/// How finely [`Rotating`] counts: this many parts to one count of the input.
pub const PARTS: i32 = 3 * ONE / 2;

/// The largest reading taken: 16 bits are enough for any converter, and leave
/// room for all sums in 64 bits.
pub const MAX_READING: i32 = i16::MAX as i32;

/// Three readings, one for each phase. The second is a third of a turn after the
/// first, the third two thirds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Phases {
    a: i32,
    b: i32,
    c: i32,
}

/// An arrow seen by someone who turns with the rotor: `d` along the magnet, `q`
/// across it, where the torque is. In [`PARTS`] of a count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rotating {
    /// Along the rotor.
    pub d: i32,
    /// A quarter of a turn ahead of the rotor.
    pub q: i32,
}

/// One of the six equal wedges around the circle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Order {
    /// The phase that is highest: 0, 1 or 2.
    pub highest: u8,
    /// The phase that is lowest.
    pub lowest: u8,
}

/// When to switch the three half bridges on, in timer ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Switching {
    /// On-time of each phase, 0 to the period.
    pub on: [u16; 3],
    /// The supply was too low for what was asked. The direction is kept, the
    /// length is not. Stop your integrators when you see this.
    pub limited: bool,
}

const fn within(x: i32) -> i32 {
    if x > MAX_READING {
        MAX_READING
    } else if x < -MAX_READING {
        -MAX_READING
    } else {
        x
    }
}

/// Keeps `d` and `q` within what [`Rotating::from_counts`] can make, so that the
/// sums fit into 64 bits.
const fn most(x: i32) -> i32 {
    if x > MAX_READING * PARTS {
        MAX_READING * PARTS
    } else if x < -MAX_READING * PARTS {
        -MAX_READING * PARTS
    } else {
        x
    }
}

/// `x / y` to the nearest whole number, for `y > 0`. Halves go up.
const fn nearest(x: i64, y: i64) -> i64 {
    (2 * x + y).div_euclid(2 * y)
}

impl Phases {
    /// Three readings, with or without their zero taken off. Readings beyond
    /// [`MAX_READING`] count as that.
    pub const fn new(a: i32, b: i32, c: i32) -> Self {
        Phases {
            a: within(a),
            b: within(b),
            c: within(c),
        }
    }

    /// For boards that measure only two phases: the third is what makes the sum
    /// zero. The zeros of both must be taken off first, and an error in them does
    /// not drop out.
    pub const fn from_two(a: i32, b: i32) -> Self {
        Phases::new(a, b, -a - b)
    }

    /// The three readings.
    pub const fn readings(self) -> [i32; 3] {
        [self.a, self.b, self.c]
    }

    /// 9/2 of the square of the arrow's length: a whole number, so that comparing
    /// it needs no root and no rounding.
    const fn square(self) -> i64 {
        let (p, q, r) = (
            (self.a - self.b) as i64,
            (self.b - self.c) as i64,
            (self.c - self.a) as i64,
        );
        p * p + q * q + r * r
    }

    /// Whether the arrow is longer than `limit` counts. Exact, for an
    /// overcurrent trip that has no rounding to argue about.
    pub const fn longer_than(self, limit: u16) -> bool {
        2 * self.square() > 9 * limit as i64 * limit as i64
    }

    /// The length in counts, rounded down.
    pub const fn length(self) -> u32 {
        (2 * self.square() / 9).isqrt() as u32
    }

    /// Which phase is highest and which lowest. That is the wedge of the hexagon
    /// the arrow lies in. `None` if the arrow is on the border of two wedges, or
    /// has no length.
    pub const fn order(self) -> Option<Order> {
        let v = [self.a, self.b, self.c];
        if v[0] == v[1] || v[1] == v[2] || v[2] == v[0] {
            return None;
        }
        let highest = if v[0] > v[1] && v[0] > v[2] {
            0
        } else if v[1] > v[2] {
            1
        } else {
            2
        };
        let lowest = if v[0] < v[1] && v[0] < v[2] {
            0
        } else if v[1] < v[2] {
            1
        } else {
            2
        };
        Some(Order { highest, lowest })
    }

    /// The arrow as seen from a rotor at electrical angle `rotor`. Known as the
    /// Clarke and Park transforms, in one step.
    pub const fn seen_from(self, rotor: Turn) -> Rotating {
        let u = rotor.steps() as u32 * 3;
        // The weights add up to exactly zero, so only differences count.
        let (p, q) = ((self.a - self.c) as i64, (self.b - self.c) as i64);
        let d = p * sine(u + 3072) as i64 + q * sine(u + 3072 + 8192) as i64;
        let s = p * sine(u) as i64 + q * sine(u + 8192) as i64;
        Rotating {
            d: d as i32,
            q: -s as i32,
        }
    }

    /// Where the arrow points, to the nearest step. `None` if it has no length.
    ///
    /// With three Hall sensors around a magnet this is the angle of the magnet.
    /// Within 0.6 of a step for exact signals. An error of `e` counts in one
    /// reading turns an arrow of length `r` by up to about `435 * e / r` steps.
    pub const fn angle(self) -> Option<Turn> {
        if self.square() == 0 {
            return None;
        }
        // The arrow is ahead of `at`, by less than half a turn.
        let first = self.seen_from(Turn::new(0));
        let mut at = if first.q < 0 || (first.q == 0 && first.d < 0) {
            2048
        } else {
            0
        };
        let mut step = 1024;
        while step > 0 {
            if self.seen_from(Turn::new(at + step)).q >= 0 {
                at += step;
            }
            step /= 2;
        }
        let here = self.seen_from(Turn::new(at)).q.unsigned_abs();
        let next = self.seen_from(Turn::new(at + 1)).q.unsigned_abs();
        Some(Turn::new(if next < here { at + 1 } else { at }))
    }
}

impl Rotating {
    /// `d` and `q` in whole counts of the input. Counts beyond 32,767 count as that.
    pub const fn from_counts(d: i32, q: i32) -> Self {
        Rotating {
            d: within(d) * PARTS,
            q: within(q) * PARTS,
        }
    }

    /// `d` and `q` to the nearest count.
    pub const fn counts(self) -> (i32, i32) {
        (
            nearest(self.d as i64, PARTS as i64) as i32,
            nearest(self.q as i64, PARTS as i64) as i32,
        )
    }

    /// The three phases of this arrow, `ONE * PARTS` parts to a count. They add
    /// up to exactly zero.
    const fn spread(self, rotor: Turn) -> [i64; 3] {
        let u = rotor.steps() as u32 * 3;
        let (d, q) = (most(self.d) as i64, most(self.q) as i64);
        let mut out = [0; 3];
        let mut j = 0;
        while j < 3 {
            let v = u + [0, 8192, 4096][j];
            out[j] = d * sine(v + 3072) as i64 - q * sine(v) as i64;
            j += 1;
        }
        out
    }

    /// Back to three phases, for a rotor at electrical angle `rotor`. They add up
    /// to exactly zero; each is within one count.
    pub const fn phases(self, rotor: Turn) -> Phases {
        let v = self.spread(rotor);
        let one = ONE as i64 * PARTS as i64;
        Phases::from_two(nearest(v[0], one) as i32, nearest(v[1], one) as i32)
    }

    /// The switching times that make this voltage from a supply of `supply`
    /// counts, with a timer of `period` ticks. Known as space vector modulation:
    /// it reaches 15% further than plain sines.
    ///
    /// `None` if `supply` is 0.
    pub const fn switching(self, rotor: Turn, supply: u16, period: u16) -> Option<Switching> {
        if supply == 0 {
            return None;
        }
        let v = self.spread(rotor);
        let (mut high, mut low, mut j) = (v[0], v[0], 1);
        while j < 3 {
            if v[j] > high {
                high = v[j];
            }
            if v[j] < low {
                low = v[j];
            }
            j += 1;
        }
        // The supply reaches exactly the arrows whose highest and lowest phase
        // are no further apart than itself. That is a hexagon.
        let span = high - low;
        let reach = supply as i64 * ONE as i64 * PARTS as i64;
        let limited = span > reach;
        let whole = if limited { span } else { reach };
        let mut on = [0; 3];
        let mut j = 0;
        while j < 3 {
            // (v - middle) / whole + 1/2, in ticks
            let top = 2 * v[j] - high - low + whole;
            on[j] = ((top * period as i64 + whole) / (2 * whole)) as u16;
            j += 1;
        }
        Some(Switching { on, limited })
    }
}
