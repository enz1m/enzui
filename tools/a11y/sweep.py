"""Walk a prepared nested desktop with the probe in audit.py."""

import argparse
import json
import os
import subprocess
import sys
import time
from pathlib import Path

from audit import private_display, speech

APPS = [
    "enzim-files",
    "enzim-text",
    "enzim-terminal",
    "enzim-mail",
    "enzim-music",
    "enzim-photos",
    "enzim-calendar",
    "enzim-calculator",
    "enzim-store",
    "enzim-task-manager",
]
PAGES = [
    "appearance",
    "shell",
    "windows",
    "quick-search",
    "notifications",
    "capture",
    "network",
    "bluetooth",
    "phone",
    "remote",
    "display",
    "sound",
    "power",
    "googlebook",
    "input",
    "keyboard",
    "controllers",
    "accessibility",
    "printers",
    "thunderbolt",
    "disks",
    "datetime",
    "developer",
    "updates",
    "backups",
    "ai",
    "agents",
    "users",
    "privacy-security",
    "apps",
    "about",
]
CHORDS = {
    "launcher": 30,
    "search": 57,
    "controls": 46,
    "notifications": 49,
    "overview": 32,
}


def captured(name, data):
    rows = data["rows"]
    frames = [r for r in rows if r["role"] in {"frame", "window", "dialog"}]
    if data["errors"] or not frames:
        return False
    if name.startswith("settings-") and name != "settings-appearance":
        return not any("Appearance" in r["name"] for r in frames)
    if name == "toast":
        return any("Download complete" in r["name"] for r in rows)
    if name == "dock":
        return any(i is not None for i in data["trace"])
    expected = {
        "launcher": {"Quick Search", "Applications"},
        "search": {"Quick Search"},
        "controls": {"Control Center"},
        "notifications": {"Notifications"},
        "overview": {"Desktops"},
        "switcher": {"Switch windows", "Applications"},
        "switched": {"Switch windows", "Applications"},
        "lock": {"Screen locked"},
    }
    if name not in expected:
        return True
    parents = {r["parent"] for r in rows}
    return any(
        r["name"] in expected[name]
        and r["id"] in parents
        and (
            name not in {"launcher", "switcher", "switched"}
            or r["name"] != "Applications"
            or r["id"] == frames[-1]["id"]
        )
        for r in frames
    )


def check_switcher(data):
    rows = data["rows"]
    frame = next((r for r in reversed(rows) if r["role"] == "frame"), None)
    if not frame or frame["name"] not in {"Applications", "Switch windows"}:
        return
    ids = {frame["id"]}
    choices = []
    for row in rows:
        if row["parent"] in ids:
            ids.add(row["id"])
            if row["role"] in {"button", "list item"}:
                choices.append(row)
    for row in choices:
        if row["role"] != "list item" or "selectable" not in row["states"]:
            row["issues"].append("window lacks selection semantics")
    if (
        choices
        and all("selectable" in row["states"] for row in choices)
        and sum("selected" in row["states"] for row in choices) != 1
    ):
        frame["issues"].append("expected one selected window")


def finish_speech(path, log, offset):
    if not log or not path.is_file():
        return
    with log.open("rb") as stream:
        stream.seek(offset)
        data = json.loads(path.read_text())
        data["speech"] = speech(stream.read().decode(errors="replace").splitlines())
        path.write_text(json.dumps(data, ensure_ascii=False))


