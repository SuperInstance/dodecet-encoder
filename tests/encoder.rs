//! The whole-number core against plain floating-point geometry and brute force.
use dodecet_encoder::comb::{Word, CELLS, EVENTS, RADIUS};
use dodecet_encoder::pack::{bytes_for, dodecets_in, pack, unpack, Order};
use dodecet_encoder::phases::{Phases, Rotating, PARTS};
use dodecet_encoder::sine::ONE;
use dodecet_encoder::turn::{Tracker, Turn};
use dodecet_encoder::Dodecet;
use std::f64::consts::{PI, TAU};

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn range(&mut self, low: i32, high: i32) -> i32 {
        low + (self.next() % (high - low + 1) as u64) as i32
    }
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// The plane arrow of three phases, the textbook way.
fn arrow(p: Phases) -> (f64, f64) {
    let [a, b, c] = p.readings().map(f64::from);
    ((2.0 * a - b - c) / 3.0, (b - c) / 3f64.sqrt())
}

#[test]
fn turns_wrap_like_arithmetic_on_a_circle() {
    for a in (0..4096).step_by(7) {
        for b in 0..4096u16 {
            let best = [-4096, 0, 4096]
                .map(|k| i32::from(b) - i32::from(a) + k)
                .into_iter()
                .min_by_key(|x| x.abs())
                .unwrap();
            let got = Turn::new(a).to(Turn::new(b));
            if best.abs() == 2048 {
                assert_eq!(got, None);
            } else {
                assert_eq!(got.map(i32::from), Some(best));
                assert_eq!(Turn::new(a).plus(best), Turn::new(b));
            }
        }
    }
    assert_eq!(Turn::wrap(i64::MIN).steps(), 0);
    assert_eq!(Turn::new(0).plus(i32::MIN).steps(), 0);
}

#[test]
fn a_tracker_never_loses_a_turn() {
    let mut dice = Dice(5);
    let mut true_place = 17i64;
    let mut t = Tracker::new(Turn::wrap(true_place));
    for _ in 0..200_000 {
        true_place += i64::from(dice.range(-2047, 2047));
        t.read(Turn::wrap(true_place)).unwrap();
        assert_eq!(t.position(), true_place);
    }
    let before = t;
    assert_eq!(t.read(Turn::wrap(true_place + 2048)), None);
    assert_eq!(t, before);
}

#[test]
fn the_electrical_angle_is_exact() {
    for p in 0..=255u8 {
        for s in (0..4096).step_by(13) {
            let e = Turn::new(s).electrical(p, Turn::new(1000));
            assert_eq!(
                u64::from(e.steps()),
                (u64::from(s) * u64::from(p) + 1000) % 4096
            );
        }
    }
}

#[test]
fn seen_from_the_rotor_like_the_textbook() {
    let mut dice = Dice(1);
    for _ in 0..200_000 {
        let p = Phases::new(
            dice.range(-4095, 4095),
            dice.range(-4095, 4095),
            dice.range(-4095, 4095),
        );
        let at = Turn::new(dice.range(0, 4095) as u16);
        let t = f64::from(at.steps()) * TAU / 4096.0;
        let (x, y) = arrow(p);
        let (d, q) = (x * t.cos() + y * t.sin(), y * t.cos() - x * t.sin());
        let got = p.seen_from(at);
        let part = f64::from(PARTS);
        // 8190 counts of difference, one part in 16,384 off in each of two weights.
        assert!((f64::from(got.d) / part - d).abs() < 0.7, "{p:?} {at:?}");
        assert!((f64::from(got.q) / part - q).abs() < 0.7, "{p:?} {at:?}");
    }
}

#[test]
fn what_is_added_to_all_three_drops_out_exactly() {
    let mut dice = Dice(2);
    for _ in 0..100_000 {
        let v = [0; 3].map(|_| dice.range(-2000, 2000));
        let all = dice.range(-20_000, 20_000);
        let (p, s) = (
            Phases::new(v[0], v[1], v[2]),
            Phases::new(v[0] + all, v[1] + all, v[2] + all),
        );
        let at = Turn::new(dice.range(0, 4095) as u16);
        assert_eq!(p.seen_from(at), s.seen_from(at));
        assert_eq!(p.angle(), s.angle());
        assert_eq!(p.length(), s.length());
        assert_eq!(p.order(), s.order());
        assert_eq!(Word::of(p, 5000), Word::of(s, 5000));
    }
}

#[test]
fn length_and_limit_are_exact() {
    let mut dice = Dice(3);
    for _ in 0..200_000 {
        let v = [0; 3].map(|_| dice.range(-300, 300));
        let p = Phases::new(v[0], v[1], v[2]);
        // 9 L^2 = (2a-b-c)^2 + 3 (b-c)^2, in whole numbers
        let nine = i64::from(2 * v[0] - v[1] - v[2]).pow(2) + 3 * i64::from(v[1] - v[2]).pow(2);
        let l = p.length();
        assert!(9 * i64::from(l).pow(2) <= nine && nine < 9 * i64::from(l + 1).pow(2));
        for limit in [l.saturating_sub(1), l, l + 1] {
            assert_eq!(
                p.longer_than(limit as u16),
                nine > 9 * i64::from(limit).pow(2)
            );
        }
    }
    // The largest numbers do not overflow.
    let most = Phases::new(i32::MAX, i32::MIN, i32::MIN);
    assert_eq!(most.length(), 43_689);
    assert!(!most.longer_than(43_690));
    let _ = most.seen_from(Turn::new(1));
}

