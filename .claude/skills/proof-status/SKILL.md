---
name: proof-status
description: Report what is proved, tested, assumed or missing in this OS by running the tools. Use when asked whether something is safe, secure, correct, proved or verified, before saying any of those words, and when describing a kernel, driver or sandbox change in a pull request.
---

# Proof status

```sh
.claude/skills/proof-status/scripts/evidence.sh fast
.claude/skills/proof-status/scripts/evidence.sh design
.claude/skills/proof-status/scripts/evidence.sh proofs HARNESS
.claude/skills/proof-status/scripts/evidence.sh all
```

If it says the tools are missing, run `./prove.sh` once: it installs the pinned versions. `design` takes seconds. `fast` takes under a minute once built. `all` also runs every proof, which takes a few minutes: allow ten.

**Pass:** exit status 0. Any `FAILED`, `VACUOUS` or `UNKNOWN` line is a fail.

| Word | What you may say |
|---|---|
| `DESIGN` | Proved for any number of processes, about the description in `proofs/` |
| `PROVED` | Proved for this function of the code that runs, for up to 256 processes, endpoints and rights per process, and 65,535 pages, if its caller meets the conditions in its `requires` |
| `BOUNDED` | Holds for every input the harness allows, at the printed `SIZES` only |
| `VACUOUS` | Nothing. The tool passed, but the case it is about never happens |
| `TESTED` | Worked in the cases that ran |
| `ASSUMED` | Trusted without evidence |
| `NONE`, `NOT RUN`, `UNKNOWN` | Nothing |

- Run it now, on this commit. Never reuse an older result or write the status into a file.
- Say "proved" only for a `DESIGN`, `PROVED` or `BOUNDED` line, with its limit in the same sentence. For `DESIGN`: "the design is proved". For `PROVED`: what its `ensures` says, and that the unsafe kernel code calling it is only tested. For `BOUNDED`: the sizes.
- A `DESIGN` or `PROVED` line also passed a probe for conditions that contradict each other. It doesn't show that the rule says what we meant.
- `no cover` means nothing shows that the proof applies to anything. Use `plant-a-fault` on it before relying on it.
- Report `ASSUMED` and `NONE` lines along with the good news.
- "100%" means every state of the written rules at those limits, if the assumptions hold. It never means the phone has no faults.
