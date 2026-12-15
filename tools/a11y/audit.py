"""Audit visible AT-SPI trees on a disposable Wayland desktop."""

import argparse
import json
import os
import subprocess
import time
from collections import Counter
from pathlib import Path

CONTROLS = {
    "button",
    "push button",
    "toggle button",
    "radio button",
    "check box",
    "check menu item",
    "radio menu item",
    "combo box",
    "slider",
    "spin button",
    "entry",
    "password text",
    "page tab",
    "link",
    "menu item",
    "progress bar",
}


def findings(rows, trace, complete):
    counts = Counter((r["parent"], r["role"], r["name"]) for r in rows if r["control"])
    for r in rows:
        role, states = r["role"], set(r["states"])
        issues = r["issues"] = []
        if not r["control"]:
            continue
        if not r["name"].strip() and role not in {
            "alert",
            "status bar",
            "notification",
        }:
            issues.append("unnamed")
        elif counts[r["parent"], role, r["name"]] > 1:
            issues.append("duplicate sibling")
        if role in {"unknown", "invalid", "filler", "label", "panel"}:
            issues.append("review role")
        if (
            role in {"check box", "radio button", "check menu item", "radio menu item"}
            and "checkable" not in states
        ):
            issues.append("missing checkable")
        if role == "combo box" and "expandable" not in states:
            issues.append("missing expandable")
        if role == "page tab" and "enabled" in states and "selectable" not in states:
            issues.append("missing selectable")
        if role in {"progress bar", "notification", "alert", "status bar"} and r[
            "live"
        ] in {None, "off"}:
            issues.append("review live")
        if "enabled" in states and role not in {
            "progress bar",
            "notification",
            "alert",
            "status bar",
        }:
            if "focusable" not in states:
                issues.append("not focusable")
            elif complete and r["id"] not in trace:
                issues.append("outside Tab cycle")


def speech(lines):
    return [
        s.split("SPEECH OUTPUT: ", 1)[1].split(" {", 1)[0].strip()
        for s in lines
        if "SPEECH OUTPUT: " in s
    ]


def private_display():
    root = os.environ.get("TS_ROOT")
    display = os.environ.get("OUTER_WAYLAND") or os.environ.get("WAYLAND_DISPLAY")
    if root and display:
        socket = Path(os.environ["XDG_RUNTIME_DIR"]) / display
        if socket.is_socket() and socket.resolve().is_relative_to(Path(root).resolve()):
            return display
    raise SystemExit("Input requires a Wayland socket inside the private test session")


def stable_window(before, after):
    return bool(
        before
        and after
        and all(before[0][key] == after[0][key] for key in ("address", "at", "size"))
    )


