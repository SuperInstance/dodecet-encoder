//! One full turn in 4096 steps: the word a 12-bit angle sensor sends.
//!
//! ```
//! use dodecet_encoder::turn::{Tracker, Turn};
//!
//! let a = Turn::new(4090);
//! let b = Turn::new(6);
//! assert_eq!(a.to(b), Some(12)); // the short way, across the seam
//!
//! // Half a turn between two readings: forward or backward? Nobody can know.
//! assert_eq!(Turn::new(0).to(Turn::new(2048)), None);
//!
//! // Count whole turns.
//! let mut shaft = Tracker::new(Turn::new(4000));
//! for reading in [100, 1500, 3000, 200] {
//!     shaft.read(Turn::new(reading)).unwrap();
//! }
//! assert_eq!(shaft.position(), 2 * 4096 + 200);
//! ```

use crate::sine::sine;

/// Steps in a full turn.
pub const TURN: u16 = 4096;

/// An angle: 0 to 4095 steps of 360/4096 degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Turn(u16);

impl Turn {
    /// The angle of `steps`. Whole turns are dropped.
    pub const fn new(steps: u16) -> Self {
        Turn(steps % TURN)
    }

    /// The angle of any number of steps, also negative.
    pub const fn wrap(steps: i64) -> Self {
        Turn(steps.rem_euclid(TURN as i64) as u16)
    }

    /// 0 to 4095.
    pub const fn steps(self) -> u16 {
        self.0
    }

    /// Turned by `steps`.
    pub const fn plus(self, steps: i32) -> Self {
        Turn::wrap(self.0 as i64 + steps as i64)
    }

    /// The short way from here to `other`, -2047 to 2047 steps. `None` if they
    /// are exactly opposite, because then both ways are as short.
    pub const fn to(self, other: Turn) -> Option<i16> {
        let forward = other.0 as i32 - self.0 as i32;
        let short = (forward + 2048).rem_euclid(TURN as i32) - 2048;
        if short == -2048 {
            None
        } else {
            Some(short as i16)
        }
    }

    /// The electrical angle of a motor with this rotor angle: `pole_pairs` times
    /// as fast, plus `offset`. Exact, so it does not drift.
    pub const fn electrical(self, pole_pairs: u8, offset: Turn) -> Turn {
        Turn::wrap(self.0 as i64 * pole_pairs as i64 + offset.0 as i64)
    }

    /// The sine, where [`ONE`](crate::sine::ONE) stands for 1. Within one part in 16,384.
    pub const fn sin(self) -> i32 {
        sine(self.0 as u32 * 3)
    }

    /// The cosine, where [`ONE`](crate::sine::ONE) stands for 1.
    pub const fn cos(self) -> i32 {
        sine(self.0 as u32 * 3 + 3072)
    }
}

/// Follows an angle over many turns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tracker {
    last: Turn,
    position: i64,
}

impl Tracker {
    /// Starts at `first`, in turn zero.
    pub const fn new(first: Turn) -> Self {
        Tracker {
            last: first,
            position: first.0 as i64,
        }
    }

    /// Takes the next reading. Returns how far it moved since the last one.
    ///
    /// The shaft must turn less than half a turn between readings. A jump of
    /// exactly half a turn is refused with `None`, and changes nothing. A faster
    /// one looks like a slow one the other way, and nothing can detect that from
    /// these numbers. Read often enough.
    pub fn read(&mut self, now: Turn) -> Option<i16> {
        let moved = self.last.to(now)?;
        self.last = now;
        self.position += moved as i64;
        Some(moved)
    }

    /// Steps since angle zero of turn zero, whole turns included.
    pub const fn position(&self) -> i64 {
        self.position
    }

    /// The angle last read.
    pub const fn angle(&self) -> Turn {
        self.last
    }
}
