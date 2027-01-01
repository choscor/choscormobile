---
name: verify-driver
description: Check a driver and how it handles its device, including hostile data and direct memory access. Use when adding or changing a driver, device registers, interrupts, DMA buffers, or code that reads data from a modem, Wi-Fi, Bluetooth, touch or storage chip, or when adding a phone model.
---

# Verify a driver

Treat everything a device sends as chosen by an attacker.

1. **Split it.** Decoding device data goes into a crate with `#![forbid(unsafe_code)]` that builds on a computer. Register access stays in the driver process, where `verify-unsafe-code` applies.
2. **Any bytes.** Prove that the decoder never panics or reads past the end:
   ```rust
   #[cfg(kani)]
   #[kani::proof]
   #[kani::unwind(65)]
   fn any_message_is_handled() {
       let bytes: [u8; 64] = kani::any();
       let length: usize = kani::any();
       kani::assume(length <= bytes.len());
       let result = decode(&bytes[..length]);
       kani::cover!(result.is_ok());
       kani::cover!(result.is_err());
   }
   ```
   ```sh
   cargo kani --manifest-path FOLDER/Cargo.toml --harness any_message_is_handled
   ```
   Read the output: Kani exits with 0 even if a cover is not satisfied. `evidence.sh` covers `kcore` only.
3. **Shared memory.** Copy a field once, then check and use the copy. The device can change it between two reads.
4. **Restart.** Use `verify-protocol` for start, stop, crash and restart.
5. **Plant faults.** Use `plant-a-fault` to remove a length check and a range check.

**Pass:** Kani says `SUCCESSFUL` with every cover satisfied, and both faults are `CAUGHT`.

Always report these, because no check exists for them:

- **Direct memory access.** No code here sets up a device memory filter (SMMU), so a device or driver that can start DMA can reach all memory. Check `git grep -il smmu -- kernel kcore` before repeating this.
- **The real device.** The simulator has no modem, Wi-Fi or Bluetooth chip, and no test runs on a phone yet.
- **Register addresses and bits.** Give the source, such as the chip manual and page, in the pull request.
