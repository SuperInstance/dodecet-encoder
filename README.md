# Dodecet Encoder

**Twelve bits: what an angle sensor sends, what a converter reads, and what a motor needs.**

A *dodecet* is a dozen bits: 4,096 values, exactly three hex digits. It sounds like an odd size, until you look inside a robot. The magnetic sensor on the shaft sends 12 bits. So do the converters in most small chips, and so do many cameras. This crate does their mathematics in their own size: whole numbers, no floating point, no dependencies, no `std` needed.

| You have | You want | Look at |
|---|---|---|
| A 12-bit angle sensor (AS5600 and friends) | The short way round, whole turns counted, the electrical angle | [`turn`](https://docs.rs/dodecet-encoder/latest/dodecet_encoder/turn/) |
| Three motor currents | Torque, length, an exact overcurrent trip, switching times | [`phases`](https://docs.rs/dodecet-encoder/latest/dodecet_encoder/phases/) |
| Three Hall sensors around a magnet | The angle | [`phases`](https://docs.rs/dodecet-encoder/latest/dodecet_encoder/phases/) |
| A log that is too big | A whole three-phase state in three hex digits | [`comb`](https://docs.rs/dodecet-encoder/latest/dodecet_encoder/comb/) |
| 12-bit data in bytes | Two in three bytes, in the order of floppies, cameras or hex dumps | [`pack`](https://docs.rs/dodecet-encoder/latest/dodecet_encoder/pack/) |

## Install

```toml
[dependencies]
dodecet-encoder = { version = "1.3", default-features = false }
```

With the default features you also get the [older modules](#the-older-modules), which need `std`.

## One step of a motor controller

```rust
use dodecet_encoder::phases::{Phases, Rotating};
use dodecet_encoder::turn::Turn;

// From the chip: the shaft sensor, and three currents with their zero at 2048.
let shaft = Turn::new(1234);
let currents = Phases::new(2330, 1510, 2304);

// Too much current? Compared in whole numbers, without a root or rounding.
assert!(!currents.longer_than(1000));

// How the magnet sees it. This motor has 7 pole pairs.
let rotor = shaft.electrical(7, Turn::new(0));
let seen = currents.seen_from(rotor);

// Your controller decides on a voltage. Here only a proportional one.
let ask = Rotating { d: -seen.d, q: Rotating::from_counts(0, 512).q - seen.q };

// On-times for the three half bridges: supply of 2400 counts, 2400 timer ticks.
let s = ask.switching(rotor, 2400, 2400).unwrap();
assert!(s.on.iter().all(|&ticks| ticks <= 2400));
```

## Does it work?

`cargo run --release --example motor` drives a simulated motor with nothing but 12-bit readings and this crate. Halfway through, all three current sensors drift by the same 100 counts, about 1 A. How far the torque current is from the 5 A it should be:

| | Clean | Drifted |
|---|---|---|
| **This crate** | 0.002 A | 0.001 A |
| Perfect mathematics, same readings | 0.002 A | 0.001 A |
| The common shortcut: measure two, guess the third | 0.002 A | **1.16 A** |

So the 12 bits cost nothing here, and the third sensor is worth its price.

It is a simulation. **It has not yet turned a real motor.** If you try, use a current-limited supply, and keep your fingers away. The mathematics here does not know about dead time, or that a cable came off.

## Two ideas inside

**A sine table that adds up.** Three phases must sum to zero. Rounded sines do not: in an ordinary table of this size, the sum is off by one at 2,844 of 12,288 angles. Ours is zero at every one, because `sin(60° + x) = sin(60° − x) + sin(x)` also holds in whole numbers, if you only round the first sixth. So whatever is added to all three phases alike drops out *exactly*. To be honest about it: an ordinary table would lose only a twentieth of a count. This is a guarantee to build on, not a speed-up.

**A honeycomb in twelve bits.** The voltages an inverter can make fill a hexagon. 3,997 honeycomb cells fill the same hexagon without a gap, and 3,997 fits in one dodecet, with 99 words to spare for events such as faults. For the same twelve bits, a square grid has 37% more squared error. Your log then reads `4E9 702 8F4 A3E`, one word for each moment.

More, with the proofs, in [docs/THEORY.md](docs/THEORY.md).

## When to use something else

- **You have a chip with floating point and time to spare.** Then `f32` is fine and easier to read.
- **You want a complete motor driver.** This is the mathematics only: no interrupt handling, no controller, no start-up. The crates [`foc`](https://crates.io/crates/foc) and [`foc-simple`](https://crates.io/crates/foc-simple) go further there, with two currents and fixed-point numbers.
- **You measure 14 or 16 bits.** `phases` takes readings of up to 16 bits; `turn` does not.
- **You need every byte of flash.** The sine table takes 4 KB.

On a server processor, one look from the rotor takes 9 ns, switching times 21 ns, an angle from three Hall sensors 95 ns, a honeycomb word 11 ns. On a microcontroller it has **not been measured**.

## The dodecet itself

```rust
use dodecet_encoder::Dodecet;

let d = Dodecet::from_hex(0xABC);
assert_eq!(d.nibble(2), Ok(0xA)); // bits 11 to 8
assert_eq!(d.nibble(0), Ok(0xC)); // bits 3 to 0
assert_eq!(d.as_signed(), -1348);
```

## The older modules

The crate began as a wider experiment, and that part is still here behind the default feature `std`: arrays and strings of dodecets, 3-D points and transforms, simple calculus, snapping to the hexagonal (Eisenstein) lattice, and agent experiments (`lighthouse`, `temporal`, `seed_discovery`). They are repaired and tested, but not where the work goes now. The hexagonal lattice is where the new part came from.

`wasm` offers some of them to JavaScript. The build for browsers has not been checked lately.

## Documents

- [docs/THEORY.md](docs/THEORY.md): how it works, and why it is right
- [examples/](examples/): start with `motor`
- [CHANGELOG.md](CHANGELOG.md)
- [CONTRIBUTING.md](CONTRIBUTING.md)

About fifty reports, plans and guides from 2026 used to lie beside this page. Many described features that never came. They are in the history, up to commit [`b78abf3`](https://github.com/SuperInstance/dodecet-encoder/tree/b78abf3).

## Licence

MIT
