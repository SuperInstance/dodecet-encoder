//! Twelve bits: what an angle sensor sends, what a converter reads, and what a
//! motor needs, in whole numbers.
//!
//! - [`turn`]: angles of 4096 steps, the short way round, whole turns counted
//! - [`phases`]: three motor currents or Hall sensors, seen from the rotor, and
//!   the switching times back
//! - [`comb`]: a whole three-phase state in one word
//! - [`pack`]: two dodecets in three bytes
//!
//! These need neither `std` nor floating point. The other modules are older, and
//! need the default feature `std`.
//!
//! ```
//! use dodecet_encoder::phases::Phases;
//! use dodecet_encoder::turn::Turn;
//!
//! let shaft = Turn::new(1234);
//! let currents = Phases::new(2330, 1510, 2304); // zero at 2048
//! let seen = currents.seen_from(shaft.electrical(7, Turn::new(0)));
//! let (_along, _torque) = seen.counts();
//! ```

#![cfg_attr(not(feature = "std"), no_std)]
// `max().min()` turns NaN into the lower bound; `clamp` would keep NaN.
#![allow(clippy::manual_clamp)]
// The JavaScript names are part of the wasm interface.
#![cfg_attr(
    feature = "wasm",
    allow(clippy::should_implement_trait, non_snake_case)
)]

#[cfg(feature = "std")]
pub mod array;
#[cfg(feature = "std")]
pub mod calculus;
pub mod comb;
pub mod dodecet;
#[cfg(feature = "std")]
pub mod eisenstein;
#[cfg(feature = "std")]
pub mod geometric;
#[cfg(feature = "std")]
pub mod hex;
#[cfg(feature = "std")]
pub mod lighthouse;
pub mod pack;
pub mod phases;
#[cfg(feature = "std")]
pub mod seed_discovery;
#[cfg(feature = "std")]
pub mod simd;
pub mod sine;
#[cfg(feature = "std")]
pub mod string;
#[cfg(feature = "std")]
pub mod temporal;
pub mod turn;

// C bridge backend (optional)
#[cfg(feature = "c-bridge")]
pub mod c_bridge;

// WASM bindings
#[cfg(feature = "wasm")]
pub mod wasm;

// Re-export core types
#[cfg(feature = "std")]
pub use array::DodecetArray;
pub use dodecet::Dodecet;
#[cfg(feature = "std")]
pub use geometric::{Point3D, Transform3D, Vector3D};
#[cfg(feature = "std")]
pub use string::DodecetString;

// Re-export WASM types when feature is enabled
#[cfg(feature = "wasm")]
pub use wasm::{DodecetUtils, WasmDodecet, WasmPoint3D, WasmVector3D};

/// Maximum value of a dodecet (12 bits = 4095)
pub const MAX_DODECET: u16 = 0xFFF;

/// Number of bits in a dodecet
pub const DODECET_BITS: u8 = 12;

/// Number of nibbles in a dodecet
pub const NIBBLES: u8 = 3;

/// Number of values a dodecet can represent
pub const CAPACITY: u16 = 4096;

/// Error type for dodecet operations
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DodecetError {
    /// Value exceeds 12-bit capacity
    Overflow,
    /// Invalid hex string
    InvalidHex,
    /// Invalid nibble index
    InvalidNibble,
    /// Invalid geometric operation
    InvalidGeometry,
    /// Invalid array length for SIMD operation
    InvalidLength,
}

impl core::fmt::Display for DodecetError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            DodecetError::Overflow => write!(f, "Value exceeds 12-bit capacity (max: 4095)"),
            DodecetError::InvalidHex => write!(f, "Invalid hex string"),
            DodecetError::InvalidNibble => write!(f, "Nibble index must be 0, 1, or 2"),
            DodecetError::InvalidGeometry => write!(f, "Invalid geometric operation"),
            DodecetError::InvalidLength => write!(f, "Invalid array length for SIMD operation"),
        }
    }
}

impl core::error::Error for DodecetError {}

/// Result type for dodecet operations
pub type Result<T> = core::result::Result<T, DodecetError>;

/// The examples of the README, compiled and run.
#[cfg(all(doctest, feature = "std"))]
#[doc = include_str!("../README.md")]
pub struct Readme;

#[cfg(all(test, not(feature = "std")))]
extern crate std;

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;

    #[test]
    fn test_constants() {
        assert_eq!(MAX_DODECET, 4095);
        assert_eq!(DODECET_BITS, 12);
        assert_eq!(NIBBLES, 3);
        assert_eq!(CAPACITY, 4096);
    }
}
