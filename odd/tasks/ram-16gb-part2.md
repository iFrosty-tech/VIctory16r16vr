# Feature: lower the RAM a run needs to 16 GB (part 2, autonomous)

Objective: the goal of `odd/tasks/ram-16gb.md` (its S1, A1, A17), continued without waiting for the user's go: runs are launched and read by the agent, and every choice is logged here. That document is frozen at its L126; its specs, assumptions and task IDs stay valid and are cited as `ram-16gb.md` S#/A#/T#/L#.
Branch: `feat/ram-16gb-part2`, from `feat/t17-12-map-log` at `3d5aedf` · Delivery: work-unit commits on this branch; no merge, push or PR (the user's decisions) · Test runner: `cargo test --locked -p <crate>` (`--features diagnostics` for diag-only code), `cargo clippy --locked -D warnings`, `cargo fmt --check` on new lines only. Known failure at base: `descriptor::host::tests::views_are_made_beside_the_heap_and_copied_in` (`ram-16gb.md` L118).

## Specs

- **S1** The user's request, verbatim (2026-11-30): "Vorrei che da questo momento in poi facessi tutte le prove dei run in autonomia. Tanto una volta avviato il gioco basta premere A appena il gioco lo richiede. Ti chiedo questo perché vorrei che d'ora in poi lavorassi in maniera più autonoma senza aspettare le mie conferme, anche perché adesso è notte e vorrei che tu andassi avanti in autonomia. E quindi creati un nuovo ramo in cui vai avanti con i task rimanenti e non ti fermare finché puoi. registra tutte le scelte che prendi in un nuovo file markdown, anche perché quello relativo al task di 16 giga comincia a essere molto grosso e non va bene. Quindi partiamo da un nuovo file markdown in cui lì ci appuntiamo i task aperti rimanenti più le varie loggate che da adesso in poi esegui. Come ti dicevo, vai avanti in maniera autonoma anche nei vari run."
- **S2** The goal stays `ram-16gb.md` S1 ("Possiamo lavorare sull obbiettivo di abbassare la ram necessaria a 16GB"), read by its A1 and, for each run, A17 (a run gets through the loading burst with no device reset and reaches play).
- **A1 (assumption)** S1 is read as:
  - runs no longer wait for a go: the agent checks that the PC is free, launches, reads and logs each run;
  - A is pressed by the diagnostics-only `VICTORY_KEYS` switch (`Enter` is A on the stand-in pad, and also presses A on a real first pad, `gameinput.rs:1196-1205`), not by a person;
  - code changes follow the ODD rules of `ram-16gb.md` (one behaviour per sub-task, only where little RAM limits the budgets, a switch of its own, tests first, a commit of its own);
  - still the user's, and not done here: merge, push or PR; restoring `TdrDelay` (10 s since `ram-16gb.md` L113); the Series S profile as a default (D1); T13.1's integration (it raised RAM, `ram-16gb.md` L72); anything that needs admin rights or a reboot.
- **A2 (assumption)** A run that does not reset is ended by a watchdog after 300 s from its start, so an unattended run cannot keep the PC busy; a run that survives gets a longer run next.

## Tasks

Route for all: inline (no Writer trigger: one agent, one unit at a time). Risk lines per `ram-16gb.md`'s list.

### Carried over as done (built, integrated and run; not re-opened)
- [x] T17.1 trace, T17.2 heartbeat, T17.3 band, T17.5, T17.6, T17.8, T17.9, T17.10 brakes, T17.11 margin: on `main` since `c810935` (pre-rewrite hash), run in runs 14–20 (`ram-16gb.md` L91, L111–L113, L120, L125). They act as built; L2 below shows they do not move the reset relative to loading.
- [x] T17.12, T17.13: `7094598`, `e9c600c` (`ram-16gb.md` L118, L123).

### Open, carried over from `ram-16gb.md` (unchanged scope; see that document)
- [ ] T2.1 baseline, T2.2 A/B with existing switches (measurement runs).
- [ ] T5.3 allocators by size class, T5.4 one slab for per-list budget buffers.
- [ ] T6.4 own view of windows in the page pool (optional).
- [ ] T7.3, T7.4 (parked: staging small at the reset).
- [ ] T8 no CPU zero-fill of fresh GPU-only resources.
- [ ] T10.2 ageing of early pipeline keys; T11.2 file-backed shader store; T12.2 compact library save (item 1: persisted formats).
- [ ] T13.1 pooled upload chunks: the user's decision (A1).
- [ ] T14.2 `-LowRam` sets the remaining switches.
- [ ] T15 memory-by-address arenas (ray tracing only).
- [ ] T17.4, T17.7: set aside by the data (`ram-16gb.md` L93).

### New
- [x] **T18.1** S1,A1,A2 · Unattended runs: a run script (copy of run 20's) that presses A with `VICTORY_KEYS`, ends a run with no reset after 300 s, and a reading of every run relative to the A press (L2). No source change. Risk: none.
- [ ] **T18.2** S1,S2 · Run 21: run 20's conditions with `VICTORY_CARD_AWAKE=0` (the recommendation after `ram-16gb.md` L125: the card-awake thread was one of the six threads that met id 834). No source change.

## Log

- **L1** (2026-11-30, night) The user's request, verbatim: see S1.
- **L2** (2026-11-30) **The reset follows the A press by a nearly fixed time; the brakes do not move it.** The first world pack (`core_restofworld001.rpf`) opens 13.6–40.4 s after a run's start, which varies with when the user pressed A; from it, `shared_minigame000.rpf` opens 15.27 s later in all seven runs, so loading after A is deterministic. Read from each run's log and `start.txt`:

  | Run | Brakes | Start → first world pack | World pack → device removed |
  |-----|--------|--------------------------|-----------------------------|
  | 14 | no (wave A) | 17.3 s | 57.3 s |
  | 15 | no (fixed pagefile) | 13.6 s | 58.1 s |
  | 16 | yes | 40.4 s | 57.9 s |
  | 17 | yes, Series S | 32.5 s | 65.6 s |
  | 18 | yes, TdrDelay 10 s | 32.8 s | 59.5 s |
  | 19 | yes, T17.12 | 17.4 s | 60.3 s |
  | 20 | yes, T17.13 | 21.2 s | 53.7 s |

  - **Correction to `ram-16gb.md` L111 and L112:** run 16's later reset (1 min 38 s against run 15's 1:11.7) came from a later A press (40.4 s against 13.6 s), not from the brakes. Measured from the world pack, Series X runs reset after 53.7–60.3 s with or without the brakes; Series S about 6 s later.
  - That the world pack's open follows the A press is an inference (its delay varies, everything after it is fixed), not logged.
  - So the reset comes at a point of loading, about 54–60 s in, whatever the brakes did to the RAM curves before it.
- **L3** (2026-11-30) Decisions at the start (A1):
  - Branch `feat/ram-16gb-part2` from `feat/t17-12-map-log` (`3d5aedf`), because T17.12 and T17.13 are not on `main` yet; merging stays the user's.
  - This document replaces `ram-16gb.md` for new entries (the user: that one "comincia a essere molto grosso"); that one gets a last entry, L126, pointing here.
  - Receipt-driven review: off (`gentle-ai review mode status`: off, decided by global), so no review lifecycle; checks per task as in `ram-16gb.md`.
  - Conditions checked: pagefile fixed at 40,960 MB (`AutomaticManagedPagefile` False), `TdrDelay` 10, 12.2 GB free, last boot 2026-11-29 18:00, no `victory.exe`, `typeperf.exe`, cargo or rustc running. Diag build `target\diag\victory.exe` from `e9c600c` (20:07 local); only `odd/` changed since.
  - A press: `VICTORY_KEYS=15:Enter`. Its clock starts at the first input poll (`gameinput.rs:1250-1283`, about 1 s after the start); the earliest manual press was about 13 s after the start (run 15), so the prompt is up by then. A run whose world pack has not opened by 30 s is ended and retried with a later press.
