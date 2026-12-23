#!/usr/bin/env python3
"""Scrolls a real Lumen window and reports frame pacing, CPU time and memory.

Starts a headless Sway on the machine's GPU, so nothing appears on the desktop, opens the
`perf_bench::live::window` test in it and sends wheel and touchpad events through a Wayland
virtual pointer. Build the test binary first and pass it in:

    nix develop -c cargo test --release --locked --features frame-profile --no-run
    nix develop -c nix shell nixpkgs#sway-unwrapped -c \\
        python3 scripts/bench-live.py target/release/deps/lumen-<hash> --page home

`--input` picks a mouse wheel, a touchpad (`finger`) or a touchpad moving across a shelf
(`sideways`). `--hz` and `--size` set the virtual display. `--rest` waits at the end and
measures again, since Rune gives memory back after ten idle seconds.
"""

import argparse
import json
import os
import socket
import statistics
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path


class Pointer:
    """The few Wayland requests a virtual pointer needs, written by hand to avoid a dependency."""

    def __init__(self, path, size):
        self.sock = socket.socket(socket.AF_UNIX)
        self.sock.connect(str(path))
        self.size = size
        # wl_display.get_registry -> 2, wl_display.sync -> 3
        self.send(1, 1, struct.pack("<I", 2))
        self.send(1, 0, struct.pack("<I", 3))
        name = None
        for obj, op, body in self.events():
            if obj == 2 and op == 0:
                n, length = struct.unpack_from("<II", body)
                if body[8 : 7 + length] == b"zwlr_virtual_pointer_manager_v1":
                    name = n
            if obj == 3:
                break
        assert name is not None, "the compositor has no virtual pointer"
        iface = b"zwlr_virtual_pointer_manager_v1\0"
        self.send(2, 0, struct.pack("<II", name, len(iface)) + iface + struct.pack("<II", 1, 4))
        self.send(4, 0, struct.pack("<II", 0, 5))

    def send(self, obj, op, body=b""):
        self.sock.sendall(struct.pack("<II", obj, (8 + len(body)) << 16 | op) + body)

    def events(self):
        buf = b""
        while True:
            while len(buf) >= 8:
                obj, head = struct.unpack_from("<II", buf)
                if len(buf) < head >> 16:
                    break
                yield obj, head & 0xFFFF, buf[8 : head >> 16]
                buf = buf[head >> 16 :]
            buf += self.sock.recv(65536)

    @staticmethod
    def now():
        return int(time.monotonic() * 1000) & 0xFFFFFFFF

    def move(self, x, y):
        self.send(5, 1, struct.pack("<IIIII", self.now(), x, y, *self.size))
        self.send(5, 4)

    def notch(self, n):
        """One detent of a mouse wheel: 15 units, as libinput reports it."""
        self.send(5, 5, struct.pack("<I", 0))
        self.send(5, 7, struct.pack("<IIii", self.now(), 0, n * 15 * 256, n))
        self.send(5, 4)

    def finger(self, units, axis=0):
        self.send(5, 5, struct.pack("<I", 1))
        self.send(5, 3, struct.pack("<IIi", self.now(), axis, int(units * 256)))
        self.send(5, 4)

    def lift(self, axis=0):
        self.send(5, 5, struct.pack("<I", 1))
        self.send(5, 6, struct.pack("<II", self.now(), axis))
        self.send(5, 4)


def cpu_seconds(pid):
    fields = Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()
    return (int(fields[11]) + int(fields[12])) / os.sysconf("SC_CLK_TCK")


def memory(pid):
    out = {}
    for line in Path(f"/proc/{pid}/smaps_rollup").read_text().splitlines()[1:]:
        key, value = line.split(":")
        out[key] = int(value.split()[0]) / 1024
    out = {k: round(out[k], 1) for k in ("Rss", "Pss", "Pss_Anon", "Pss_File")}
    # Several descriptors share one GPU client, so take each client once.
    clients = {}
    for info in Path(f"/proc/{pid}/fdinfo").iterdir():
        try:
            text = info.read_text()
        except OSError:
            continue
        fields = dict(line.split(":", 1) for line in text.splitlines() if ":" in line)
        if "drm-client-id" in fields:
            clients[fields["drm-client-id"].strip()] = fields
    for kind in ("vram", "gtt"):
        used = sum(int(c.get(f"drm-memory-{kind}", "0").split()[0]) for c in clients.values())
        out[kind] = round(used / 1024, 1)
    return out


