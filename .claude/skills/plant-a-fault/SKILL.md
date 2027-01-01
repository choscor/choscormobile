---
name: plant-a-fault
description: Show that a test, proof or check really notices the fault it exists for, by breaking the code in a throwaway copy. Use after adding or changing any test, proof, invariant or boot check, and when a check has never been seen to fail.
---

# Plant a fault

```sh
.claude/skills/plant-a-fault/scripts/plant.sh FILE SED_EXPRESSION EXPECTED_REGEX COMMAND...
```

```sh
.claude/skills/plant-a-fault/scripts/plant.sh kernel/src/board.rs \
    's/0x8400_0008/0x8400_0000/' 'boot FAILED' ./sim.sh test
```

The command runs twice in a copy, without and with the fault. Your files don't change.

**Pass:** `CAUGHT`, exit status 0.

- `MISSED`: the check is too weak. Strengthen it, or show that the fault can't change behaviour. Otherwise report the line as assumed.
- `INVALID`: the trial shows nothing. Fix the expression, the regex or the command, and run it again.
- Plant the fault the check is named after, in the code it protects, not in the check itself.
- Make `EXPECTED_REGEX` match the failing check's own message, so that an unrelated failure doesn't count.
- For a fault that hangs, put `timeout SECONDS` before the command, with enough time for a full build, and expect `exit status 124`. `sim.sh` has its own limit.
- One fault per trial, and one trial at a time.
