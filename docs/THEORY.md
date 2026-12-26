# How it works

Everything here is checked in `tests/encoder.rs`, mostly against plain floating-point geometry on random input.

## Three phases are an arrow

Call the three readings *a*, *b*, *c*. They stand for an arrow in a plane, seen along three axes a third of a turn apart. Add the same number to all three and the arrow stays as it is: only the differences count.

**Length.** With *p = a − b*, *q = b − c*, *r = c − a*, the length *L* obeys

> 9 L² = 2 (p² + q² + r²)

Both sides are whole numbers for a whole limit *L*. So "is it longer than the limit?" has an exact answer. `longer_than` compares these two numbers and nothing else.

**Wedge.** Sorting the three readings gives six possible orders, and those are the six wedges of 60° around the circle. No angle is needed. Mathematicians know them as the Weyl chambers of A₂, and motor engineers as the sectors of space vector modulation. They are the same six.

## A sine table that adds up

A turn has 4,096 steps, which is not divisible by three. So the table divides it into 12,288.

Only 0° to 60° is stored, in 2,049 numbers *T*, rounded to 1/16,384. The rest is made by

> sin(60° + x) = sin(60° − x) + sin(x), for x from 0° to 60°

and by symmetry. Now take any *x* in the first sixth. The three sines are

> T(x), T(60° − x), and −(T(60° − x) + T(x))

which add up to zero, whatever the rounding did. The other sixths follow by symmetry.

*What it costs.* A made value can carry two roundings: at most 1 step instead of a half. Measured over the whole turn: 0.97 at worst, 0.33 rms, where an ordinary table has 0.50 and 0.29.

*What it brings.* The weights of the three phases add up to exactly zero, so anything added to all of them drops out exactly. With an ordinary table and an offset of 2,048 counts, 0.05 of a count is left over. That is small. The large gain comes from using all three readings at all: the shortcut that measures *a* and *b* and takes *c = −a − b* turns an offset of 100 counts into an error of up to 200.

## Seen from the rotor, and back

`seen_from` multiplies the three readings with three cosines and three sines (Clarke and Park in one step). The result is in units of 1/24,576 of a count, so nothing is rounded away before your controller sees it. `phases` goes back. There and back is within one count.

## Switching times

The supply *U* reaches an arrow exactly if its highest and lowest phase are no further apart than *U*. In the plane, that is a hexagon. Placing the middle between highest and lowest at half the supply gives the on-times, as a part of the period:

> on = (2v − highest − lowest + U) / 2U

This is known as space vector modulation by the min-max method. It reaches 2/√3, so 15% further than sines around a fixed middle. If the arrow is too long, *U* is replaced by the distance between highest and lowest: the direction stays, and `limited` tells you.

## An angle from three Hall sensors

A magnet turning before three sensors gives three phases, so the same mathematics gives its angle. `angle` finds it bit by bit: at each step it asks "is the arrow still ahead of this?", which is the sign of `q`. It is within 0.6 of a step for exact signals. Real sensors are not equally sensitive and not perfectly placed. That error does not drop out, and is usually larger than a step.

## A honeycomb in one word

Take the three differences *p, q, r* as coordinates. They add up to zero, and each is at most *U*. Divide by *U*/36 and round, and the hexagon of reachable voltages becomes a honeycomb with 36 cells from the middle to the edge:

> 1 + 3 · 36 · 37 = 3,997 cells

37 cells to the edge would need 4,219 words, more than 4,096. So 36 is the largest honeycomb in twelve bits.

Rounding three numbers can break their sum. Then the one that moved furthest is replaced by what the others leave. That gives the nearest cell.

Against 6 bits for each direction over the box around the hexagon, the squared error is 0.73 times as large. A small part of this comes from hexagons being rounder than squares (4%). Most comes from the corners of the box, which are never used.

## What nobody can know

- **A shaft that turned more than half a turn between two readings** looks like one that turned the other way. An exact half turn is refused (`None`). For the rest: read often enough.
- **An arrow without length has no direction.** `angle` says `None`, not zero.
