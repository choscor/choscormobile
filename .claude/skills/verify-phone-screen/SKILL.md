---
name: verify-phone-screen
description: Test the whole phone by touching its screen in the emulator, without tests that fail on slow machines. Use when adding or changing a phone test in sim.sh, or when one fails on GitHub but passes here.
---

# Verify the phone screen

1. Write the test as a function in `sim.sh` and add its name to `PHONE_TESTS`. GitHub deals the list out to several machines, so the test must pass alone: make every picture and disk it needs, and call `build_with_app FEATURE` first if it needs a special image.
2. Before each tap, wait for proof that the phone is ready for it: `wait_for_home`, `wait_for_lock`, `wait_for_picture` or `wait_for_line`. After the passcode, always `wait_for_home`. A fixed `sleep` is not proof. On a slow machine the tap is lost, and every later step fails.
3. Use `sleep "$SECONDS_TO_SETTLE"` only where the phone shows and logs nothing to wait for.
4. Run the test alone. `PLACE` is its position in `PHONE_TESTS`, counted from 0, and `COUNT` is the length of the list:

   ```sh
   SHARE=PLACE SHARES=COUNT ./sim.sh app
   ```

5. Run it again on a slow machine, made by sharing one processor with four busy programs (Linux):

   ```sh
   for _ in 1 2 3 4; do taskset -c 0 timeout 600 sh -c 'while :; do :; done' & done
   SHARE=PLACE SHARES=COUNT taskset -c 0 ./sim.sh app
   ```

6. Use `plant-a-fault` to see the test fail for the reason it exists.

**Pass:** steps 4 and 5 both end with the test's own `passed` line.

If a test fails only on GitHub, look for the first expected line missing from its log. The step before it usually came too early. Repeat step 5 to see the failure here before fixing it, and again after.
