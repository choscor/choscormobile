---
name: measure-speed-and-power
description: Measure a change's effect on size, instructions, boot, message speed and battery, and say honestly what the numbers mean. Use when changing code for speed or power, touching a path that runs on every kernel call, touch or frame, adding a timer or wake-up, or claiming that something is fast, small or good for battery.
---

# Measure speed and power

1. Measure the version before your change, then your change, in the same folder:
   ```sh
   git stash
   ./sim.sh measure
   git stash pop
   ./sim.sh measure
   ```
   If the change is already committed, use `git switch --detach` to the earlier commit for the first run, then switch back.
2. Read the "Repeatable" part. Each changed number shows `(+N since last run)`.

**Pass:** you can explain every changed repeatable number, and the change you claim is there. `measure` itself fails only if the system doesn't boot or report, so exit status 0 says nothing about speed.

| Number | You may say |
|---|---|
| Lines, bytes, instructions | Exactly this much more or less. Instructions are not processor cycles |
| Times in the emulator | Nothing about a phone. Compare only on the same computer |
| Battery, heat, real speed | Nothing. They need a phone and a power meter, and no such test exists |

- For a new path, add its measurement first. Follow the `METRIC` lines in `git grep -n METRIC -- kernel user`, and use the median, 99th percentile and worst case.
- To see that a measurement works, add a loop to the path and check that its number rises.
- No check counts idle wake-ups. For a new timer or repeated wake-up, say what starts it, what stops it, and how often it runs while the screen is off.
- There is no limit on size. Report growth; don't fail on it.
