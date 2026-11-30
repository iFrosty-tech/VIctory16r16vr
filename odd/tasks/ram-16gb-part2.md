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
- [x] **T18.2** S1,S2 · Run 21: run 20's conditions with `VICTORY_CARD_AWAKE=0` (the recommendation after `ram-16gb.md` L125: the card-awake thread was one of the six threads that met id 834). No source change. Done (L4): the reset comes later, but at the same point of loading.
- [x] **T18.3** S2 · Run 22, an attribution run (`ram-16gb.md` T2.1's first half, never made so far: no run log has a `memory map (` line): run 20's conditions plus `VICTORY_MEMORY_MAP=2` (a walk every ~10 s, about 1 s each) and `VICTORY_MEMORY_CATEGORIES=1`. It says what holds the ~23 GB of private bytes and the working set in the draw-time wave before the reset: the title's memory or ours, and which of ours. No source change. Done (L5).
- [x] **T18.4** S2 · Run 23, the player's configuration: as run 22 but without the debug layer and DRED (`-LowRam` alone leaves both out). It says whether the reset stays in the configuration a 16 GB player runs, and what the debug layer costs in RAM (map against map). No source change. Done (L6).
- [x] **T18.5** S2 · Run 24: run 23 plus `VICTORY_RESIDENCY=1` (`ram-16gb.md` T2.2's first item): the opt-in residency path, with the bury lag at 16 instead of 64 and 128 MiB of spare scratch. No source change. Done (L7): **no reset; the world drawn for 3.7 min.**
- [x] **T18.6** S2 · Run 25: run 24 with `VICTORY_BURY_LAG=16` alone in place of `VICTORY_RESIDENCY=1`, to tell which part of the residency path carries run 24. No source change. Done (L8): it holds too.
- [x] **T19.1** S2 · The bury lag is 16 by default where little RAM limits the budgets (`host.rs`, `bury_lag_default`), with or without `VICTORY_RESIDENCY=1`; 64 elsewhere, pinned. `VICTORY_BURY_LAG` still wins. Docs: `docs/memory.md`, `residency.rs`'s module doc. RED `little_ram_buries_lists_16_submissions_late` 64 ≠ 16, `enough_ram_buries_lists_64_submissions_late` passed (old behaviour pinned); GREEN. Risk: item 4 (lifetime of what a submission let go, and of a run list's allocator and upload memory, against work in flight); independent verifier: code passes, one doc blocker fixed (L10). Route: inline. Run: run 26, a long one (15 min) on the new default with no switch: no device loss (L11). Commits: `9daa4ca`, `35bb55d`.
- [x] **T18.7** S2 · Run 27: run 26 with `VICTORY_PACE=0` (every T17 brake off), 10 minutes. No source change. Done (L12): it holds, and play draws 2.7 times faster.
- [ ] **T18.8** S2 · Run 28: run 26 with only the two brakes that make the title's threads wait off, `VICTORY_PACE_FLOOR=0` (T17.10) and `VICTORY_PACE_SUBMIT=0` (T17.9); the band and the other brakes stay. 10 minutes. No source change.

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
- **L4** (2026-11-30) **Run 21** (`run21-awake-off\`, build `e9c600c`, run 20's conditions plus `VICTORY_CARD_AWAKE=0` and `VICTORY_KEYS=15:Enter`; started 21:32:58Z, ended 21:34:43Z, `exit=0`, no watchdog).
  - **The unattended A worked:** the world pack opened at 21:33:14.51Z, 16.5 s after the start (the press at 15 s of input time, about 16 s of run time). The loading files then opened at the same offsets as in run 20, to within 0.03 s, up to `story000.rpf` at 15.75 s.
  - **The device was removed at 21:34:38.65Z, 84.1 s after the world pack** (runs 14–20: 53.7–60.3 s). Id 834 came on ten threads: `victory-submit` at 37.46Z first, `victory-gpu-heartbeat` at 37.52Z, then eight `victory-list-*` threads within 0.4 ms at 37.96Z; the removal 1.2 s after the first. No `Map` of ours failed. No heartbeat waited 500 ms or more. The end: `no host list for a state prelude; device removed`.
  - **Loading was slower, not the reset later in loading.** The pressure trace from the world pack (`trace_table.py`): the draw-time wave (requested pipelines 19–51 per 2 s, host textures +1.1–1.4 GB, copies +0.7–1.0 GB, uploads up to 1.2 GB, host lists 755 → 1,440) runs at 43–49 s in run 20 and at 72–76 s in run 21. The reset follows the wave's start by 10 s in run 20 and 12 s in run 21. The card at lower clocks (no card-awake thread) makes the title's loading slower; the reset stays tied to the same point.
  - A17 figures: least free RAM 0 MB (trace); free RAM under 1 GiB from about 76 s; peak private 23.7 GB (run 20: 24.7); peak working set 12.1 GB; paging peak 242,251 faults in 250 ms; commit headroom never under 16.4 GB. Floor from 21:34:28.68Z (74.2 s) to the end.
  - **Reading:** `VICTORY_CARD_AWAKE` is not the cause and not a fix; it only sets how fast loading goes. The reset comes about 10 s after the world's first draws make their copies, with free RAM near zero and paging at its peak, in every run. Which memory the working set holds then has never been measured: no run had a memory map.
  - **Decision (A1):** next, run 22 as T18.3 (attribution), at run 20's conditions (card-awake back on, the launcher's default), with the unattended A.
- **L5** (2026-11-30) **Run 22, attribution** (`run22-attribution\`, build `e9c600c`, run 20's conditions plus `VICTORY_MEMORY_MAP=2`, `VICTORY_MEMORY_CATEGORIES=1` and the unattended A; started 21:36:29Z, ended 21:38:00Z, `exit=0`). World pack at 16.4 s; device removed 68.5 s after it (the walks, 0.3–0.5 s each, slow loading). The draw-time wave starts at 59.7 s, 8.8 s before the removal, as in runs 20 and 21. Id 834 on `victory-submit`, `victory-card-awake` and `victory-gpu-heartbeat` within 10 ms, 0.9 s before the removal.
  - **The last walk** (59.0 s after the world pack, just before the wave; committed, then in physical memory):

    | Kind | Committed | In memory |
    |------|-----------|-----------|
    | the title's heaps | 4,628 MB | 1,557 MB |
    | views of the title's pages | 6,515 MB | 2,210 MB |
    | the title's page pool (mapped) | 6,236 MB | 0 MB |
    | process heap segments | 2,842 MB | 2,831 MB |
    | write-combined (upload memory; also card memory the CPU maps) | 5,537 MB | 1,907 MB |
    | other private, 1 MB and more | 1,711 MB | 1,670 MB |
    | other private, under 1 MB | 69 MB | 64 MB |
    | files and mappings at host addresses (from 52 s: a 6,236 MB view of the page pool) | 6,407 MB | 586 MB |
    | programs and libraries | 364 MB | 198 MB |

    In memory: about 3.8 GB is the title's (heaps and views) and about 6.7 GB ours (process heap, write-combined, other private, programs), of a working set of about 11 GB.
  - Of the process heap, our own Rust allocations are 1,350 MB (`memory, what holds it`); the other ~1.5 GB are the runtime's, the driver's and the debug layer's. It grew from 1,229 to 2,842 MB from 42 s to 59 s, +960 MB in the last 10 s.
  - Write-combined allocations: 42 of 64 MB (2,688 MB) and 41 of 32 MB (1,265 MB) lead. The texture pool's 64 MB heaps are in the card's memory (`pool.rs:702-709`, `D3D12_HEAP_TYPE_DEFAULT`) and not in the address space; the staging pool is 4 of them (256 MB). The rest is likely windows in card memory the CPU maps (2,048 MB, `ram-16gb.md` T6.2) and send memory; the walk cannot tell RAM from card memory the CPU maps, so "in memory" there is not RAM alone.
  - **In the wave the PC's memory shared with the card climbs from 1.5 to 3.76 GB in 8 s** (budget 7.48 GB), while the card's own memory goes from 3.6 to 9.0 GB of 15.6. The trace's producers then: copies 693 + 614 MB per 2 s (bytes of the PC's memory taken for new copies, `shadow::took`, which counts a card-only window's first send through upload memory), upload buffers 580 + 658 MB, host textures 1.1 GB (card memory).
  - Host lists: 1,378 alive at the end (543 buried, 82 idle, 753 elsewhere); 48,717 calls summed over each alive list's largest recording, against 4,849 at the start.
  - **Reading:** at the reset our own memory in RAM (about 6.7 GB, plus the shared memory pinned for the card) is larger than the title's (about 3.8 GB). The wave adds about 2.2 GB of shared memory in 8 s, from upload memory for copies and lists, while the card's own memory has some 6.5 GB of room. That makes upload memory the first lever to measure: where the card memory the CPU maps is supported, it could take those bytes instead of RAM.
  - **Debug layer, checked:** runs 1 (release, no debug layer, no DRED) and 2 (diag, DRED, no debug layer) of 2026-11-27 were removed too, 93.6 and 84.9 s after their world pack (older code). So the debug layer is not the cause; what it costs in RAM is not known, and every run since run 3 had it.
  - **Decision (A1):** run 23 (T18.4) in the player's configuration first, then a run with the send memory in the card (`VICTORY_SEND_BAR=1`, an existing switch), before any code.
- **L6** (2026-11-30) **Run 23, the player's configuration** (`run23-player\`, build `e9c600c`, `-LowRam -Build diag` with no debug layer and no DRED, the walks of run 22, the unattended A; started 21:40:41Z, ended 21:42:12Z, `exit=0`). World pack at 17.1 s; device removed 69.9 s after it (`host GPU device removed after 1 submissions sent ahead`, 0x887A0007). The draw-time wave starts at 59.8 s, 10 s before. So the reset stays in the configuration a 16 GB player runs, at the same point of loading as with the debug layer (run 22: 68.5 s, wave at 59.7 s).
  - Last walk, 58.4 s after the world pack, against run 22's (in memory): process heap 2,508 MB (2,831), write-combined 1,552 (1,907), other private of 1 MB and more 1,026 (1,670), under 1 MB 1 (64); the title's heaps 1,574 (1,557) and views 2,629 (2,210). Our own Rust allocations 1,250 MB (1,350).
  - So the debug layer and DRED cost about 1.4 GB of RAM at that point; without them the system gives the room to the title's pages (+0.4 GB of views in memory), and the reset comes at the same point.
  - A17 figures: least free RAM 227 MB; peak private 22.2 GB; peak working set 12.7 GB; paging peak 325,320 faults in 250 ms; shared memory 1.15 GB before the wave, 3.63 GB at the end; card memory 10.0 GB at most.
  - **Decision (A1):** before code, one more existing switch, `VICTORY_RESIDENCY=1` (run 24, T18.5), because it shortens the bury lag that keeps 543 lists and their memory alive in run 22. Meanwhile T19.1 is written (not built while a run is on: a build takes several GB of RAM).
- **L7** (2026-11-30) **Run 24: the first run that gets through the burst** (`run24-residency\`, build `e9c600c`, run 23 plus `VICTORY_RESIDENCY=1`; started 21:43:18Z, ended by the watchdog at 21:48:18Z, no device removal, 0 `ERROR` lines).
  - The log: `host RAM budgets: ... limited=true residency=true physical_total_mib=16287`. What the switch changes on this PC: the bury lag 16 instead of 64 (`host.rs`, `bury_lag_default`); 128 MiB of spare scratch instead of 1 GiB (`spare_limit_for`); the staging pool trimmed under pressure (`pool.rs:52`); below 3 GiB free (out above 5 GiB) texture prefetch at 64 MiB a frame and idle upload storage let go (`residency::refresh`; the pressure line came at 21:44:28.6Z, 53.7 s after the world pack); admission by commit headroom (never short here: 14.8 GB at least).
  - World pack at 16.4 s. The draw-time wave came at 63.5–65.5 s after it, as in every run (host textures +1.15 GB, copies +0.66 GB, uploads +1.0 GB in 2 s, requested pipelines 45 and 81), and free RAM fell to 559 MB. The run went on to 283.9 s after the world pack, in Floor almost all of it, with free RAM 181–1,509 MB, and drew the world at 1.2–3.3 fps (302–833 ms a frame), as this fork does on a larger PC (`docs/README-fxceless.md`: 190–450 ms).
  - Host lists: 1,070–1,200 alive, 126–213 of them buried (run 22: 1,378 and 543). List scratch alive 73–190 MB.
  - A17 figures: least free RAM 181 MB; peak private 25.3 GB; peak working set 12.6 GB; card memory up to 12.3 GB; shared up to 4.4 GB; paging peak 315,285 faults in 250 ms; made in the run: DirectStorage 12.9 GB, host textures 7.5 GB, uploads 8.9 GB.
  - **Reading:** with the same build and the same wave, the residency path keeps the device. Free RAM goes as low as in the runs that reset, so it is not the lowest point that matters. The likeliest part is the bury lag: it keeps about 400 fewer lists buried, each holding its allocator, its upload memory and what it retired, for 48 submissions less. `bury_lag_default`'s own comment says the smaller PC keeps 64 "until a run shows 16 holds without device losses": run 24 is one such run, in the player's configuration.
  - **Decision (A1):** run 25 (T18.6) with `VICTORY_BURY_LAG=16` alone. If it holds, the change is to make 16 the default where little RAM limits the budgets; if not, the other parts of the residency path are tried one by one.
- **L8** (2026-11-30) **Run 25** (`run25-bury16\`, build `e9c600c`, run 24 with `VICTORY_BURY_LAG=16` in place of `VICTORY_RESIDENCY=1`; the log: `limited=true residency=false`; started 21:48:34Z, ended by the watchdog at 21:53:35Z, no device removal, 0 `ERROR` lines). World pack at 17.2 s. The draw-time wave came later than usual, at 75.9–77.9 s after it (host textures +1.5 GB, copies +1.5 GB, uploads +1.25 GB in 4 s, requested pipelines 45 and 187), free RAM down to 458 MB at 85.9 s, and the run went on to 284.0 s after the world pack, drawing the world at 0.4–3.1 fps. Host lists 1,000–1,170 alive, 86–189 buried. Least free RAM 234 MB; peak private 27.0 GB; card memory up to 13.0 GB; shared up to 4.9 GB.
  - **Reading:** the bury lag alone carries run 24's result: 2 of 2 runs at 16 went through the wave, against 10 of 10 at 64 (runs 14–23). Neither had a device loss in about four minutes of the world drawn. That is the condition `bury_lag_default` named for a smaller PC ("until a run shows 16 holds without device losses"), met twice.
  - **Decision (A1):** T19.1, make 16 the default where little RAM limits the budgets. The spare scratch stays 1 GiB (run 25 did not need 128 MiB). Then run 26, longer, to look for device losses in play.
- **L9** (2026-11-30) T19.1 built inline. Checks: the two tests (RED 64 ≠ 16, then GREEN); `cargo test --locked -p victory-gpu --no-fail-fast`: 557 passed, 1 failed (the known `views_are_made_beside_the_heap_and_copied_in`), 36 ignored; clippy `-D warnings`, plain and `--all-features`: 0; rustfmt: `residency.rs` 7 diffs as at the base, none on changed lines, `host.rs` none on changed lines; `xtask` `documented_switches_are_read`: ok (`VICTORY_BURY_LAG` is now in `docs/memory.md`).
- **L10** (2026-11-30) **T19.1's independent verifier** (read-only, no build, as run 26 was on): the code passes. `bury_lag()` has four readers: `retire` and `retire_resource` test only `== 0`; `bury` drops retired objects; `land` keeps the newest landed flights. Flights land only after their fence shows the card finished them (settle `host.rs:6498-6503`, relay `:4505-4506`), so the lag is a safety margin on top of a correct reset, not what makes it correct; nothing else sizes itself by it (`late_most` counts flights in the air; the present uses `FINISHED` with no lag). Every `retire` caller lets go of objects lists and slots still hold or of ones nothing holds.
  - **Blocker (doc), fixed:** `Deferred::landed`'s comment said "64 flights"; now "64 flights, 16 where little RAM limits the budgets". Recheck: no other text gives the old value.
  - **Advisory, fixed:** the buried range in the comment and `docs/memory.md` is now 90–210 (runs 24 and 25 logged 86–213).
  - **Advisories, kept:** at about 30 submissions a frame (`awake.rs`), 16 is half a frame, against two frames for 64. `retire` counts work queued for preparation but not lists still being recorded or submissions held at a fence wait; no list was found that names a retired object without holding it, so this narrows the margin only. A failed `SetEventOnCompletion` in settle lands flights anyway (base behaviour; the lag is then the only guard). Long runs are the check: run 26.
- **L11** (2026-11-30) **Run 26, 15 minutes on T19.1's default** (`run26-long\`, build `9daa4ca`, the player's configuration with no switch of ours but the unattended A; started 21:58:14Z, world pack at 16.5 s, ended by the watchdog at 22:13:15Z after 884.7 s of the world; no device removal, 0 `ERROR` lines).
  - **The harness:** at about 22:04Z Claude Code stopped the background command that had launched the run, "because the system is running low on memory". Only its wrapper went: the script, its watchdog and the game ran on, and the run ended as planned. A run fills the RAM by design, so this may come again; `CLAUDE_CODE_DISABLE_BG_SHELL_PRESSURE_REAP=1` in Claude Code's environment turns that off (the user's to set). The command was not started again.
  - The world streamed all along: DirectStorage 35.4 GB, textures picked by index 13.1 GB, copies made 24.1 GB, requested pipelines 1,043. In the Floor band from the wave to the end; least free RAM 16 MB.
  - Every minute (from the world pack): private 20.6 → 26.4 (106 s) → 28.2 (286 s) → 30.3 GB (647 s), then flat to the end; commit headroom 19.4 → 9.4 GB (least 9.05 GB); the card's memory 10.2 → 14.3 GB of a budget that fell to 15.0 GB (95 %); shared 3.0 → 6.7 GB of 7.48 (then 6.4). Host textures alive 5.4 → 8.8 GB; copies alive 2.3 → 4.2 GB (of them 2.9 GB windows outside buffers). Host lists 1,040–1,180, buried 32–223.
  - Frame time in play (from 120 s): median 190 ms (p25 160, p75 343), as this fork draws on a larger PC (190–450 ms).
  - **Reading:** with the bury lag at 16 the run reached play and held 15 minutes, with every memory figure flat over its last 4 minutes. A17 is met on this PC. Against A1: no device loss and no 1455, frame time as the fork's; but the working set peaked at 13.0 GB (A1: ~11 GB), and the card's memory (95 %) and the shared memory (86–90 % of its budget) are near their limits, which a longer or more varied run could cross.
  - The process band stayed in Floor through play (free RAM under 1 GiB), so every T17 brake stays on in play: the floor stall (up to 500 ms a second per thread, 6 lines), 16 lists in the air, no new heap pass copies, no new textures picked by index. With the bury lag doing what the brakes did not (L2), whether they still help is open.
  - **Decision (A1):** run 27, as run 26 with `VICTORY_PACE=0` (every T17 behaviour off), 10 minutes: does the burst still pass without the brakes, and does play draw faster.
- **L12** (2026-11-30) **Run 27, every T17 behaviour off** (`run27-pace-off\`, build `9daa4ca`, run 26 plus `VICTORY_PACE=0`, 10 minutes; started 22:14:35Z, world pack at 16.9 s, ended by the watchdog at 22:24:36Z; no device removal, 0 `ERROR` lines).
  - The wave came at 108–124 s after the world pack (host textures +1.2 GB, copies +0.9 GB, uploads +1.3 GB in 2 s; host lists 658 → 1,066), with free RAM 438–510 MB, and the run went on for 8 more minutes.
  - **Frame time in play, 120–580 s after the world pack:** median 110 ms (p25 107, p75 128), against run 26's 303 ms (p25 188, p75 453) over the same window: 2.7 times faster.
  - Memory: least free RAM 9 MB; peak private 29.3 GB (run 26: 30.7); peak working set 12.3 GB (13.0); card memory up to 13.9 GB (14.3); **shared up to 7.43 GB of its 7.48 GB budget** (run 26: 7.14); commit headroom never under 10.7 GB.
  - **Reading:** on this PC the band stays in Floor all through play, so with the brakes on the title's threads wait in play as in loading. Without them the burst still passes (1 of 1; the bury lag carries it, L8) and play is 2.7 times faster. The margin is thin either way: the shared memory touched its budget here.
  - **Decision (A1):** before changing a default, run 28 turns off only the two brakes that make the title's threads wait (T17.10's floor stall and T17.9's lists in the air); the band, and the brakes that hold back our own copies and textures and DirectStorage, stay. If that gives run 27's frame time and holds, those two are the change.
