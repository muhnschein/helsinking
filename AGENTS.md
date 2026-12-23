# AGENTS.md

How to work on helsinking. User's words in chat beat this file.

## Layout

- `crates/app` (package `harbour-helsinking`): binary, wires crates together.
- `crates/sailfish`: phone layer. Own Wayland window, forced landscape, present pass, tilt, haptics, sound out, keep-awake. Only crate that may use `unsafe`.
- `crates/helsinking-sim`: racing rules and physics, no Bevy, fixed 60 Hz.
- `crates/view`: visuals. `crates/audio`: synth.
- `qml/`: loaded by phone layer for haptics and display blanking; nothing is drawn with Qt.
- One workspace, `members = ["crates/*"]`; versions pinned in root `Cargo.toml`.

## Platform constraints

- Target: Jolla Phone 2026, Sailfish OS 5.2, aarch64. Always landscape. lipstick doesn't rotate; present pass does.
- Harbour allows no libvulkan, libasound, libudev, libinput, libxkbcommon. So GLES 3 only, no winit or cpal on phone. Desktop build (`desktop` feature, default) uses winit.
- Renderer budget: assume no storage buffers in vertex shaders, WebGL2-like limits.
- libhybris: EGL 1.4. Phone layer owns the EGL context (`crates/sailfish/src/context.rs`) and binds it only while the render world runs, so call wgpu only from render world systems. A thread of its own shows finished pictures.
- Phone drivers refuse shaders with loops over uniform arrays, and Bevy's `StandardMaterial`, shadows and fog. Own materials only.
- TLS segment aligned to 128 (`HybrisTlsGap` in `crates/app/src/main.rs`).
- Sandbox: `Audio;Location`, no more. Location only because Harbour bans `Sensors` and Location includes it. Never ask for a position. No network.
- Writable: `~/.local/share/io.github.muhnschein/helsinking` and its `.config`, `.cache` twins.

## Checks

- `make check` before every push: rustfmt, comment lint, test-wait lint, clippy (`clippy::all` denied), host tests.
- `make rpm && make check-rpm`: package, Harbour validator, linked libraries, sandbox permissions. New validator warning only if unavoidable, with reason in `doc/harbour-warnings.md`.
- `cargo deny --locked check` for dependency change. New `skip` or `ignore` needs a reason.
- Gate red → fix code, never loosen gate. Flaky test → fix cause, no retries.
- Performance claims: numbers from phone, name phone and build. OnePlus 6 isn't Jolla Phone.

## Comments and docs

- No code comments, any language, WGSL and GLSL too. Only what a tool reads: shebang, SPDX, `/// # Safety`. `tools/no_comments.py --fix` strips.
- Docs: what is true now and why. No history, no plans in repo.

## Git and PRs

- Conventional Commits, plain language, say outcome. One branch, one PR per task, draft first.
- Merge only on user's explicit go. Merge commit.
- Evidence (screenshots, videos) in project thread, never on GitHub.
- Privacy: public name is muhnschein, nothing more. Harness output leaves test host only through its `local/publish.sh`.
