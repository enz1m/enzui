# Desktop accessibility sweep

Run only on a disposable desktop with synthetic content. The JSON includes names,
window titles, state, geometry, action names and speech, which can contain private
information. Do not use a personal profile. The probe does not query text values
or save screenshots.

Start the desktop under the workspace test-session helper. Both the outer Wayland
socket and the inner compositor must belong to this session. Use an English
profile, one monitor, the session's AT-SPI registry, pyatspi and GLib. Enable
IsEnabled and ScreenReaderEnabled on org.a11y.Status and launch Orca with
`--debug-file` before the apps. For a nested compositor set OUTER_WAYLAND to
the parent socket and leave WAYLAND_DISPLAY pointing to the child. Build the
workspace virtual keyboard fixture that accepts d, u and s steps. Supply absolute
paths. For focus-pixel sampling install Pillow and grim, set
ENZUI_HYPR_CONTROL_BIN and pass the actual output scale.

```sh
python3 audit.py --app enzimos-settings --tabs 90 --vkey "$VKEY" --orca "$LOG" > page.json
python3 sweep.py apps settings --bin "$BIN" --vkey "$VKEY" --out "$OUT" --orca "$LOG" --scale 1.25 --pixels
python3 sweep.py shell --bin "$BIN" --vkey "$VKEY" --out "$OUT" --orca "$LOG"
python3 -m unittest
```

The bin directory holds the executables listed in sweep.py or wrappers that
exec them. Run apps and Settings with no unrelated apps open. Set
ENZUI_SYSTEM_SETTINGS_DEMO=1 to exercise system categories without services.
The Googlebook category needs supporting hardware. Check each resulting frame
title. For the Shell pass, leave two ordinary windows open for Alt+Tab, enable
the dock and use a managed desktop for notifications. Run the separate `lock`
group last in a session that will be torn down immediately. It launches and
terminates the staged lock client. A failed launch, missing tree, fallback to
Appearance or rejected notification makes the driver exit unsuccessfully.
Inspect the Shell frame names because a shortcut that did nothing can still
leave a valid bar tree. Use an empty output directory per run.

The probe visits every exposed window of matching applications. IDs are local
to a snapshot. The trace contains the initial tree indices reached by Tab and
null for unresolved steps. Reverse records the final Shift+Tab destination.
Only a closed cycle can flag skipped stops. Composite controls can instead use
arrow keys, and editors or terminals can legitimately consume Tab. Recheck
stalls and skipped controls manually. A changing or virtualized tree can
invalidate a reference. Repeat with a longer settle time for slow loaders.

The pixel check compares the incoming control's bounds plus a small halo before
and after the key. It skips moved or resized windows and retries an unchanged crop after 450 ms. Motion can mask missing
focus and an unchanged crop needs inspection. Missing live attributes are a
review prompt. An adapter may emit announcements without these attributes.
Only Orca SPEECH OUTPUT lines count as speech evidence. The log may lag and
include transitions between apps. Speech synthesis and audio delivery are
outside the probe.
