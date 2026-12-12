import os
import tempfile
import unittest
from unittest.mock import patch

from audit import findings, private_display, speech, stable_window


def row(
    index, name, role="button", parent=0, states=("enabled", "focusable"), live=None
):
    return {
        "id": index,
        "name": name,
        "role": role,
        "parent": parent,
        "states": states,
        "control": True,
        "live": live,
    }


class AuditTest(unittest.TestCase):
    def test_focus_samples_need_the_same_window_geometry(self):
        client = {"address": "sample", "at": [2, 5], "size": [300, 180]}
        self.assertTrue(stable_window((client,), (client.copy(),)))
        for change in ({"address": "other"}, {"at": [3, 5]}, {"size": [320, 180]}):
            self.assertFalse(stable_window((client,), (client | change,)))
        self.assertFalse(stable_window((client,), None))

    def test_siblings_and_completed_cycle(self):
        rows = [row(1, "Save"), row(2, "Save"), row(3, "Save", parent=4), row(4, " ")]
        findings(rows, [1, 3], False)
        self.assertEqual(
            [r["issues"] for r in rows],
            [["duplicate sibling"], ["duplicate sibling"], [], ["unnamed"]],
        )
        findings(rows, [1, 3, 1], True)
        self.assertIn("outside Tab cycle", rows[1]["issues"])
        self.assertEqual(rows[2]["issues"], [])

    def test_unchecked_collapsed_and_unselected_are_valid_states(self):
        for role, state in [
            ("radio button", "checkable"),
            ("combo box", "expandable"),
            ("page tab", "selectable"),
        ]:
            rows = [
                row(1, "Choice", role, states=["enabled", "focusable", state]),
                row(2, "Other", role),
            ]
            findings(rows, [], False)
            self.assertEqual(rows[0]["issues"], [])
            self.assertEqual(rows[1]["issues"], ["missing " + state])

    def test_live_and_speech_evidence(self):
        rows = [
            row(1, "Copied", "alert", live="polite"),
            row(2, "Copying", "progress bar"),
        ]
        findings(rows, [], False)
        self.assertEqual([r["issues"] for r in rows], [[], ["review live"]])
        self.assertEqual(
            speech(["EVENT: object:state-changed:focused", "SPEECH OUTPUT: 'Save' {}"]),
            ["'Save'"],
        )

    def test_rejects_an_outer_socket_outside_the_private_session(self):
        with (
            tempfile.TemporaryDirectory() as root,
            patch.dict(
                os.environ,
                TS_ROOT=root,
                XDG_RUNTIME_DIR=root,
                OUTER_WAYLAND="/wayland-test",
            ),
            self.assertRaises(SystemExit),
        ):
            private_display()

    def test_dormant_windows_are_not_successful_captures(self):
        from sweep import captured

        data = {
            "rows": [dict(row(1, "Quick Search", "frame"), parent=None)],
            "errors": [],
            "trace": [None],
        }
        for name in ("search", "toast", "dock", "switcher"):
            self.assertFalse(captured(name, data))
        data["rows"].append(row(2, "Search", "entry", 1))
        self.assertTrue(captured("search", data))

    def test_switcher_checks_only_the_active_frame(self):
        from sweep import check_switcher

        dock = dict(row(1, "Applications", "frame"), issues=[])
        app = dict(row(2, "Text", parent=1), issues=[])
        frame = dict(row(3, "Switch windows", "frame"), issues=[])
        option = dict(row(4, "Text", "list item", 3, ["selectable"]), issues=[])
        data = {"rows": [dock, app, frame, option]}
        check_switcher(data)
        self.assertEqual(app["issues"], [])
        self.assertEqual(frame["issues"], ["expected one selected window"])
        frame["issues"].clear()
        option["states"].append("selected")
        check_switcher(data)
        self.assertEqual(frame["issues"], [])
        option["role"] = "button"
        check_switcher(data)
        self.assertIn("window lacks selection semantics", option["issues"])

    def test_delayed_speech_is_included_without_repeating_the_first_sample(self):
        from pathlib import Path

        from sweep import finish_speech

        with tempfile.TemporaryDirectory() as root:
            log = Path(root) / "log"
            log.write_text("before\nSPEECH OUTPUT: first\nSPEECH OUTPUT: second\n")
            path = Path(root) / "sample"
            path.write_text('{"speech":["first"]}')
            finish_speech(path, log, len("before\n"))
            self.assertEqual(path.read_text(), '{"speech": ["first", "second"]}')


if __name__ == "__main__":
    unittest.main()
