"""Renode capture sequence for Cron Explainer.

Run from xous-dev-toolkit:
    python3 scripts/renode_capture.py --app cron --script ../precursor-cron/capture.py

Contract: run(ctl, outdir) -> number of failed steps. The app is already launched.
Not yet run: no Renode in the authoring environment.
"""
import os


def run(ctl, outdir) -> int:
    failures = 0

    def shot(name):
        nonlocal failures
        if not ctl.try_screenshot(os.path.join(outdir, name)):
            failures += 1

    shot("01_input.png")
    ctl.inject_line("*/15 9-17 * * mon-fri")  # types the text and presses Enter
    ctl.sleep(1.0)
    shot("02_result.png")
    ctl.timed_key("BackSpace", after=1.0)  # back to the input screen
    ctl.timed_key("F1", after=1.0)  # samples
    ctl.timed_key("Down", after=1.0)
    ctl.timed_key("Down", after=1.0)
    shot("03_samples.png")
    ctl.timed_key("BackSpace", after=1.0)
    ctl.timed_key("F2", after=1.0)  # syntax reference
    shot("04_syntax.png")
    ctl.timed_key("BackSpace", after=1.0)
    return failures
