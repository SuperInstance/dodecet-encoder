//! A simulated three-phase motor, driven in whole numbers only.
//!
//! The motor is worked out in floating point. Everything the chip would do uses
//! 12-bit readings and this crate. Beside it run the same loop with perfect
//! mathematics on the same readings, and the common shortcut that measures only
//! two currents. Halfway, all current readings drift by 100 counts, about 1 A.
//!
//! `cargo run --release --example motor`

use dodecet_encoder::comb::Word;
use dodecet_encoder::phases::{Phases, Rotating, PARTS};
use dodecet_encoder::turn::Turn;
use std::f64::consts::TAU;

const STEP: f64 = 1.0 / 20_000.0;
const COUNTS_PER_AMP: f64 = 102.4; // 12 bits for -20 to 20 A
const COUNTS_PER_VOLT: f64 = 100.0;
const SUPPLY: u16 = 2400; // 24 V
const PERIOD: u16 = 2400; // timer ticks
const WANTED: i32 = 512; // 5 A across the rotor
const POLES: u8 = 7;

struct Motor {
    current: [f64; 2], // seen from the rotor, ampere
    speed: f64,
    angle: f64,
}

impl Motor {
    /// One period with these on-times.
    fn run(&mut self, on: [u16; 3]) {
        const R: f64 = 0.3;
        const L: f64 = 0.0004;
        const FLUX: f64 = 0.004;
        let v = on.map(|x| f64::from(x) / f64::from(PERIOD) * f64::from(SUPPLY) / COUNTS_PER_VOLT);
        let (x, y) = (
            (2.0 * v[0] - v[1] - v[2]) / 3.0,
            (v[1] - v[2]) / 3f64.sqrt(),
        );
        for _ in 0..20 {
            let (h, p) = (STEP / 20.0, f64::from(POLES));
            let (s, c) = (self.angle * p).sin_cos();
            let (vd, vq) = (x * c + y * s, y * c - x * s);
            let [d, q] = self.current;
            let w = self.speed * p;
            self.current = [
                d + h * (vd - R * d + w * L * q) / L,
                q + h * (vq - R * q - w * (L * d + FLUX)) / L,
            ];
            let torque = 1.5 * p * FLUX * q;
            self.speed += h * (torque - 0.002 * self.speed) / 2e-5;
            self.angle += h * self.speed;
        }
    }

    /// What the converter sees: 12 bits, zero at 2048.
    fn readings(&self, drift: f64) -> [i32; 3] {
        let t = self.angle * f64::from(POLES);
        [0.0, 1.0, 2.0].map(|j| {
            let u = t - j * TAU / 3.0;
            let i = self.current[0] * u.cos() - self.current[1] * u.sin();
            (i * COUNTS_PER_AMP + 2048.0 + drift)
                .round()
                .clamp(0.0, 4095.0) as i32
        })
    }

    fn sensor(&self) -> Turn {
        Turn::wrap((self.angle / TAU * 4096.0).floor() as i64)
    }
}

/// How the currents are seen from the rotor, in parts of a count.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    ThisCrate,
    Perfect,
    TwoCurrents,
}

fn see(way: Way, r: [i32; 3], at: Turn) -> Rotating {
    let t = f64::from(at.steps()) * TAU / 4096.0;
    let (a, b, c) = (
        f64::from(r[0]) - 2048.0,
        f64::from(r[1]) - 2048.0,
        f64::from(r[2]) - 2048.0,
    );
    let (x, y) = match way {
        Way::ThisCrate => return Phases::new(r[0], r[1], r[2]).seen_from(at),
        Way::Perfect => ((2.0 * a - b - c) / 3.0, (b - c) / 3f64.sqrt()),
        Way::TwoCurrents => (a, (a + 2.0 * b) / 3f64.sqrt()),
    };
    let part = f64::from(PARTS);
    Rotating {
        d: ((x * t.cos() + y * t.sin()) * part) as i32,
        q: ((y * t.cos() - x * t.sin()) * part) as i32,
    }
}

/// Runs a fifth of a second. Returns the error of the torque current in ampere,
/// before and after the drift, and the last words of the log.
fn drive(way: Way) -> ([f64; 2], Vec<String>) {
    let mut m = Motor {
        current: [0.0; 2],
        speed: 0.0,
        angle: 0.3,
    };
    let (mut sum, mut error, mut log) = ([0i64; 2], [0.0; 2], Vec::new());
    for n in 0..4000 {
        let drift = if n < 2000 { 0.0 } else { 100.0 };
        let at = m.sensor().electrical(POLES, Turn::new(0));
        let seen = see(way, m.readings(drift), at);

        // A controller in whole numbers: volts = 1.2 * error + sum / 25
        let e = [-seen.d, WANTED * PARTS - seen.q];
        let ask = [0, 1].map(|i| (i64::from(e[i]) * 6 / 5 + sum[i] / 25) as i32);
        let s = Rotating {
            d: ask[0],
            q: ask[1],
        }
        .switching(at, SUPPLY, PERIOD)
        .expect("the supply is not zero");
        if !s.limited {
            sum = [0, 1].map(|i| sum[i] + i64::from(e[i]));
        }
        m.run(s.on);

        let half = n / 2000;
        if n % 2000 >= 1000 {
            error[half] += (m.current[1] - 5.0).powi(2) / 1000.0;
        }
        if n % 500 == 499 {
            let ticks = s.on.map(i32::from);
            let word = Word::of(Phases::new(ticks[0], ticks[1], ticks[2]), PERIOD);
            log.extend(word.map(|w| w.dodecet().to_hex_string()));
        }
    }
    (error.map(f64::sqrt), log)
}

fn main() {
    println!("5 A wanted. Error of the torque current (rms, ampere):\n");
    println!("                          clean    drifted");
    for (name, way) in [
        ("this crate, 12-bit", Way::ThisCrate),
        ("perfect mathematics", Way::Perfect),
        ("two currents only", Way::TwoCurrents),
    ] {
        let ([a, b], log) = drive(way);
        println!("{name:<24} {a:7.4}  {b:9.4}");
        if way == Way::ThisCrate {
            println!("  its voltage, logged as one word each: {}", log.join(" "));
        }
    }
}

#[test]
fn as_good_as_perfect_mathematics() {
    let (ours, _) = drive(Way::ThisCrate);
    let (perfect, _) = drive(Way::Perfect);
    let (two, _) = drive(Way::TwoCurrents);
    for i in 0..2 {
        assert!(ours[i] < perfect[i] * 1.05 + 0.001, "{ours:?} {perfect:?}");
        assert!(ours[i] < 0.05, "{ours:?}");
    }
    assert!(two[1] > 10.0 * ours[1], "{two:?} {ours:?}");
}
