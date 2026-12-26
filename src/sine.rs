//! A sine table for three phases, in whole numbers, that adds up.
//!
//! Three sines a third of a turn apart add up to zero. Round them, and they do
//! not: in an ordinary table of this size the sum is off by one at 2,844 of
//! 12,288 angles. Here it is zero at every angle, because only the first sixth
//! of a turn is rounded. The rest follows from it by an identity that is exact
//! in whole numbers too: `sin(60 + x) = sin(60 - x) + sin(x)`.
//!
//! The price: a value can be off by almost 1 step of 16,384, where the best
//! possible is a half.

/// Stands for 1.
pub const ONE: i32 = 1 << 14;

/// A full turn. Three times 4096, so that a third of a turn is a whole number.
pub(crate) const FULL: u32 = 12_288;

const SIXTH: usize = 2048;

/// sin(k * 60/2048 degrees), k = 0..=2048, worked out by the compiler.
static TABLE: [i16; SIXTH + 1] = table();

const fn table() -> [i16; SIXTH + 1] {
    // pi with 60 bits after the point.
    const PI: i128 = 3_622_009_729_038_561_421;
    let mut out = [0i16; SIXTH + 1];
    let mut k = 0;
    while k <= SIXTH {
        let x = PI * k as i128 / 6144;
        let square = (x * x) >> 60;
        let (mut term, mut sum, mut n) = (x, x, 1);
        while n < 12 {
            term = -((term * square) >> 60) / ((2 * n) * (2 * n + 1));
            sum += term;
            n += 1;
        }
        out[k] = ((sum * ONE as i128 + (1 << 59)) >> 60) as i16;
        k += 1;
    }
    out
}

/// The sine of `angle` in 1/12288 of a turn, times [`ONE`].
pub(crate) const fn sine(angle: u32) -> i32 {
    let a = (angle % FULL) as usize;
    let (half, negative) = if a >= 3 * SIXTH {
        (a - 3 * SIXTH, true)
    } else {
        (a, false)
    };
    let value = if half <= SIXTH {
        TABLE[half] as i32
    } else if half <= 2 * SIXTH {
        TABLE[2 * SIXTH - half] as i32 + TABLE[half - SIXTH] as i32
    } else {
        TABLE[3 * SIXTH - half] as i32
    };
    if negative {
        -value
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_phases_add_up_to_zero_everywhere() {
        for a in 0..FULL {
            assert_eq!(sine(a) + sine(a + 4096) + sine(a + 8192), 0, "{a}");
        }
    }

    #[test]
    fn close_to_the_true_sine() {
        for a in 0..FULL {
            let t = (a as f64 * std::f64::consts::TAU / FULL as f64).sin() * ONE as f64;
            assert!((sine(a) as f64 - t).abs() < 1.0, "{a}");
        }
    }

    #[test]
    fn an_ordinary_table_does_not_add_up() {
        let s =
            |a: u32| ((a % FULL) as f64 * std::f64::consts::TAU / FULL as f64).sin() * ONE as f64;
        let off = (0..FULL)
            .filter(|&a| s(a).round() + s(a + 4096).round() + s(a + 8192).round() != 0.0)
            .count();
        assert_eq!(off, 2844);
    }
}