#[test]
fn the_angle_is_the_nearest_step() {
    // Every angle, with exact signals rounded to 15 bits.
    for k in 0..40_960 {
        let t = f64::from(k) * TAU / 40_960.0;
        let v = [0.0, 1.0, 2.0].map(|j| (16_000.0 * (t - j * TAU / 3.0).cos()).round() as i32);
        let got = Phases::new(v[0], v[1], v[2]).angle().unwrap();
        let mut off = (f64::from(got.steps()) - f64::from(k) / 10.0).rem_euclid(4096.0);
        if off > 2048.0 {
            off -= 4096.0;
        }
        assert!(off.abs() < 0.6, "{k}: {off}");
    }
    assert_eq!(Phases::new(7, 7, 7).angle(), None);
    // The promised effect of noise.
    let mut dice = Dice(8);
    for _ in 0..50_000 {
        let (r, t, e) = (
            f64::from(dice.range(200, 2000)),
            dice.unit() * TAU,
            f64::from(dice.range(1, 20)),
        );
        let mut v = [0.0, 1.0, 2.0].map(|j| r * (t - j * TAU / 3.0).cos());
        v[dice.range(0, 2) as usize] += if dice.unit() < 0.5 { e } else { -e };
        let got = Phases::new(
            v[0].round() as i32,
            v[1].round() as i32,
            v[2].round() as i32,
        );
        let off = (f64::from(got.angle().unwrap().steps()) * TAU / 4096.0 - t)
            .sin()
            .asin();
        assert!(off.abs() * 4096.0 / TAU < 440.0 * (e + 1.2) / r + 0.6);
    }
}

#[test]
fn the_order_is_the_wedge() {
    let mut dice = Dice(4);
    for _ in 0..100_000 {
        let v = [0; 3].map(|_| dice.range(-50, 50));
        let p = Phases::new(v[0], v[1], v[2]);
        match p.order() {
            None => assert!(v[0] == v[1] || v[1] == v[2] || v[0] == v[2]),
            Some(o) => {
                let (x, y) = arrow(p);
                let wedge = (y.atan2(x).rem_euclid(TAU) / (PI / 3.0)) as usize;
                let table = [(0, 2), (1, 2), (1, 0), (2, 0), (2, 1), (0, 1)];
                assert_eq!((o.highest, o.lowest), table[wedge]);
            }
        }
    }
}

#[test]
fn there_and_back_is_within_a_count() {
    let mut dice = Dice(6);
    for _ in 0..200_000 {
        let (d, q) = (dice.range(-2300, 2300), dice.range(-2300, 2300));
        let at = Turn::new(dice.range(0, 4095) as u16);
        let p = Rotating::from_counts(d, q).phases(at);
        assert_eq!(p.readings().iter().sum::<i32>(), 0);
        let (d2, q2) = p.seen_from(at).counts();
        assert!(
            (d - d2).abs() <= 1 && (q - q2).abs() <= 1,
            "{d} {q} {d2} {q2}"
        );
    }
}

#[test]
fn switching_makes_the_voltage_that_was_asked() {
    let mut dice = Dice(7);
    let mut limited = 0;
    for _ in 0..200_000 {
        let supply = dice.range(500, 4000) as u16;
        let period = dice.range(1000, 65_535) as u16;
        let (r, t) = (dice.unit() * f64::from(supply) * 0.8, dice.unit() * TAU);
        let v = Rotating::from_counts((r * t.cos()) as i32, (r * t.sin()) as i32);
        let at = Turn::new(dice.range(0, 4095) as u16);
        let s = v.switching(at, supply, period).unwrap();
        assert!(s.on.iter().all(|&x| x <= period));
        let want = v.phases(at).readings().map(f64::from);
        let span = want.iter().fold(f64::MIN, |a, &b| a.max(b))
            - want.iter().fold(f64::MAX, |a, &b| a.min(b));
        if (span - f64::from(supply)).abs() > 3.0 {
            assert_eq!(s.limited, span > f64::from(supply));
        }
        // The same voltages, or the same direction if limited.
        let shrink = if s.limited {
            f64::from(supply) / span
        } else {
            1.0
        };
        let tick = f64::from(supply) / f64::from(period);
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            let made = (f64::from(s.on[i]) - f64::from(s.on[j])) * tick;
            assert!(
                (made - (want[i] - want[j]) * shrink).abs() < 3.0 + tick,
                "{made} {want:?}"
            );
        }
        // Centred: the first and the last to switch are as far from the ends.
        let (low, high) = (s.on.iter().min().unwrap(), s.on.iter().max().unwrap());
        assert!((i32::from(*low) - i32::from(period - high)).abs() <= 1);
        limited += usize::from(s.limited);
    }
    assert!(limited > 10_000);
    assert_eq!(Rotating::default().switching(Turn::new(0), 0, 100), None);
    // Nonsense in, no overflow.
    let wild = Rotating {
        d: i32::MIN,
        q: i32::MAX,
    };
    assert!(wild.switching(Turn::new(511), 1, u16::MAX).unwrap().limited);
}

