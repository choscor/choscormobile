---
name: proof-status
description: Report what is proved, tested, assumed or missing in this OS by running the tools. Use when asked whether something is safe, secure, correct, proved or verified, before saying any of those words, and when describing a kernel, driver or sandbox change in a pull request.
---

# Proof status

```sh
.claude/skills/proof-status/scripts/evidence.sh fast
.claude/skills/proof-status/scripts/evidence.sh proofs HARNESS
.claude/skills/proof-status/scripts/evidence.sh all
```

`fast` takes under a minute once built. `all` also runs every proof, which takes many minutes: give it a 60-minute limit and run it in the background.

**Pass:** exit status 0. Any `FAILED`, `VACUOUS` or `UNKNOWN` line is a fail.

| Word | What you may say |
|---|---|
| `BOUNDED` | Holds for every input the harness allows, at the printed `SIZES` only |
| `VACUOUS` | Nothing. The tool passed, but a `kani::cover!` was never reached |
| `TESTED` | Worked in the cases that ran |
| `ASSUMED` | Trusted without evidence |
| `NONE`, `NOT RUN`, `UNKNOWN` | Nothing |

- Run it now, on this commit. Never reuse an older result or write the status into a file.
- Say "proved" only for a `BOUNDED` line, with its sizes in the same sentence. Nothing here is proved for every size.
- `no cover` means nothing shows that the proof applies to anything. Use `plant-a-fault` on it before relying on it.
- Report `ASSUMED` and `NONE` lines along with the good news.
- "100%" means every state of the written rules at those sizes, if the assumptions hold. It never means the phone has no faults.
