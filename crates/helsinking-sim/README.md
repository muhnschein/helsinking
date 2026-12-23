# helsinking-sim

Everything in helsinking that decides how a race goes: water, boats, items, tracks, rivals, race rules, cups and
records. No rendering, no sound, no Bevy, so it runs in tests, on a desktop and on the phone alike.

## Using it

```rust
let mut race = Race::new(&RaceConfig::against_rivals(TrackId::Kauppatori, Class::Hp6, Racer::Norppa, seed));
race.step(input);           // once per 1/60 s (race::STEP)
race.boats();               // poses; Boat::interpolated(alpha) blends the last two steps
race.events();              // what happened in this step: sound, spray, rumble
race.hud(player);
```

`RaceConfig::demo` races eight rivals with nobody at the helm, `RaceConfig::time_trial` puts one boat on empty water.
The same config and inputs give the same race on the same machine.

## Conventions

- Metres and seconds. Y is up, still water is at y = 0, yaw 0 faces -z, positive steer turns right.
- `Vec2` on the water plane holds (x, z).
- `lateral` is metres to the right of the centreline, `distance` is metres along it.
- The shore sits exactly at `half_width` on both sides. Ramps rise from `ramp_heights()[i]` to that plus `height`.

## Water

The vertex shader and `Sea::surface` must compute the same height:

```text
height(xz) = calm(xz) * sum over waves   of a * (2 * ((sin(p) + 1) / 2)^s - 1),  p = k * dot(dir, xz) - phase
           +            sum over packets of a * cos(k * u) * bump(u / half_length) * bump(v / half_width)

bump(t) = max(0, 1 - t^2)^2      q = xz - origin
u = dot(q, dir)                  v = q.x * dir.z - q.z * dir.x
```

`Sea::uniforms` packs this for the GPU with phases already wrapped to one turn. `calm` is the bilinear, edge-clamped
`CalmGrid`: 0 is sheltered, 1 is open sea. Packets 0 and 1 are ferry wakes, the rest are big-wave items.

## Controls

`tilt::TiltSteering` takes accelerometer readings in the landscape screen frame (x right, y up, z towards the player)
and returns the steer value. Call `calibrate` when the countdown starts.

| Input | What it does |
|---|---|
| `steer` | -1 left to 1 right |
| `drift` pressed on the water | hop; held while steering, the boat drifts and charges a boost in three steps |
| `drift` released | the charged boost |
| `drift` pressed just after take-off | trick: more air, and a boost on landing |
| `drift` pressed in the last 0.4 s of the countdown | flying start |
| `item` | uses the held item |

## Rules worth knowing

- Red marks are passed on their right and green marks on their left, as when entering a harbour. Each one adds a step
  of flow, up to five, and each step adds 1.6 % top speed. A missed mark or a hit loses all of it.
- Going down the face of a wave is faster and charges drifts faster. Landing on a falling face is clean and gives a
  small boost; landing hard costs speed.
- The big wave swamps every boat it catches on the water. A boat in the air clears it.

## Tuning

`cargo run --release --example race_report` races every track in every class and prints lap times, wall hits, time in
the air, and where a player with 0.2 s reactions would finish.
