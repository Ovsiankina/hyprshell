# Issues

## The lock keeps its countdown after faillock was cleared

Open. Seen on David's own session on 2026-12-29.

**What happens:** after three wrong passwords the lock counts down ten minutes
(`too many tries`). `faillock --user <user> --reset` from a TTY unblocks the
account at once, but the lock takes no key until its own countdown is over.

**Seen:** wrong passwords at 09:09:14, 09:09:20 and 09:09:29. The record was
cleared at 09:15:45 and was empty, and the lock was still counting after that.

**Cause:** `Lock::verdict` (`hyprshell-core/src/lock/mod.rs`) turns the seconds
left into a fixed `Warn::Wait(until)`. `Lock::key` drops every key while
`waiting()` holds, and nothing reads `/run/faillock/<user>` again before `until`.

**Wanted:** the countdown ends when the record no longer blocks the account.
The record is a file, so it can be watched while the countdown runs, without
polling. PAM still decides about every password: this only lets keys in again.

**Until then:** wait for the countdown. Do not kill the lock: the session stays
locked, and Hyprland shows its own screen for a dead lock.
