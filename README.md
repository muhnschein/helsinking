# helsinking

Tiny boats racing through Helsinki's waters, for the Jolla Phone 2026. Tilt the phone to steer.

> 🤖 **This project was developed using AI.** If that provenance troubles you, feel free to use something else.

Written in Rust with the [Bevy](https://bevyengine.org) engine. Always landscape, no network access.

## Permissions

- **Audio**: music and sound effects.
- **Location**: only so that the game may read the tilt sensor. Sailfish OS hands out that sensor together with positioning, and the Jolla Store has no permission for the sensor alone. The game never asks for your position.

## Try it on a computer

`make desktop` runs the game in a window (Linux, needs `./tools/ci/install-host-deps.sh`).

## Build the package

`make rpm && make check-rpm` builds the Sailfish OS package in `RPMS/` and runs Jolla's Harbour validator on it. Needs Docker and `libc6-i386`.

## Licence

GPL-3.0-or-later, see [LICENSE](LICENSE).
