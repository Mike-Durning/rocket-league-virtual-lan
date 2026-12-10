"""Validate the observations read from the test canvas through Codex Browser Use."""
import json
import math
import time


def read_capture(path, description, after=0):
    deadline = time.monotonic() + 180
    while time.monotonic() < deadline:
        if path.is_file() and 0 < path.stat().st_size <= 128 * 1024:
            try:
                events = json.loads(path.read_text(encoding="utf-8-sig"))
            except json.JSONDecodeError:
                pass  # The driver may still be writing this snapshot.
            else:
                if not isinstance(events, list) or len(events) > 256:
                    raise ValueError("Expected a bounded list of rendered observations")
                if len(events) > after:
                    return events
        time.sleep(.15)
    raise TimeoutError(f"Expected {description} in {path.name}")


def verify_reload(events, original, swapped):
    sequence = iter(events)

    def expect(label, predicate):
        for event in sequence:
            if predicate(event):
                return event
        raise ValueError("Missing browser observation: " + label)

    first = expect("initial navigation", lambda e: e.get("kind") == "layout" and e.get("order") == original)
    epoch = first["epoch"]
    for target in ("nav.settings", "appearance.order", "appearance.order.play.down"):
        expect("trusted click on " + target, lambda e: e.get("kind") == "pointer"
               and e.get("target") == target and e.get("epoch") == epoch
               and all(isinstance(e.get(k), (float, int)) and math.isfinite(e[k]) for k in ("x", "y")))
    expect("updated navigation", lambda e: e.get("kind") == "layout" and e.get("epoch") == epoch
           and e.get("order") == swapped)
    reloaded = expect("updated navigation in a new document", lambda e: e.get("kind") == "layout"
                      and e.get("epoch") and e["epoch"] != epoch and e.get("order") == swapped)
    return reloaded["epoch"]
