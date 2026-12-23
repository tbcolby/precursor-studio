"""Renode capture sequence for Studio (not yet run).

Run from xous-dev-toolkit:
    python3 scripts/renode_capture.py --app studio --script ../precursor-studio/capture.py

Contract: run(ctl, outdir) -> number of failed steps. The app is already launched.
"""
import os


def run(ctl, outdir) -> int:
    failures = 0

    def shot(name):
        nonlocal failures
        if not ctl.try_screenshot(os.path.join(outdir, name)):
            failures += 1

    shot("01_beat.png")
    ctl.inject_key(" ")            # play the pattern
    ctl.sleep(3.0)
    shot("02_playing.png")
    ctl.timed_key("F2", after=1.0)
    shot("03_sound.png")
    ctl.timed_key("F3", after=1.0)
    shot("04_song.png")
    ctl.inject_key("0")            # the stage
    ctl.sleep(2.0)
    shot("05_stage.png")
    ctl.inject_key(" ")            # stop
    return failures