def pct(values, q):
    values = sorted(values)
    return values[min(len(values) - 1, int(len(values) * q))] if values else 0.0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    ap.add_argument("binary")
    ap.add_argument("--page", default="home", choices=["home", "library", "detail"])
    ap.add_argument("--hz", type=int, default=280)
    ap.add_argument("--size", default="2560x1440")
    ap.add_argument("--input", default="wheel", choices=["wheel", "finger", "sideways", "none"])
    ap.add_argument("--rest", type=float, default=0)
    ap.add_argument("--log", help="keep the frame log here")
    ap.add_argument("--shot", help="write a screenshot after scrolling (needs grim)")
    args = ap.parse_args()
    w, h = map(int, args.size.split("x"))

    tmp = Path(tempfile.mkdtemp(prefix="lumen-bench-"))
    print(tmp, file=sys.stderr)
    run = tmp / "run"
    run.mkdir(mode=0o700)
    (tmp / "sway").write_text(
        f"output * mode --custom {w}x{h}@{args.hz}Hz\n"
        "default_border none\nseat * hide_cursor 0\nfocus_follows_mouse yes\n"
    )
    env = dict(os.environ, XDG_RUNTIME_DIR=str(run), WLR_BACKENDS="headless", WLR_LIBINPUT_NO_DEVICES="1")
    for var in ("WAYLAND_DISPLAY", "DISPLAY", "SWAYSOCK", "HYPRLAND_INSTANCE_SIGNATURE"):
        env.pop(var, None)
    sway = subprocess.Popen(
        ["sway", "-c", str(tmp / "sway")], env=env, stdout=subprocess.DEVNULL, stderr=open(tmp / "sway.log", "w")
    )
    app = None
    try:
        display = None
        for _ in range(100):
            display = next((p for p in run.glob("wayland-*") if p.suffix != ".lock"), None)
            if display:
                break
            time.sleep(0.05)
        assert display, (tmp / "sway.log").read_text()
        pointer = Pointer(display, (w, h))

        log = Path(args.log) if args.log else tmp / "frames"
        (tmp / "home").mkdir()
        app_env = dict(
            env,
            WAYLAND_DISPLAY=display.name,
            RUNE_FRAME_LOG=str(log),
            LUMEN_BENCH_PAGE=args.page,
            LUMEN_THEME="Kornblume",
            LUMEN_MODE="dark",
            # As `mpv::prepare_process` does in the app. The test harness has threads already, so
            # it cannot.
            RUNE_SCROLL_PIXEL_SNAP=os.environ.get("RUNE_SCROLL_PIXEL_SNAP", "1"),
            HOME=str(tmp / "home"),
            # Test builds only keep artwork on disk when they are told where.
            LUMEN_BENCH_CACHE=str(tmp / "cache"),
        )
        app = subprocess.Popen(
            [args.binary, "perf_bench::live::window", "--exact", "--ignored", "--nocapture", "--test-threads=1"],
            env=app_env,
            stdout=subprocess.DEVNULL,
            stderr=open(tmp / "app.log", "w"),
        )
        time.sleep(4)
        assert app.poll() is None, (tmp / "app.log").read_text()
        pointer.move(w // 2, h * 3 // 4)
        time.sleep(1)
        report = {"page": args.page, "input": args.input, "hz": args.hz, "loaded": memory(app.pid)}

        idle = cpu_seconds(app.pid)
        time.sleep(2)
        report["idle_cpu_pct"] = round((cpu_seconds(app.pid) - idle) * 50, 2)

        cpu, start = cpu_seconds(app.pid), time.monotonic_ns()
        # Three passes down and up: the first finds artwork missing, the later ones find it warm.
        if args.input == "wheel":
            for _ in range(3):
                for direction in (1, -1):
                    for _ in range(24):
                        pointer.notch(direction)
                        time.sleep(0.07)
                    time.sleep(0.4)
        elif args.input in ("finger", "sideways"):
            axis = int(args.input == "sideways")
            for _ in range(3):
                for direction in (1, -1):
                    for _ in range(5):
                        for step in range(40):
                            pointer.finger(direction * 14 * (1 - abs(step - 20) / 22), axis)
                            time.sleep(0.007)
                        pointer.lift(axis)
                        time.sleep(0.3)
        stop = time.monotonic_ns()
        used = cpu_seconds(app.pid) - cpu
        if args.shot:
            subprocess.run(["grim", args.shot], env=dict(env, WAYLAND_DISPLAY=display.name), check=True)
        report["scrolled"] = memory(app.pid)

        frames = [json.loads(line) for line in log.read_text().splitlines()]
        frames = [f for f in frames if start <= f["t"] <= stop]
        if frames:
            budget = 1000 / args.hz
            gaps = [(b["t"] - a["t"]) / 1e6 for a, b in zip(frames, frames[1:]) if a["animating"]]
            totals = [f["total"] / 1e6 for f in frames]
            cpus = [f["cpu"] / 1e6 for f in frames]
            commits = [f for f in frames if f["why"]]
            report |= {
                "frames": len(frames),
                "fps": round(1000 / statistics.mean(gaps), 1),
                "gap_ms": {q: round(pct(gaps, v), 2) for q, v in (("p50", 0.5), ("p95", 0.95), ("p99", 0.99), ("max", 1))},
                "gaps_over_1.5": sum(g > 1.5 * budget for g in gaps),
                "gaps_over_8ms": sum(g > 8 for g in gaps),
                "gap_stdev": round(statistics.pstdev(gaps), 3),
                "total_ms": {q: round(pct(totals, v), 2) for q, v in (("p50", 0.5), ("p95", 0.95), ("p99", 0.99), ("max", 1))},
                "ui_cpu_ms_per_frame": round(statistics.mean(cpus), 3),
                "commits": len(commits),
                "whole_window_frames": sum(f["damage"] is None for f in frames),
            }
        report["cpu_s"] = round(used, 2)
        report["cpu_pct"] = round(used / ((stop - start) / 1e9) * 100, 1)
        if args.rest:
            time.sleep(args.rest)
            report["rested"] = memory(app.pid)
        print(json.dumps(report))
    finally:
        for child in (app, sway):
            if child and child.poll() is None:
                child.terminate()
                try:
                    child.wait(5)
                except subprocess.TimeoutExpired:
                    child.kill()


if __name__ == "__main__":
    main()