def run(args):
    env = dict(os.environ, WAYLAND_DISPLAY=private_display())
    args.out.mkdir(mode=0o700, parents=True, exist_ok=True)
    failed = []

    def mark():
        return args.orca.stat().st_size if args.orca else 0

    def scan(name, offset, *extra, tabs=None):
        cmd = [
            sys.executable,
            str(Path(__file__).with_name("audit.py")),
            "--tabs",
            str(args.tabs if tabs is None else tabs),
            "--vkey",
            str(args.vkey),
            "--scale",
            str(args.scale),
            *extra,
        ]
        if args.orca:
            cmd.extend(["--orca", str(args.orca), "--offset", str(offset)])
        if args.pixels and tabs != 0:
            cmd.append("--pixels")
        print(name, flush=True)
        try:
            result = subprocess.run(
                cmd, check=True, stdout=subprocess.PIPE, timeout=max(90, 3 * args.tabs)
            )
            data = json.loads(result.stdout)
            if name in {"switcher", "switched"}:
                check_switcher(data)
            (args.out / (name + ".json")).write_text(
                json.dumps(data, ensure_ascii=False)
            )
            if not captured(name, data):
                failed.append(name)
        except (subprocess.SubprocessError, ValueError) as error:
            print(error, file=sys.stderr)
            failed.append(name)

    def launch(binary, name, *extra, page=None):
        child_env = dict(os.environ)
        if page:
            child_env["ENZUI_SETTINGS_PAGE"] = page
        with (args.out / (name + ".log")).open("w") as log:
            offset = mark()
            try:
                child = subprocess.Popen(
                    [args.bin / binary],
                    env=child_env,
                    stdout=log,
                    stderr=subprocess.STDOUT,
                )
            except OSError as error:
                print(error, file=sys.stderr)
                failed.append(name)
                return
            try:
                time.sleep(args.settle)
                if child.poll() is None:
                    scan(name, offset, *extra)
                else:
                    failed.append(name)
            finally:
                if child.poll() is None:
                    child.terminate()
                    try:
                        child.wait(timeout=4)
                    except subprocess.TimeoutExpired:
                        child.kill()
                        child.wait()

    def keys(*steps):
        return subprocess.Popen([args.vkey, "d:42", "u:42", *steps], env=env)

    if "apps" in args.groups:
        for app in APPS:
            launch(app, app, "--exclude-shell")
    if "settings" in args.groups:
        for page in PAGES:
            route = (
                "privacy-security/disk-unlock" if page == "privacy-security" else page
            )
            launch(
                "enzimos-settings",
                "settings-" + page,
                "--app",
                "enzimos-settings",
                page=route,
            )
    if "shell" in args.groups:
        shell = ["--app", "enzimos-shell"]
        scan("bar", mark(), *shell, tabs=0)
        offset = mark()
        keys("d:125", "d:56", "d:32", "u:32", "u:56", "u:125").wait(timeout=4)
        time.sleep(1)
        scan("dock", offset, *shell, tabs=min(args.tabs, 12))
        keys("d:1", "u:1").wait(timeout=4)
        time.sleep(0.6)
        offset = mark()
        notice = subprocess.run(
            [
                "gdbus",
                "call",
                "--session",
                "--dest",
                "org.freedesktop.Notifications",
                "--object-path",
                "/org/freedesktop/Notifications",
                "--method",
                "org.freedesktop.Notifications.Notify",
                "Audit",
                "0",
                "",
                "Download complete",
                "Example document",
                "[]",
                "{}",
                "3500",
            ],
            check=False,
        )
        if notice.returncode:
            failed.append("toast")
        else:
            time.sleep(1)
            scan("toast", offset, *shell, tabs=0)
            time.sleep(3)
            finish_speech(args.out / "toast.json", args.orca, offset)
        for name, key in CHORDS.items():
            offset = mark()
            keys("d:125", f"d:{key}", f"u:{key}", "u:125").wait(timeout=4)
            time.sleep(1)
            scan(name, offset, *shell, tabs=min(args.tabs, 32))
            keys("d:1", "u:1").wait(timeout=4)
            time.sleep(0.6)
        offset = mark()
        held = keys("d:56", "d:15", "u:15", "s:2500", "d:15", "u:15", "s:3500", "u:56")
        time.sleep(0.75)
        scan("switcher", offset, *shell, tabs=0)
        time.sleep(1.2)
        scan("switched", offset, *shell, tabs=0)
        held.wait(timeout=7)
        finish_speech(args.out / "switched.json", args.orca, offset)
    if "lock" in args.groups:
        launch("enzimos-lock", "lock", "--exclude-shell")
    if failed:
        sys.exit("Incomplete captures: " + ", ".join(failed))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "groups", nargs="+", choices=["apps", "settings", "shell", "lock"]
    )
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--bin", type=Path, required=True)
    parser.add_argument("--orca", type=Path)
    parser.add_argument("--vkey", type=Path, required=True)
    parser.add_argument("--tabs", type=int, default=90)
    parser.add_argument("--settle", type=float, default=2.5)
    parser.add_argument("--scale", type=float, default=1)
    parser.add_argument("--pixels", action="store_true")
    run(parser.parse_args())
