#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
import os
import pathlib
import signal
import subprocess
import sys
import tempfile
import time

from PIL import Image

WIDTH, HEIGHT = 540, 1200
SOCKET = "helsinking-smoke"
LEAST_COLOURS = 500
INTERRUPTED = 130
START_LIMIT = 60
EXIT_LIMIT = 20


def wait_for(what, limit, ready):
    deadline = time.monotonic() + limit
    while time.monotonic() < deadline:
        found = ready()
        if found:
            return found
        time.sleep(0.2)
    raise SystemExit(f"smoke: no {what} within {limit} s")


def stop(process, sig):
    if process.poll() is None:
        process.send_signal(sig)
    return process.wait(EXIT_LIMIT)


def shoot(folder, env):
    for old in folder.glob("*.png"):
        old.unlink()
    subprocess.run(["weston-screenshooter"], cwd=folder, env=env, check=True, timeout=20, stdout=subprocess.DEVNULL)
    return next(folder.glob("*.png"))


def colours(path):
    with Image.open(path) as image:
        assert image.size == (WIDTH, HEIGHT), image.size
        return len(image.convert("RGB").getcolors(WIDTH * HEIGHT))


def run(binary, keep):
    with tempfile.TemporaryDirectory() as runtime:
        folder = pathlib.Path(runtime)
        env = os.environ | {"XDG_RUNTIME_DIR": runtime, "WAYLAND_DISPLAY": SOCKET, "HARNESS_FRAMELOG": "1", "HELSINKING_START": "0,0"}
        weston = subprocess.Popen(
            ["weston", "--backend=headless", "--renderer=gl", f"--width={WIDTH}", f"--height={HEIGHT}",
             f"--socket={SOCKET}", "--idle-time=0", "--debug", "--shell=kiosk"],
            env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            wait_for("compositor", START_LIMIT, (folder / SOCKET).exists)
            game = subprocess.Popen([binary], env=env, stdout=subprocess.PIPE, text=True)

            def drawn():
                if game.poll() is not None:
                    raise SystemExit(f"smoke: game ended early with {game.returncode}")
                shot = shoot(folder, env)
                return shot if colours(shot) >= LEAST_COLOURS else None

            try:
                shot = wait_for("picture", START_LIMIT, drawn)
                if keep:
                    pathlib.Path(keep).write_bytes(shot.read_bytes())
            finally:
                code = stop(game, signal.SIGINT)
            if code != INTERRUPTED:
                raise SystemExit(f"smoke: game exited with {code}")
            frames = game.stdout.read().count("Frame shown")
        finally:
            stop(weston, signal.SIGTERM)
    print(f"smoke: game drew {frames} frames, then quit cleanly")


if __name__ == "__main__":
    run(sys.argv[1], sys.argv[2] if len(sys.argv) > 2 else None)