def audit(args):
    import pyatspi as spi
    from gi.repository import GLib

    rows, errors, nodes = [], [], {}
    context = GLib.MainContext.default()

    def settle(delay):
        end = time.monotonic() + delay
        while time.monotonic() < end:
            while context.pending():
                context.iteration(False)
            time.sleep(0.005)

    def visit(node, parent):
        try:
            role = node.getRoleName()
            states = [spi.stateToString(s) for s in node.getState().getStates()]
            attrs = dict(a.split(":", 1) for a in node.getAttributes() if ":" in a)
            index = len(rows)
            action = node.queryAction() if "Action" in node.get_interfaces() else None
            actions = (
                [action.getName(i) for i in range(action.nActions)] if action else []
            )
            control = (
                role in CONTROLS | {"notification", "alert", "status bar"}
                or bool(actions)
                or ("focusable" in states and role not in {"frame", "window", "dialog"})
            )
            rect = (
                list(node.queryComponent().getExtents(spi.WINDOW_COORDS))
                if "Component" in node.get_interfaces()
                else None
            )
            rows.append(
                {
                    "id": index,
                    "parent": parent,
                    "role": role,
                    "name": node.name or "",
                    "states": states,
                    "rect": rect,
                    "control": control,
                    "actions": actions,
                    "live": attrs.get("live") or attrs.get("container-live"),
                }
            )
            nodes[node] = index
            for child in node:
                visit(child, index)
        except (
            GLib.Error,
            LookupError,
            RuntimeError,
            AttributeError,
            NotImplementedError,
        ) as exc:
            errors.append(str(exc))

    gained = []

    def focus_changed(event):
        if event.detail1 and event.source in nodes:
            gained.append(nodes[event.source])

    spi.Registry.registerEventListener(focus_changed, "object:state-changed:focused")
    desktop = spi.Registry.getDesktop(0)
    settle(0.1)
    for app in desktop:
        if args.exclude_shell and app.name == "enzimos-shell":
            continue
        if app.name != "orca" and (not args.app or args.app == app.name):
            visit(app, None)

    def focus():
        if gained:
            return gained[-1]
        for node, index in nodes.items():
            try:
                if node.getState().contains(spi.STATE_FOCUSED):
                    return index
            except (
                GLib.Error,
                LookupError,
                RuntimeError,
                AttributeError,
                NotImplementedError,
            ) as exc:
                errors.append(str(exc))
        return None

    def frame():
        if not args.pixels:
            return None
        import io

        from PIL import Image

        ctl = os.environ["ENZUI_HYPR_CONTROL_BIN"]
        client = json.loads(subprocess.check_output([ctl, "-j", "activewindow"]))
        if "at" not in client:
            return None
        raw = subprocess.check_output(["grim", "-t", "ppm", "-"], env=env)
        return client, Image.open(io.BytesIO(raw)).convert("RGB")

    def tab(back=False):
        gained.clear()
        keys = ["d:42", "u:42"] + (["d:42"] if back else [])
        keys += ["d:15", "u:15"] + (["u:42"] if back else [])
        subprocess.run([args.vkey, *keys], env=env, check=True, timeout=3)
        settle(args.delay)
        return focus()

    env = dict(os.environ)
    objects = {index: node for node, index in nodes.items()}
    trace = []
    complete = False
    if args.tabs:
        env["WAYLAND_DISPLAY"] = private_display()
        before = frame()
        for step in range(args.tabs):
            current = tab()
            trace.append(current)
            if (
                args.pixels
                and current is not None
                and (len(trace) == 1 or current != trace[-2])
            ):
                after = frame()
                row = rows[current]
                try:
                    row["rect"] = list(
                        objects[current].queryComponent().getExtents(spi.WINDOW_COORDS)
                    )
                except (
                    GLib.Error,
                    LookupError,
                    RuntimeError,
                    AttributeError,
                    NotImplementedError,
                ):
                    row["rect"] = None
                if stable_window(before, after) and row["rect"]:
                    from PIL import ImageChops

                    x, y, w, h = row["rect"]
                    left, top = [round(v * args.scale) for v in after[0]["at"]]
                    box = (left + x - 4, top + y - 4, left + x + w + 4, top + y + h + 4)
                    if (
                        w > 0
                        and h > 0
                        and box[0] >= left - 4
                        and box[1] >= top - 4
                        and box[2] <= left + after[0]["size"][0] * args.scale + 4
                        and box[3] <= top + after[0]["size"][1] * args.scale + 4
                    ):
                        diff = ImageChops.difference(
                            before[1].crop(box), after[1].crop(box)
                        )
                        if diff.getbbox():
                            row.setdefault("paint", []).append(True)
                        else:
                            # Focus events can precede the frame with the ring.
                            settle(0.45)
                            after = frame()
                            if stable_window(before, after) and focus() == current:
                                late = ImageChops.difference(
                                    before[1].crop(box), after[1].crop(box)
                                )
                                row.setdefault("paint", []).append(bool(late.getbbox()))
                before = after
            if len(trace) >= 9 and trace[-9:] == [current] * 9:
                break
            if (
                len(trace) >= 3
                and current is not None
                and current == trace[0]
                and len(set(trace)) > 1
                and None not in trace
            ):
                complete = True
                break
    back = tab(True) if trace else None
    if not rows:
        errors.append("No matching AT-SPI application")
    findings(rows, trace, complete)

    def window(index):
        while index is not None and rows[index]["role"] not in {
            "frame",
            "window",
            "dialog",
        }:
            index = rows[index]["parent"]
        return index

    visited = {window(i) for i in trace if i is not None}
    for r in rows:
        if window(r["id"]) not in visited and "outside Tab cycle" in r["issues"]:
            r["issues"].remove("outside Tab cycle")
    if complete and back is not None and back != trace[-2]:
        rows[trace[-1]]["issues"].append("reverse Tab mismatch")
    if len(trace) >= 9 and trace[-1] is not None and len(set(trace[-9:])) == 1:
        rows[trace[-1]]["issues"].append("possible focus trap")
    for row in rows:
        if row.get("paint") and not any(row["paint"]) and len(set(trace)) > 1:
            row["issues"].append("no focus pixel change")
    settle(0.75)
    log = Path(args.orca) if args.orca else None
    spoken = []
    if log and log.exists():
        with log.open("rb") as stream:
            stream.seek(args.offset)
            spoken = speech(stream.read().decode(errors="replace").splitlines())
    print(
        json.dumps(
            {
                "rows": rows,
                "trace": trace,
                "cycle": complete,
                "reverse": back,
                "stalled": len(trace) >= 9
                and len(set(trace[-9:])) == 1
                and trace[-1] is not None,
                "speech": spoken,
                "errors": sorted(set(errors)),
            },
            ensure_ascii=False,
        )
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app")
    parser.add_argument("--exclude-shell", action="store_true")
    parser.add_argument("--tabs", type=int, default=0)
    parser.add_argument("--vkey", default="./vkey")
    parser.add_argument("--delay", type=float, default=0.12)
    parser.add_argument("--pixels", action="store_true")
    parser.add_argument("--scale", type=float, default=1)
    parser.add_argument("--orca")
    parser.add_argument("--offset", type=int, default=0)
    audit(parser.parse_args())