#[test]
fn every_word_is_one_cell_or_one_event() {
    let supply = 36_000 / 2;
    let mut seen = std::collections::HashSet::new();
    for n in 0..4096u16 {
        let w = Word::from_dodecet(Dodecet::from_hex(n));
        assert_eq!(w.dodecet().value(), n);
        match w.phases(supply) {
            Some(p) => {
                assert!(n < CELLS && w.as_event().is_none());
                assert_eq!(Word::of(p, supply), Some(w), "{n}");
                assert!(seen.insert(p.readings()));
            }
            None => assert_eq!(Word::event(w.as_event().unwrap()), Some(w)),
        }
    }
    assert_eq!(seen.len(), CELLS as usize);
    assert_eq!(Word::event(EVENTS as u8), None);
    assert!(i32::from(CELLS) == 3 * RADIUS * (RADIUS + 1) + 1 && CELLS + EVENTS == 4096);
}

#[test]
fn a_word_is_the_nearest_cell() {
    let supply = 9000;
    let centres: Vec<_> = (0..CELLS)
        .map(|n| {
            arrow(
                Word::from_dodecet(Dodecet::from_hex(n))
                    .phases(supply)
                    .unwrap(),
            )
        })
        .collect();
    let mut dice = Dice(9);
    let (mut square, mut grid, mut n) = (0.0, 0.0, 0);
    for _ in 0..20_000 {
        let v = [0; 3].map(|_| dice.range(-9000, 9000));
        let p = Phases::new(v[0], v[1], v[2]);
        let span = v.iter().max().unwrap() - v.iter().min().unwrap();
        let Some(w) = Word::of(p, supply) else {
            assert!(span > i32::from(supply) + 1);
            continue;
        };
        assert!(span <= i32::from(supply) + 1);
        let (x, y) = arrow(p);
        let far = |c: &(f64, f64)| (c.0 - x).hypot(c.1 - y);
        let best = centres.iter().map(far).fold(f64::MAX, f64::min);
        let mine = far(&centres[usize::from(w.dodecet().value())]);
        assert!(mine <= best + 1.5, "{v:?} {mine} {best}");
        // 6 bits for x and 6 for y, on the box around the hexagon.
        let (bx, by) = (6000.0, 6000.0 * 3f64.sqrt() / 2.0);
        let r = |v: f64, b: f64| v - (((v + b) / (2.0 * b) * 63.0).round() / 63.0 * 2.0 * b - b);
        square += mine * mine;
        grid += r(x, bx).powi(2) + r(y, by).powi(2);
        n += 1;
    }
    assert!(n > 5000);
    let ratio = square / grid;
    assert!((0.70..0.76).contains(&ratio), "{ratio}");
}

#[test]
fn packing_goes_both_ways() {
    let mut dice = Dice(10);
    for n in 0..60 {
        let from: Vec<_> = (0..n)
            .map(|_| Dodecet::from_hex(dice.range(0, 4095) as u16))
            .collect();
        for order in [Order::Big, Order::Little, Order::Camera] {
            let mut bytes = vec![0; bytes_for(n)];
            let ok = pack(&from, order, &mut bytes);
            if order == Order::Camera && n % 2 == 1 {
                assert!(ok.is_err());
                continue;
            }
            ok.unwrap();
            assert_eq!(dodecets_in(bytes.len()), Some(n));
            let mut back = vec![Dodecet::from_hex(0); n];
            unpack(&bytes, order, &mut back).unwrap();
            assert_eq!(back, from);
            assert!(pack(&from, order, &mut vec![0; bytes.len() + 1]).is_err());
            if n % 2 == 1 {
                let last = bytes.len() - 1;
                bytes[last] |= if order == Order::Big { 1 } else { 0x80 };
                assert!(unpack(&bytes, order, &mut back).is_err());
            }
        }
        let hex: String = from.iter().map(|d| d.to_hex_string()).collect();
        let mut bytes = vec![0; bytes_for(n)];
        pack(&from, Order::Big, &mut bytes).unwrap();
        let dump: String = bytes.iter().map(|b| format!("{b:02X}")).collect();
        assert!(dump.starts_with(&hex));
    }
    assert_eq!(dodecets_in(4), None);
}

#[test]
fn sines_square_to_one() {
    for s in 0..4096 {
        let t = Turn::new(s);
        let one = (f64::from(t.sin()).hypot(f64::from(t.cos()))) / f64::from(ONE);
        assert!((one - 1.0).abs() < 1.0 / 14_000.0);
    }
}
