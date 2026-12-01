# Feature: lower the RAM a run needs to 16 GB

Objective: make a Series X run fit a PC with 16 GB of RAM (target: i9-9900K, RX 6800 16 GB VRAM, Windows 11, pagefile 24 GB system-managed).
Branch: `main` (was `feat/ram-16gb` until 2026-11-30; origin is now iFrosty-tech/VIctory16r16vr) · Delivery: `ask-on-risk` (forecast ~1,800 authored lines > 400); no PR and no push until the user says so, chain strategy deferred to then (L10) · Test runner: `cargo test --locked -p <crate>` (`--features diagnostics` for `copystat`), `cargo clippy --locked`, `cargo fmt --check` (the base is not rustfmt-clean: check only new lines). Known failure at base: `descriptor::host::tests::views_are_made_beside_the_heap_and_copied_in` (L9).
Status: **Frozen at L126; continued in `odd/tasks/ram-16gb-part2.md` and `odd/tasks/ram-16gb-part3.md`, where every task left open here was closed (L127).** T1, T3 (T3.1–T3.4), T4 (T4.1–T4.3), T6.1, T6.3, T5.1, T5.2, T6.5–T6.7, T10.1 and T14.1 done and committed locally (L10, L14, L16–L24, L30, L32, L37, L44). Runs 7 and 7b (L45, L46): T5 did not move the reset (7b at `f6a6cb3`: 1 min 21 s); the merge adds about 1.2 GB of host textures, earlier. T7 re-scoped (L47): host textures are in VRAM (commit only), so the next lever is the host copies of title memory in the burst's last step. T7.1 (map) and T7.2 (card-only windows, `dab512f`) are done (L48, L58); run 10 reset at 1 min 14 s (L59). ReBAR is now on: run 11 reset at 1 min 28 s (L61). Wave 1 done (L62–L72): T6.2, T9, T11.1, T12.1, T13.2–T13.4, T16.1 and T16.2 committed on `feat/ram-16gb` (HEAD `c8c0c18`), each verified; T13.1 built but not integrated (it raises RAM on this driver), waiting for the user's decision. Run 12 reset at 1 min 12.6 s (L73), run 13 (Series S, no mapped windows) at 1 min 11 s (L75): the burst decides the reset. T17 (burst pacing, S10) is planned with 10 sub-tasks (T17.1–T17.10) plus the user's no-code decisions D5 and D6; the user gave the go for T17's code on 2026-11-28 (L77). Wave A is built, verified and integrated on `feat/ram-16gb` (HEAD `e776763`, L90): T17.1 trace, T17.2 heartbeat (a 4-byte copy per beat, L81), T17.3 band (Floor on levels only, L85). Run 14 (L91) reset at 1 min 14.6 s with commit at its limit; run 15 (D6, fixed 40,960 MB pagefile, L92) reset at 1 min 11.7 s with 14.5 GB of commit left, and the heartbeat stalled 4.5 s before the loss: physical RAM, not commit, is the leading hypothesis. Wave B (L93–L110) is built, verified, corrected and integrated on `feat/ram-16gb` (HEAD `c810935`, 15 commits over `e776763`): T17.11 trend exit margin, T17.6 heap pass 0 in Floor, T17.9 lists in the air, T17.5 textures picked by index, T17.8 DirectStorage admission, T17.10 floor stall; T17.4 and T17.7 set aside by the data. Seam check clean; diag build at `c810935`. Run 16 (L111) reset at 1 min 38.0 s: the brakes cut the burst by 20–55 % but a draw-time wave in Floor precedes the loss. Run 17 (L112, the Series S profile with the brakes, D1) reset at 1 min 38.0 s too, with more free RAM left, and the card stayed hung while free RAM recovered. Run 18 (L113, D5: TdrDelay 10 s) reset at 1 min 32.2 s, 3.0 s after the card stopped, as with the 2 s default: the reset does not wait for TdrDelay, so it is not a stall on paging that more time would let finish. The kernel reports (L114) show no dump for any run, while real TDRs on this PC write 0x141 dumps; the debug layer's "Kernel memory failure" is id 834, a Map that returned E_OUTOFMEMORY, three times right before each removal. Next: the user's decision; recommended a diag-only line for every failed Map and the debug messages logged when they happen; the user restores TdrDelay.

## Specs

- **S1** Goal, verbatim: "Possiamo lavorare sull obbiettivo di abbassare la ram necessaria a 16GB"
- **S2** Analysis, verbatim: "analizza con attenzione il codice trova tutti i punti in cui possiamo ottimizzare la gestione della memoria" (result: L2).
- **S3** Tracking, verbatim: "crea un task ODD per tracciare il compito" (this document plus the Engram mirror `odd/ram-16gb/tasks`).
- **S4** Gate, verbatim: "una volta tracciato il compito, quando siamo pronti possiamo iniziare con lo sviluppo. Ti darò poi io il via."
- **S5** Splitting, verbatim: "se pensi che uno dei task debba essere suddiviso in piu sotto task odd fallo" (applied: L5).
- **S6** Device-reset plan (`odd/reports/gpu-device-reset-16gb.md`), step 3, verbatim: "Correggere la perdita più grossa. Le copie delle finestre (let_go_idle, shadow.rs:3066) sono passate da 22 MB a 3,4 GB in pochi secondi, e la pulizia ne ha liberate 0, ignorando il limite di 256 MiB. Prima misuro cosa le tiene in vita (le 657 command list "sepolte", gli slot dei descrittori), poi correggo."
- **S7** Parallel work, verbatim: "se possiamo parallelizzare il lavoro, ti consento di far eseguire fino ad un massimo di 4 agenti in contemporanea qual ora servisse"; then the go for step 4 of the plan (T4.1, T4.2), verbatim: "Sì, parti col punto 4 in parallelo".
- **A5 (assumption)** T4.2 names no number: where little RAM limits the budgets, DirectStorage starts at most 4 workers (as `victory warm`, L19); elsewhere unchanged. `VICTORY_RESIDENCY_LIMITED=0` gives the A/B.
- **S8** T6.6 decision, verbatim (option chosen: "Tetto per passata (Consigliato)"; option text: "Solo con poca RAM: ogni passata crea al massimo N MB di copie nuove, quasi zero quando la RAM è in zona High; gli slot rimandati restano nulli e vengono ritentati alla passata dopo. Non libera niente, quindi nessun rischio di page fault. Costo: durante il caricamento uno shader che legge uno slot rimandato vede zeri (geometria o pixel sbagliati per un po'; in rari casi un blocco). Circa 150 righe più test, più un piccolo rilascio anticipato degli aggiornamenti nelle liste (C).").
- **A6 (assumption)** S8 names no N. Where little RAM limits the budgets, the new copy bytes a heap buffer pass may make: 256 MiB in the Calm band, 128 MiB in Watch, 32 MiB in High (the trickle); `VICTORY_HEAP_PASS_MB=<n>` sets n MiB in every band, `0` no cap; elsewhere no cap, as today.
- **A7 (assumption)** T5.1 and T5.2 name no RAM gate. As A4 sets for new automatic low-RAM behaviour, both apply only where little RAM limits the budgets (`residency::limited_host_ram()`). Elsewhere today's pool and parking stay, pinned by tests. `VICTORY_RESIDENCY_LIMITED=0` gives the A/B; `VICTORY_LIST_POOL=0` keeps its meaning.
- **S9** Parallel wave, verbatim: "vorrei mettere a lavoro più agenti possibili in parallelo per traguardare quanti più obiettivi possibili, più task quindi possibili dell'ODD relativo alla RAM 16 giga" (wave 1 chosen: L62).
- **A8 (assumption, L62)** T6.2 names a range ("2–3 GB"). Where little RAM limits the budgets and the card memory the CPU maps is supported, `VICTORY_WINDOWS_BAR_MB` defaults to 2048 (run 11's value). A value the user sets wins (`0`: none). Windows go there first. Card-only windows (T7.2) stay the fallback when it refuses. Elsewhere unchanged.
- **A9 (assumption, L62)** T13.1 names no chunk size. Where little RAM limits the budgets, per-copy upload buffers are cut from pooled 4 MiB chunks. A copy larger than a chunk keeps a buffer of its own. Elsewhere unchanged.
- **A10 (assumption, L62)** T13.3 names no idle time or size. Where little RAM limits the budgets, the relay and card read-back fetch buffers are let go after 2 s unused, as T5.1. Elsewhere unchanged.
- **A11 (assumption, L62)** T12.1 and T11.1 name no gate or floor. Where little RAM limits the budgets:
  - the library is saved when the workers drain (at most once every 20 s, as today) and at exit, not after each pipeline;
  - DXIL is dropped after a drain only when a shader cache folder exists to read it back from.

  Elsewhere unchanged. T13.2 and T13.4 also apply only where little RAM limits the budgets (as A7).
- **A12 (assumption, L67)** T13.2's shared zero buffer grows to the largest part ever filled and never shrinks (the verifier: 256 MiB for one 8192² RGBA8 level, kept for the whole run). Where little RAM limits the budgets, a fill whose largest part needs more than 16 MiB keeps a buffer of its own, as before, so the shared one holds at most 16 MiB.
- **S10** Burst pacing (T17), verbatim: "visto che da quanto ho capito regolare il ritmo del burst è fondamentale al fine di poter avviare il gioco, direi di creare un sottotask ODD molto dettagliato per questo punto. Dobbiamo trovare in tutte le maniere un modo per poter sistemare questo problema." (L74, L76)
- **A13 (assumption, L76)** S10 names no signal or sampling period. Where little RAM limits the budgets, one thread of ours samples `ram_sample()` (`host.rs:487-516`: `GlobalMemoryStatusEx` plus `K32GetProcessMemoryInfo`, both documented as instant and already called before each submission) and the non-local video memory usage (`video_memory`, `host.rs:11165`) every 50 ms. These are not used, because they are too slow, undocumented, or fire too late:
  - PDH: an interval of 1 s at best;
  - `NtQuerySystemInformation`: undocumented layout;
  - the memory resource notification: no documented threshold, likely far below the 182 MB of least free RAM seen.
- **A14 (assumption, L76)** S10 names no trend. Besides today's level rules (`host.rs:455-462`), the band projects free RAM 1 s ahead from its change over the last 200 ms (4 samples), and enters High when that projection is under 2 GiB. At the burst's ~0.76 GB/s, the 2 GiB level alone gives about 2.5 s of warning.
- **A15 (assumption, L76)** S10 names no emergency floor. A fourth band, Floor, sits above High.
  - It is entered when free RAM is under 1 GiB or commit headroom is under 1 GiB. The projection (A14) enters High only, never Floor (the user's decision, L85; it was "or the projected free RAM is under 512 MiB").
  - It goes back to High only after 500 ms with free RAM ≥ 1.5 GiB and headroom ≥ 2 GiB.
  - Moves to a higher band are immediate. Any move down waits 200 ms in the band. Today's exit marks stay (`host.rs:470-481`).
- **A16 (assumption, L76)** S10 names no brake values. Starting values, each tuned by its run:
  - T17.4: High holds back slow pipelines; Floor holds back early and slow ones; the worker waits 50 ms;
  - T17.5: 32 MiB of textures picked by index per frame in High, 0 in Floor;
  - T17.6: 0 new copy bytes in Floor;
  - T17.8: 8 MiB of DirectStorage staging in High, one request at a time in Floor; workers re-read the band every 20 ms; requests with no staging bytes count by their length in High and Floor;
  - T17.9: at most 64 lists in the air in High and 16 in Floor; a wait gives up after 250 ms;
  - T17.10: at most 20 ms per draw and 500 ms per second per thread, in steps of 5 ms.
- **A17 (assumption, L76)** "poter avviare il gioco" (S10) is read this way: on this PC (16 GB, Series X profile, ReBAR on), a run gets through the loading burst with no device reset and reaches play. Loading may take longer. A1 stays the feature's goal. Each T17 run reads:
  - the reset (its time, or none);
  - the least free RAM;
  - the paging peak;
  - the seconds with free RAM under 600 MB;
  - the time to the burst's end.
- **A18 (assumption, L93)** The user chose wave B "più il margine di uscita della banda (High↔Watch oscilla)" (L93), with no value. In High or Floor, the trend holds High until the projection reaches 2.5 GiB (2 GiB + 512 MiB); entering High by the trend stays at 2 GiB. In runs 14 and 15 the projections that flapped were 1,719–2,455 MB, so 512 MiB covers them.
- **S11** Failed-Map log (T17.12), verbatim: "sì, procedi con il log dei Map falliti" (L117). The question it answers, verbatim: "Procedo con il log diag dei `Map` falliti?", after the recommended next step of L114: "una riga di log, solo nelle build diag, per ogni `Map` che fallisce (sito, HRESULT, istante), più i messaggi del debug layer scritti nel log nel momento in cui arrivano. Poi un solo run."
- **A19 (assumption, L117)** S11 is read as the whole step that L114 recommends: (a) in diagnostics builds, one log line for every `ID3D12Resource::Map` that fails, giving the call site, the HRESULT and the time; (b) the debug layer's messages are logged when they arrive, not only in the read-out at device removal; (c) one run afterwards, which waits for the user's go. Builds without diagnostics are unchanged.
- **S12** Thread on the lines (T17.13), verbatim: "sì, procedi con il nome del thread e poi il run 20" (L121). The question it answers, verbatim: "Procedo con il nome del thread e poi il run 20?", after the recommendation of L120: "aggiungere nome e id del thread alle righe `D3D12 now:` e `Map failed:`, solo nelle build diag".
- **A20 (assumption, L121)** S12 is read as: in diagnostics builds, the `Map failed:` and `D3D12 now:` lines also give the calling thread's name (quoted; `"unnamed"` without one) and its system thread id (`GetCurrentThreadId`), so a line can be matched to one of our named threads or to a thread of the runtime. Then run 20 at run 19's conditions, with the user's go (L122).
- **A1 (assumption, to confirm)** "Needs 16 GB" is read as follows. On the target PC, with the Series X profile and ray tracing off, a run reaches gameplay and holds for 30 minutes with:
  - a process working set ≤ ~11 GB (Windows keeps the rest);
  - GPU-visible system memory (non-local segment) within its budget, which `log_video_memory` reports;
  - no device loss and no commit-limit error (1455);
  - median frame time no worse than the baseline (T2.1) by more than 5 %, the noise level per `docs/findings.md`.
- **A2 (assumption)** The Series X profile stays. Switching to Series S is an open user decision (D1), not part of the plan.
- **A3 (assumption)** Every change is measured on a real run (the T1.3 protocol). Unit tests pin logic only; they cannot show RAM saved.
- **A4 (assumption, reworded L16 after D3)** New automatic low-RAM defaults apply only at ≤ 20 GB of physical RAM; without `VICTORY_RESIDENCY=1`, PCs with more keep today's behaviour. With `VICTORY_RESIDENCY=1` its rule stays (≤ 32 GB, or `VICTORY_RESIDENCY_LIMITED=1`) and so do its device-loss guards (bury lag 16, spare scratch 128 MiB); the new smaller-PC budgets apply on that path too.

## Tasks

Order: measure first, then cheap defaults, then the large consumers ranked by RAM saved. Each sub-task is one behaviour, so it can be measured A/B on its own and committed on its own; a sub-task naming a high-risk item gets its own commit. Route for all: inline (no Writer trigger fired; revisit if two units run in parallel). After each sub-task, re-run the T1.3 protocol and append the figures to the Log.

### T1 Memory attribution (diagnostics build only)
- [x] **T1.1** S1,S2 · Problem: the memory map tests the 4 MiB size before write-combined (`copystat.rs:724-729`), so scratch chunks and upload arenas are counted as "windows". Classify write-combined first; extract the classifier as a pure function and unit-test it. Route: inline. RED: `a_write_combined_4_mib_allocation_is_not_a_window` 4 ≠ 5; GREEN: `region_kind`, 7/7 `copystat` tests. Risk: none. Commit: `3adc43a`.
- [x] **T1.2** S1,S2 · Host-list counters on the memory line: lists alive, idle in the pool, parked on title lists, in flight and buried. Also commands recorded since the last `Reset` (max and sum), standing in for allocator size, which D3D12 does not report. Route: one explorer (Mapping trigger, L8), then inline. New line `memory, host lists:`; `Where` state in `Counted`, calls counted in `rec::Rec` (diagnostics builds only). Tests `where_tests` (2) and `the_host_list_line_names_each_count` pass; no RED observed (written with the code). The state wiring is not unit-testable (it needs a device): first checked on a real run (T2.1). Risk: none. Commit: `92a9587`.
- [x] **T1.3** S1,A3 · `docs/memory.md`: the measurement protocol (switches, scene, which log lines to read, how to compare two runs) used by T2 and every later task. Route: inline. Structural readback done. Risk: none (documentation only). Commit: `56a82f6`.

### T2 Measurements (user-run; blocked on the user's own game dump)
- [x] **T2.1** S1,A1 · Baseline per `docs/memory.md`: one attribution run (`VICTORY_MEMORY_MAP=12 VICTORY_MEMORY_CATEGORIES=1`) and one frame-time run (both unset; the map walk stalls memory calls for about a second). Record working set, private bytes, non-local video memory against its budget, the category lines, median frame time and device losses. Verifies the unverified claims in L2. Commit: — Closed in part 3: run 44 (attribution) and run 43 (frame time) (`ram-16gb-part3.md` L8, L6).
- [x] **T2.2** S1,A3 · A/B with existing switches, no code change; each run says which later task pays (closed in part 3: runs 24, 30, 32, 39, 44 and 45, `ram-16gb-part3.md` L11):
  - `VICTORY_RESIDENCY=1`;
  - `VICTORY_LIST_POOL=0`, the size of the idle pool (T5);
  - the release build without `VICTORY_D3D12_DRED`, the suspect for heap growth of ~2 MB per frame (T14);
  - `VICTORY_WINDOWS_BAR_MB=2048` if ReBAR is available (T6);
  - `--console series-s`, as data for D1 only.

  Commit: —

### T3 Low-RAM budgets
- [x] **T3.1** S1,A4 · Make `limited_host_ram()` (`residency.rs:116-122`) automatic at ≤ 20 GB, with no `VICTORY_RESIDENCY=1`.
  - It already lowers: the RAM idle time (`host.rs:404`), the limits at `draw.rs:2273` and `draw.rs:2400`, and the texture send-ahead to 32 MB (`texture/ahead.rs:108`).
  - **Spare scratch stays 1 GiB in the automatic case (D2, L13)**, as the bury lag; 128 MiB only with `VICTORY_RESIDENCY=1` on a smaller PC, as before. Lowering it is a later sub-task of its own, measured A/B.
  - **It also lowers the bury lag from 64 to 16 (`host.rs:612`).** Decouple that, so the lag stays 64 unless an A/B proves 16 safe; the device-loss fixes depend on it (`host.rs:369-380`).
  - Risk: item 4 (lifetime of freed GPU memory against work in flight). Commit: `978bf56`.
  - Route: inline. RED: `twenty_gib_of_ram_or_less_limits_the_budgets_without_the_residency_switch` and `the_bury_lag_stays_64_when_little_ram_limits_the_budgets` failed (16 ≠ 64); `the_residency_switch_keeps_its_32_gib_rule` passed (old behaviour pinned). GREEN: `limited_for`, `bury_lag_default`. Independent verifier: no blockers (L12). After D2: RED `spare_scratch_stays_1_gib_when_little_ram_limits_the_budgets` 128 MiB ≠ 1 GiB; GREEN `spare_limit_for` (L13).
- [x] **T3.2** S1 · Send buffers on limited RAM: keep 128–256 MiB instead of 768 MiB (`host/send.rs:122`), minimum 2 MiB instead of 8 MiB (`send.rs:148`). Risk: item 6 (item 4 not touched: L15). Commit: `422116c`.
  - Route: inline. Written: `kept_for` (256 MiB, the upper end, to limit re-allocation: keeping was added for that, 52e0c03) and `size_for` (2 MiB, of RAM only; the `VICTORY_SEND_BAR=1` path keeps 256 MiB / 8 MiB). RED: `little_ram_keeps_256_mib_of_send_memory` 768 MiB ≠ 256 MiB, `little_ram_makes_send_memory_from_2_mib` 8 MiB ≠ 2 MiB; `enough_ram_and_the_card_keep_their_send_memory_sizes` passed (old behaviour pinned). GREEN. Independent verifier: no blockers (L15). D3: both paths (L16).
- [x] **T3.3** S1 · Staging blocks on limited RAM: 2 spare instead of 8 (`pool.rs:37`). Pressure trimming runs only with `residency::on()` (`pool.rs:45`); let limited RAM enable it. Risk: item 6. Commit: `6550b6b`.
  - Route: inline. Written: `staging_kept` (2 on limited RAM, both paths per D3; STAGING became a `LazyLock`) and `idle_staging` (without `VICTORY_RESIDENCY=1`, on limited RAM, the once-a-second `room()` tick sweeps idle staging blocks). **Read narrowly (L17):** the pressure half (staging limit 1, or 0 at critical commit) stays residency-only. RED: `a_staging_pool_on_little_ram_keeps_2_empty_blocks` 8 ≠ 2, `little_ram_lets_idle_staging_blocks_go_at_the_tick` 12 ≠ 8, its not-limited case passed (old behaviour pinned). GREEN. Independent verifier: no blockers (L17).
- [x] **T3.4** S1 · Snapshot pool on limited RAM: lower the 512 MB extra (`shadow.rs:1294-1316`). Risk: item 6 (page faults return if reuse drops; `shadow.rs:3248`). Commit: `c0b6b80`.
  - Route: inline. Written: `snapshot_bytes_kept` (256 MiB on limited RAM, both paths per D3: the world's heap snapshot of 174 MB plus ~80 MB of smaller ones; 128 MiB would keep only the largest) and `snapshots_to_keep` (the old loop of `give_back`, extracted unchanged). RED: `little_ram_keeps_snapshot_buffers_up_to_256_mib` 7 ≠ 2; `enough_ram_keeps_snapshot_buffers_up_to_512_mib` passed (old behaviour pinned). GREEN. Independent verifier: no blockers (L18).

### T4 Thread counts by RAM
- [x] **T4.1** S1,S7 · Pipeline workers: 4–6 instead of 10+2 on limited RAM (`make.rs:390,405-410`). Risk: item 6 (longer backlog on a cold cache). Route: inline (≤ 100 lines), in parallel with T4.2. Written: `worker_count(asked, processors, limited)`, `LITTLE_RAM_WORKERS = 4` plus the 2 screen workers (6 in all, the spec's upper end); `slow_limit` follows (1 instead of 2); `VICTORY_PIPELINE_WORKERS` wins. RED `little_ram_makes_pipelines_on_at_most_4_workers` 10≠4 while the old-behaviour test passed; GREEN (L27). Verifier: pass (L29); with `VICTORY_PIPELINE_WORKERS` set the slow limit keeps the larger PC's quarter (`slow_limit_for`, L29). Real run: owed (run 5). Commit: `d863b8d`
- [x] **T4.2** S1,S7,A5 · DirectStorage: cap the workers (16 today, `dstorage.rs:631`) and give each a reusable scratch instead of allocating per request (`dstorage.rs:1411,1530`, `bcpack.rs:277`). Risk: item 6 (pop-in if streaming slows), item 4 (a reused scratch must not be read after the next request starts). Route: one bounded writer (Writer trigger (a): independent of T4.1 and T6.5, disjoint files `dstorage.rs`, `bcpack.rs`; S7). Written by the writer: `workers_for(cores, limited)` (`LITTLE_RAM_WORKERS = 4`), a per-worker `Scratch` (source, inflated, BCPack records) with `SCRATCH_KEPT = 8 MiB` per buffer (≤ 24 MiB a worker), `bcpack::decode_with` beside an unchanged `decode`. RED `little_ram_starts_at_most_4_dstorage_workers` 16≠4 and `scratch_above_8_mib_is_let_go_after_its_request`, while the old-behaviour tests passed; GREEN (L28). Verifier: no blockers (L29). Real run: owed (run 5). Commit: `0f2b97c`
- [x] **T4.3** S1 · `victory warm --jobs`: default 3–4 instead of 10 on limited RAM (`warm.rs:63`). Help text and docs updated. Risk: none. Route: inline. RED 10≠4 → GREEN (L19). Commit: `8bf58dd`

### T5 Command allocators (the "lists' allocators 9 GB"; the biggest lever)
Today an allocator's memory never shrinks on `Reset`. Idle title lists park a recycled, already large host list (`list.rs:472-482`; THIN back lists `thin.rs:168,275,291-300`). The pool holds up to 512 idle lists or 256 MiB of kept scratch (`list.rs:235`). (256 at `host.rs:2726` is the settle threshold of lists in the air, not a pool; L8.)
- [x] **T5.1** S1,A7 · The 1 s sweep (`host.rs:539-567`) does not touch host lists today. Make it destroy pooled idle lists unused for more than 2 s; count what is freed (T1.2). Lowest risk, first. Risk: item 4. Route: one bounded writer with T5.2 (Writer trigger (b): long-session backstop), own commit (L39). Where limited, at most 64 a sweep (`SWEEP_MOST`, L44). RED→GREEN, verifier no blockers, advisories fixed (L42–L44). Real run: runs 7 and 7b (L45, L46), reset not moved. Commit: `82aee66`
- [x] **T5.2** S1,A7 · Release the host list when a title or THIN back list goes idle (detach), and take one at the title's `Reset`. Biggest saving: about 630 parked allocators. Every call site that reads `host_list()==None` as "no host GPU work" must keep holding. Risk: item 4. Route: same writer as T5.1, own unit and commit (L39). Audit of every reader in L42; an in-place run of a list sent again without a reset still parks one. RED→GREEN, verifier no blockers, advisories fixed (L42–L44). Real run: runs 7 and 7b (L45, L46), reset not moved. Commit: `f6a6cb3`
- [x] **T5.3** S1 · Pool allocators by size class, apart from lists, so one large list does not grow every pooled allocator. Only if T5.1 and T5.2 measured short. Risk: item 4. Commit: — Closed in part 3, superseded by `ram-16gb-part2.md` T20.2 and T20.3 (`ram-16gb-part3.md` L3).
- [x] **T5.4** S1 · Per-list budget buffers (`shared_buffer(256)`, at least 64 KiB each × ~1,500 lists, `host.rs:7214-7222`) become one slab cut into 256 B slots. Risk: item 4. Commit: — Closed in part 3, no change: at most 68 MB (`ram-16gb-part3.md` L3).

### T6 Windows of title memory (2.7–7 GB, `shadow.rs:5313,5578`)
- [x] **T6.1** S1 · At start, log whether the ReBAR upload heap is supported (`GPUUploadHeapSupported`) together with the non-local budget. Check first whether either is already logged. Risk: none. Route: inline. No RED (a log line; L20). On this PC: **not supported**, shared budget 7,480 MB (L20). Commit: `ea5d294`
- [x] **T6.2** S1,A8 · If supported: default `VICTORY_WINDOWS_BAR_MB` to 2–3 GB on limited RAM, which removes the RAM side (`shadow.rs:483-526`; at `dab512f`: `window_mapped_most`, `shadow.rs:592`). Supported since ReBAR (L61). Risk: item 6. Route: inline (wave 1, L62). RED `little_ram_puts_windows_in_card_memory_the_cpu_maps_up_to_2048_mib` 0 ≠ 2 GiB, old-behaviour tests passed; GREEN `window_mapped_most_for`. Three T7.2 device tests updated, since mapped windows now come first (L63). Verifier: blockers fixed and rechecked (L68, L69). Commit: `18d29a1` (pre-fix `fdd2b81` on `backup/wave1-inline-pre-fix`, L68)
- [x] **T6.3** S1 · If not supported: window defaults on limited RAM (`VICTORY_WINDOW_KB=1024`, `VICTORY_WINDOW_TAILS=1`, `VICTORY_WINDOW_BUDGET_MB`, 256 MiB per D4). Risk: item 6 (more copies and churn). Route: inline. RED→GREEN, verifier no blockers after D4 (L21–L22). Commit: `7225e77`
- [x] **T6.4** S1 · Optional, only if T6.2/T6.3 measured short. Extend our own view of the section (`port.rs:65,107,146-226`, today below 4 GiB only) to windows in the page pool; nothing would be copied. Risk: item 4 (GPU work in flight sees later CPU writes), item 6 (driver stability, `port.rs:33-35`). Commit: — Closed in part 3, no change: windows with a RAM side 35 MB (`ram-16gb-part3.md` L9).
- [x] **T6.5** S6 · Measure what keeps window copies alive. In runs 3–4 of the device-reset report, 1,593 of 1,594 windows were shown by a descriptor slot and 1,591 held by a list or a pass over the heap, so `let_go_idle` found none eligible (the 256 MiB budget only picks among eligible windows). Add diagnostics counters that split the holders (list state, heap pass, comparison; slot by heap), then one real run. Route: one read-only explorer (Mapping trigger: holders span `shadow.rs`, `host.rs`, `descriptor/*`, `list*`, `draw.rs`), then inline. Written: new line `memory, window holders:` (`shadow::window_holders`, `descriptor::window_holders`, `HostHeap::kept_by`, `BufferSweep::holders`); RED `holder_tests` 3 of 5 failed on a stub, GREEN 5/5 (L27). Risk: item 4 (diagnostics builds only: the memory line takes each view heap's slot locks under a shared read of the heap table, try-locks the heap pass). Verifier: B1 (holders not split by list state) fixed in one batch, resolved on recheck; B2 (card steps' own list counted elsewhere) fixed on the user's decision (L32). Real run 5 (L33): 1,340 of 1,345 windows (1,615 of 1,632 MB) held at once by the heap buffer pass, buried lists, title slots and a recent ask; all four come from the heap pass. Commit: `5a5e24e`
- [x] **T6.6** S6,S8,A6 · Cap the new copy bytes each heap buffer pass makes where RAM is limited (option A, L34): deferred slots stay null and are tried at the next pass; nothing is freed. Risk: item 4 (the pass runs on several threads; a shared budget), item 6 (shaders read zeros from deferred slots while loading; no test catches a wrong frame). Route: one bounded writer (Writer trigger (b): long-session backstop). RED→GREEN, verifier no blockers (L36–L37). Real run: owed (run 6). Commit: `02876fb`
- [x] **T6.7** S8 · Drop the heap pass's `Step::Refresh` clones when a list lands, instead of at its recycle after the bury lag (option C, L34). Risk: item 4 (steps read while landing). Route: same writer, own unit and commit. Windows only (L36). RED→GREEN, verifier no blockers (L37). Real run: owed (run 6). Commit: `1be3528`

### T7 Host copies of title memory in the burst's last step (re-scoped L47; was "Texture staging")
Host textures are DEFAULT-heap allocations in VRAM. They count against commit, not physical RAM. Texture staging is small at the reset (199 MB alive plus 384 MB of blocks). Physical RAM is what runs out (run 6 reset with 952 MB of commit left). In runs 7 and 7b, the step that empties free RAM comes in the ~5 s before the reset. Host copies of title memory go from 16 to 2,110 (run 7) and to 2,412 (run 7b), which is +2.0 and +2.25 GB of GPU-visible system memory. Meanwhile VRAM has ~6 GB free (9.3 of 15.6 GB in use). Evidence: L47.
- [x] **T7.1** S1 · Done (L48): T7.2 as written saves no RAM, because every card copy keeps a same-size RAM side. In `lookup` and `loose` the RAM buffer is made first and becomes `Card::staging` (`shadow.rs:108-111`, `5748`, `6100-6118`). Route: one read-only explorer. Commit: — (read-only). Task as asked: read-only map before any code. One explorer (Mapping trigger: the copies span `shadow.rs`, `host.rs`, `descriptor/*`, `draw.rs`) answers:
  - how a host copy of title memory picks GPU-visible system memory or the card;
  - what RAM side a card copy keeps (T9: same size, `shadow.rs:110-113,453-455`), since moving a copy saves nothing while it keeps one;
  - which of the last step's copies are whole buffers or windows, and read-only or written by shaders;
  - which switches exist today.

  Output: the edit surface, size and design of T7.2, and whether it shares code with T9. Risk: none (read-only). Commit: —
- [x] **T7.2** S1,A4 · Card-only windows (rewritten L51; the first version kept a same-size RAM side and saved nothing, L48). Done: RED→GREEN, verifier no blockers, A1 corrected (L53–L57). Windows made at draw time stay outside the T6.6 cap, accepted pending a real run (L58). Real run: run 10 (L59), no window with a RAM side; shared GPU memory −1.4 GB against run 7; the reset not moved. Commit: `dab512f`
  - **Behaviour:** where little RAM limits the budgets (`residency::limited_host_ram()`), a window of title memory outside buffers gets a card side and **no RAM side**.
    - Its changed pages go from title memory straight into the submission's upload memory (`send::take`, `host/send.rs:243`). Where RAM is limited that memory is already a ring of at most 256 MiB (`send.rs:118-127`).
    - This is T9's idea, applied to windows. It reads title memory at the upload, so it should cover the page pool's view memory too, which `VICTORY_INPLACE=1` turns down (run 9, L50). That is an inference to check.
    - Elsewhere today's windows stay (a RAM side; a card side only with `VICTORY_CARD_WINDOWS_MB`), pinned by tests. A `VICTORY_CARD_WINDOWS_MB` the user sets keeps today's two-sided meaning.
  - **Surface:**
    - `shadow.rs`: `Card.staging` and `data` optional; `loose`; a pure default for `window_card_most`; `copy` and `take` only record changes for such copies; a fallback when `written` is first set (make the RAM side and fill it whole); `card_sides`, `card_data`, `stale_pages`.
    - `host/send.rs` `take`: read from title memory.
    - `host.rs` `card_before`: never use such copies with `VICTORY_SEND_OWN=0`.
    - `copystat.rs`: count card-only windows and their MB.
  - **Size:** about 250–300 lines plus about 100 of tests.
  - **Tests:**
    - RED pure-function tests in `window_tests`: where limited, the card-only default; not limited, 0 and the RAM side kept; a set switch wins.
    - Device tests like `copy_of` (`shadow.rs:5279`): a card-only window uploads the title's bytes, and a change after the first upload reaches the card.
  - **Points settled at the code go (L52):**
    - where limited and `VICTORY_CARD_WINDOWS_MB` is unset, `window_card_most` defaults to 2048 MiB (run 7 would then reach about 71 % of VRAM at the reset);
    - (rewritten L55) a card-only window's first whole send counts against the T6.6 heap pass cap, like a RAM copy, because it uses upload memory in RAM that has no cap (A1, L54). `VICTORY_WINDOW_BUDGET_MB` stays as it is;
    - when the VRAM room check refuses, the window falls back to RAM as today.
  - **Risk:**
    - item 4: title memory is read at `take`, after the same submission's refreshes, under `QUEUE_ORDER`. This is inferred and the verifier must check it, together with COPY_DEST→COMMON barriers (T16.1's class);
    - item 6: a missed change leaves a stale window on the card, and `upcheck` and `stale_pages` go blind on those copies.
  - **Route:** one bounded writer (Writer trigger (b): the long-session backstop, L52); its own commit by the parent; independent verifier. Commit: —
- [x] **T7.3** S1 · (T7.1 before L47; parked: staging is small at the reset.) Free the staging buffer once a cold texture's upload has run; keep its metadata and hash. Risk: item 4 (the upload must have run before the free), item 6 (re-reading costs ~0.3 ms per MB, `texture.rs:446`). Commit: — Closed in part 3, no change: texture staging 46 MB in play (`ram-16gb-part3.md` L3).
- [x] **T7.4** S1 · (T7.2 before L47; parked, same reason.) Detile textures that change often into a transient ring instead of a kept full-size copy. Risk: item 4, item 6. Commit: — Closed in part 3, no change: texture staging 46 MB in play (`ram-16gb-part3.md` L3).

### T8 Zero-fill of GPU-only resources
- [x] **T8** S1 · Do not zero GPU-only committed resources on the CPU when their pages are fresh (`resource.rs:1018`). Today every render target is resident in host RAM from creation. Risk: item 6 (the title or the first upload could see stale bytes). Commit: — Closed in part 3, no change: 64 MB zeroed in 10 minutes (`ram-16gb-part3.md` L7, L8).

### T9 Card copies of read-only title buffers
- [x] **T9** S1 · Card copies of title buffers that shaders never write (`written`, `shadow.rs:85`) drop their same-size RAM side (`shadow.rs:110-113,453-455,5236-5301`) and upload changed pages straight from title memory. Risk: item 4, item 6. Route: writer W1 (Writer trigger (a), wave 1, L62), worktree `victory-wt\t9`; independent verifier. RED→GREEN, verifier B1 (structure builder stores, ray tracing only) fixed and resolved; the `card_before` ordering also fixes T7.2 windows (L65, L68, L70–L71). Commit: `3f9f7e2`, `9863d5f`

### T10 Early pipeline list (`early-pipelines.txt` only grows, up to 100,000 keys; `library.rs:443,754-792`)
- [x] **T10.1** S1 · A switch to turn the early start off (none exists today). Help text and docs. Risk: none (new switch; default unchanged). Route: inline. `VICTORY_EARLY_PIPELINES=0`; RED→GREEN (L23). Commit: `da82bd2`
- [x] **T10.2** S1 · Age the keys: record the last run each was drawn in, and drop those unused for N runs. Always keep screen passes and slow pipelines. Risk: item 1 (persisted list format), item 6 (draws dropped for a few frames in rarely visited areas). Commit: — Closed in part 3, no change: the early start holds nothing (`ram-16gb-part2.md` L29, `ram-16gb-part3.md` L3).

### T11 Shader containers and DXIL kept forever (`pipeline.rs:71,81-84,107-193`)
- [x] **T11.1** S1 · Drop `host.dxil` once the workers drain; read it back from the shader cache when a new state variant needs it. It needs a separate `Mutex<Option<Arc<[u8]>>>`, since `Translated` sits behind a `OnceLock`. A11. Risk: item 4, item 6. Route: writer W3 after T12.1 (wave 1, L62), worktree `victory-wt\t12`; independent verifier. RED→GREEN, verifier no blockers (L66, L68). Commit: `3a32cea`
- [x] **T11.2** S1 · Key the shader cache by the BLAKE3 already computed (`pipeline.rs:108`) and move containers to a file-backed store. Bump `FORMAT` (`shader_cache.rs:27`). Risk: item 1 (cache format; old caches rebuilt once). Commit: — Closed in part 3, no change: shader containers 189 MB (`ram-16gb-part3.md` L3).

### T12 Pipeline library save (rewrites 1.3–1.5 GB every ≤ 20 s; `library.rs:583-662`)
- [x] **T12.1** S1,A11 · Save when the workers drain and at exit, not on a timer. Risk: item 6 (pipelines lost on a crash; the driver's own cache still holds them). Route: writer W3 (Writer trigger (a), wave 1, L62), worktree `victory-wt\t12`. RED→GREEN, verifier no blockers (L66, L68). Commit: `20b2826`
- [x] **T12.2** S1 · Compact: serialize only the pipelines alive this run. Risk: item 1 (persisted library; runs 72/73/82 lost the device over library memory). Commit: — Closed in part 3, no change: the library is 0.4 MB (`ram-16gb-part3.md` L3).

### T13 Small pools
- [x] **T13.1** S1,A9 · Suballocate per-copy upload buffers from pooled chunks (`host.rs:7145-7155`; its own comment says "pool them"; at `dab512f`: `HostList::upload`, `host.rs:7636`). Risk: item 4, item 6. Route: writer W2 (Writer trigger (a), wave 1, L62), worktree `victory-wt\t13-1`; independent verifier. Built on `wt/t13-1` (`9518837`), **not integrated**: verifier B1, it raises RAM on this driver (L72). Needs the user's decision. Commit: — Closed in part 3, not integrated: it raises RAM (L72); it stays on `wt/t13-1` (`ram-16gb-part3.md` L3).
- [x] **T13.2** S1,A11 · One shared, read-only zero buffer for texture fills instead of one per texture (`texture.rs:1011-1047,1092-1099`; at `dab512f`: `zeros` 1101, `card_writes` 1152). Risk: item 6. Route: writer W4 (wave 1, L62), worktree `victory-wt\t13-2`. RED→GREEN, verifier no blockers; A12 cap and regression tests (L64, L67, L68). Commit: `c5330b2`, `2e7c3a2`
- [x] **T13.3** S1,A10 · Shrink the relay and card read-back fetch buffers after idle (`host.rs:4903,5218`; at `dab512f`: `relay_card_back` 5223, `card_back` 5617). Risk: item 6. Route: writer W2 after T13.1 (wave 1, L62). RED→GREEN, verifier no blockers; integrated without T13.1 (L72). Commit: `c8c0c18`
- [x] **T13.4** S1,A11 · Shrink the detile read buffer when it passes 64 MB (`texture.rs:425-442`; at `dab512f`: `with_read` 436). Risk: none. Route: writer W4 with T13.2 (wave 1, L62). RED→GREEN, verifier no blockers (L64, L67). Commit: `e029b17`

### T14 Launcher low-RAM mode
- [x] **T14.1** S1 · `scripts\play.ps1 -LowRam` uses the release build and leaves out `VICTORY_D3D12_DRED`, which also turns on the ownership book and breadcrumbs (`play.ps1:19`, `book.rs:70-80`). Help text and docs. Risk: none (new flag; existing flags unchanged). Route: inline. RED (no such parameter) → GREEN, differential harness (L24). Commit: `9b2afe9`
- [x] **T14.2** S1 · After T3–T6 land, `-LowRam` also sets the switches they do not make automatic. Docs. Risk: none. Commit: — Closed in part 2 with no change: nothing left for `-LowRam` to set (`ram-16gb-part2.md` L29).

### T16 Debug-layer errors of the device-reset runs (not the reset's cause; report, Run 3 and Run 4)
- [x] **T16.1** S6 context · id 538: `place.rs::place_copy` copies into a title buffer's card side (`place.rs:272,275,280`) and leaves it promoted to COPY_DEST; the card compare list (unnamed, `host.rs:4866-4909`, same `ExecuteCommandLists` as the title lists, `host.rs:6093-6096`) binds it as a compute root SRV (`host.rs:4894`). Fix: `COPY_DEST → COMMON` after the copy (and `COPY_SOURCE → COMMON` for a distinct source), as `card_steps.rs:562,589` do. Latent: same buffer as source and destination (`place.rs:269-272`). Risk: item 4 (barrier order in a submission). Go given (L62). Route: inline (`host/place.rs` `place_copy`; the compare list is now `card_before`, `host.rs:4812`); independent verifier. No RED: the tests have no subscriber for the debug layer's messages; the place_copy device tests pass in their own processes. Proof owed from the next run (id 538: 16 in run 11) (L63). Verifier: blockers fixed and rechecked, `f7b451b` kept by evidence (L68, L69); run 12 shows id 538 at 0 (L73). Commit: `f7b451b` (pre-fix `8f92c7e` on `backup/wave1-inline-pre-fix`, L68)
- [x] **T16.2** S6 context · id 646: the ambient stand-in (`VICTORY_AMBIENT`, set by `play.ps1`) binds, for the Radiance and Air roles, the image's UAV handle as the `depth` table (`draw.rs:2893-2896`) at parameter 1 of a STATIC `DescriptorTable(SRV(t0))` (`ambient.rs:202`, set at `ambient.rs:585`). Those shaders never read `t0`, so likely harmless on hardware. Fix: `DESCRIPTORS_VOLATILE` on that range. Risk: none expected (one flag on our own root signature). Go given (L62). Route: inline (at `dab512f`: `ambient.rs:202`; bound at `draw.rs:3252`). RED `the_depth_tables_views_are_volatile` (the compiled root signature, deserialized) flags 0 → GREEN; `the_passes_build` passes (L63). Run 12 shows id 646 at 0 (L73). Commit: `4ad87ac` (pre-fix `f742318` on `backup/wave1-inline-pre-fix`, L68)

### T15 Memory-by-address arenas (ray tracing only; off by default)
- [x] **T15** S1 · Drop the RAM side the arena already holds (`memory.rs:65,84,88,392`, `shadow.rs:5470-5486`). Lowest priority. Risk: item 6. Commit: — Closed in part 3, no change: at most 64 MB without ray tracing (`ram-16gb-part3.md` L3).

### T17 Pace the loading burst (S10; planned L76)
**Why.** In runs 10–13 the burst decides the reset. The levers so far, ReBAR and the Series S profile, do not move it (L59, L61, L73, L75).
- **The burst:** private bytes rise ~0.76 GB/s (run 12: 12.8 → 25.7 GB in ~17 s). Free RAM stays under ~600 MB for 10–18 s. Paging peaks at 226k–309k pages/s. The commit reaches its limit and the pagefile grows.
- **The loss:** it comes 11–24 s after the biggest paging peak, within 1 s of a second ~190–220k pages/s spike, with nothing of ours on the card. That is consistent with a GPU stall on paging, but not proven (T17.2 and D5 check it).
- **Today nothing slows a producer on a RAM signal** (L76):
  - two readers sample `ram_band` on their own: the heap pass once per title frame, which is up to ~2 s while loading (`draw.rs:715-723`), and the window sweep at most once a second, only between submissions (`shadow.rs:3672-3676`, `host.rs:548-557`);
  - no band change is logged;
  - every other low-RAM behaviour is fixed at start.

**Order:**
1. measure (T17.1, T17.2);
2. one fast band shared by the process (T17.3);
3. brakes on our own producers (T17.4–T17.7);
4. brakes that slow the title (T17.8–T17.10). These use T17.3's hysteresis and its Floor band (A15).

**Rules for every sub-task:**
- one behaviour;
- only where `residency::limited_host_ram()` holds; elsewhere unchanged, pinned by tests;
- a switch of its own; `VICTORY_PACE=0` turns every T17 behaviour off at once;
- its own commit and its own run, each run waiting for the user's go.

**Runs:** a copy of `run12-wave1.sh` under a name checked free (L49), on the diag build at the sub-task's commit. Run names 13 and 8S are taken by the other session (L49, L75). Each run is compared with run 12 and reads A17's figures. A B run with the switch off is made only if the user asks for it.

**Not tasks (L76):**
- send-ahead `claim`: off by default (`texture/ahead.rs:40-47`);
- refusing send memory (stale bytes on the card, `host.rs:5044-5048`) and holding back requested or screen pipelines (dropped draws, `draw.rs:1798-1800`): not safe;
- the window sweep: windows have no RAM side now (run 12: 1,203 windows in mapped card memory);
- telling the title about pressure through `XMemGetWorkingSetStatistics`: the title never asked in run 12 (its first call logs, `xmem.rs:1947-1956`; 0 lines).

**Measure first**
- [x] **T17.1** S10,A17 · Pressure trace every 250 ms (diagnostics builds only). Built: `212387b` on `wt/t17-1`, on `feat/ram-16gb` as `8cce4d1` (L80); the pace band and the heartbeat fields since `e776763` (L90); run pending. Done: integrated on `main` (`c810935`), run in runs 14–20 (`ram-16gb-part2.md`, carried over as done).
  - **Problem:** no run can say which producer to brake, or when the band changes.
    - `memory:` lines come every ~5.1 s, and one is missing in each burst (L76).
    - The upload figure on that line is a cumulative "made so far" (`copystat.rs:1013`), not bytes alive.
    - DirectStorage logs only file opens (the last at ~0:35 in run 12). Its guard counter counts only writes into mapped physical pages (`host.rs:10613`), so whether it still streams during the burst is unknown.
  - **Behaviour:**
    - Diag builds, on every PC (it changes nothing): a thread of ours writes `memory, pressure:` every 250 ms.
    - It reads free RAM, commit headroom, working set, private bytes, local and non-local video memory against budget (`video_memory`, `host.rs:11165`), our page-fault delta, and the two bands (`draw.rs:716`, `shadow.rs:3651`).
    - Per producer it logs what the interval made:
      - DirectStorage bytes completed and requests in flight;
      - pipelines made and queued, by kind (requested, early, slow, screen);
      - bytes of textures picked by index that were staged;
      - host texture bytes;
      - window and buffer copy bytes;
      - upload buffer bytes made and alive;
      - host lists alive.
    - It uses atomics only and takes no lock. The T6.5 line takes slot locks; this one does not.
  - **Switch:** `VICTORY_PRESSURE_TRACE=0` turns it off; `=<ms>` sets the period.
  - **Surface:**
    - `copystat.rs`: the thread and the line;
    - counters in `pipeline/make.rs`, `draw.rs`, `resource.rs`, `shadow.rs`, `host.rs`;
    - `victory-hle/src/modules/dstorage.rs` through a public counter in victory-gpu (victory-hle depends on victory-gpu, `crates/victory-hle/Cargo.toml:11`).
  - **Size:** ~200–250 lines plus ~60 of tests.
  - **RED:**
    - a pure `pressure_line(previous, now)` gives per-interval deltas, both bands and every producer field;
    - with the switch at 0, no thread starts.
  - **Risk:** none (diagnostics builds only, atomics only, no lock).
  - **Route:** delegated, writer W1 in worktree `wt/t17-1` (Writer trigger (a), L77; planned inline in L76).
  - **Run:** shows, per 250 ms:
    - which producer grows first and fastest in the burst;
    - whether DirectStorage streams during it;
    - the upload bytes alive;
    - when each band changes;
    - that the trace has no gap over 500 ms during the burst.

    It sets the order of T17.4–T17.10 and drops a brake whose producer is idle during the burst.
- [x] **T17.2** S10 · GPU heartbeat (diagnostics builds only). Built and verified: `72aa6a7` on `wt/t17-2`, on `feat/ram-16gb` as `6ee3405` (L78, L81–L83, L86); on T17.1's line since `e776763` (L90); run pending. Done: integrated on `main` (`c810935`), run in runs 14–20 (`ram-16gb-part2.md`, carried over as done).
  - **Problem:** we do not know when the stall starts, so we do not know how early the brake must act.
    - In all three runs the removal names a GPU timeout from another context, while nothing of ours was on the card (L76).
    - A TDR fires after TdrDelay, 2 s by default (D5), so the hang began at least that long before the loss (inference).
  - **Behaviour:** in diag builds, every 100 ms a thread of ours runs one 4-byte copy between two small buffers of its own on a copy queue of its own, then signals a fence (L81: an empty signal does not wait for a busy copy engine on this PC). It records how long the fence takes to complete, and logs a slow beat's full length when it completes. T17.1's line carries the last and the largest latency. A latency over 500 ms logs one line with the pressure numbers.
  - **Switch:** `VICTORY_GPU_HEARTBEAT=0`.
  - **Surface:** `host.rs` (the queue and fence at device creation, diag only), `copystat.rs`.
  - **Size:** ~120 lines plus ~50 of tests.
  - **RED:**
    - device test: on an idle device the latency is recorded and stays under 100 ms;
    - with the switch at 0, no queue is made.
  - **Risk:** item 6 (a second queue in diag runs; no test shows that it leaves the run's timing alone).
  - **Route:** delegated, writer W2 in worktree `wt/t17-2` (Writer trigger (a), L77); independent verifier (item 6).
  - **Run:** its own run, or with T17.1 if the user says so, since neither changes behaviour. It shows whether the fence latency climbs before the loss, and by how many seconds. With D5, that separates a stall on paging from a fault.

**One band for the process**
- [x] **T17.3** S10,A13,A14,A15 · Fast pressure band. Built and verified: `a55c466` on `wt/t17-3`, on `feat/ram-16gb` as `5351295` (L79, L84, L85, L87, L89, L90); run pending. Done: integrated on `main` (`c810935`), run in runs 14–20 (`ram-16gb-part2.md`, carried over as done).
  - **Problem:** at ~0.76 GB/s, each second of lag costs ~0.75 GB.
    - The heap pass samples the band once per pass, at most once per title frame (`draw.rs:715-723`).
    - The window sweep samples it at most once a second, before a submission only (`shadow.rs:3672-3676`).
    - The band reads levels only (`host.rs:455-462`).
    - No band change is logged.
  - **Behaviour where limited:**
    - One sampler thread of ours samples A13's signals every 50 ms and keeps one band for the process in an atomic.
    - The band keeps today's level rules and adds A14's trend and A15's Floor band, with its hysteresis and dwell.
    - The heap pass and the window sweep read this band instead of sampling. Their rules stay as they are; Floor counts as High for them.
    - Each band change logs one line with the numbers.
    - Elsewhere: no thread, today's sampling.
  - **Switch:** `VICTORY_PACE=0` gives today's sampling by each caller, and turns off every later T17 brake. A set `VICTORY_HEAP_PASS_MB` still wins.
  - **Surface:**
    - a `pace` module beside `host.rs`: the sampler, `band()`, and `ram_band` with the trend and Floor;
    - `draw.rs:715-723`;
    - `shadow.rs:3651-3676`;
    - `docs/memory.md`.
  - **Size:** ~200 lines plus ~120 of tests.
  - **RED** (pure `pace_band`):
    - free RAM falling at 0.76 GB/s enters High while it is still ≥ 2 GiB;
    - free RAM under 1 GiB enters Floor;
    - Floor exits only after 500 ms above its exit marks;
    - today's level rules hold (the three `ram_band` tests at `host.rs:12401-12445` stay);
    - old behaviour pinned: with `VICTORY_PACE=0`, the heap pass takes its own sample.
  - **Risk:**
    - item 4: a new thread whose band is read by the aside, view and submitting threads (atomics only);
    - item 6: bands change sooner, so the heap pass holds back more slots while loading and shaders read zeros for longer.
  - **Route:** delegated, writer W3 in worktree `wt/t17-3` (Writer trigger (a), L77); independent verifier (item 4).
  - **Run:** the band enters High earlier than run 12's first deferred line, and every change is logged. The reset is not expected to move from this alone.

**Brakes on our own producers**
- [x] **T17.4** S10,A16 · Hold back early and slow pipelines under pressure. **Set aside (L93):** in runs 14 and 15 every early and slow pipeline was made at 31–45 s, before the burst; there is nothing to hold. Closed in part 3: neither condition holds (`ram-16gb-part3.md` L3).
  - **Problem:**
    - Pipeline makes run through the burst: at the loss, makes had been running 0.8–14 s (L76).
    - Each make holds the driver compiler's memory; the amount is unmeasured (T17.1 counts makes).
    - Early and slow entries were never asked for by a draw (`pipeline/make.rs:343-359`).
  - **Behaviour where limited:**
    - In High, `Queue::pop` (`make.rs:361-380`) skips slow entries. In Floor it skips early and slow ones.
    - Requested and screen entries are unchanged.
    - A draw that asks for a held entry promotes it, as today.
    - Workers wait on `AVAILABLE` with A16's timeout and re-read the band.
  - **Switch:** `VICTORY_PACE_PIPELINES=0`.
  - **Surface:** `pipeline/make.rs` (`pop`, the worker wait), T17.1's counters.
  - **Size:** ~80 lines plus ~80 of tests.
  - **RED:**
    - in High, `pop` returns a requested entry and never a slow one;
    - in Floor, no early entry;
    - a promoted entry is still returned in Floor;
    - Calm is unchanged (pinned).
  - **Risk:**
    - item 4: the worker's wait and wake (no held entry may be lost);
    - item 6: prewarming comes later, so more draws wait for their pipeline after the burst.
  - **Route:** inline; independent verifier (item 4).
  - **Run:** pipelines made per second fall to requested and screen entries in High and Floor; private bytes per second during the burst are compared with T17.1's run.
- [x] **T17.5** S10,A16 · Pace textures picked by index. **Route (L93):** delegated, writer W5 in `wt/t17-5`; independent verifier (item 6). Built: `d67d5c4` on `wt/t17-5` (L97); verifier: no blocker; correction `93f9675` (L101, L104), recheck passed (L107); integrated with test fix `0553e75` (L109); run pending. Done: integrated on `main` (`c810935`), run in runs 14–20 (`ram-16gb-part2.md`, carried over as done).
  - **Problem:**
    - Host textures grow first and most in all three runs (+2.7 to +4.8 GB, title-filled copies first, L76).
    - They live in VRAM and count against commit (L47), and the commit reached its limit in every run.
    - Their staging comes from 64 MiB upload blocks in RAM (`pool.rs:420-447`).
    - Hooks already exist: the heap texture pass takes a byte budget per frame (`draw.rs:2749-2766`, through `residency::prefetch_limit`, `residency.rs:207-215`), and textures picked by index pass the `resource::room` gate (`resource.rs:1725`, `draw.rs:2645`).
  - **Behaviour where limited:**
    - The budget per frame follows the band: Calm and Watch as today, then A16's values for High and Floor.
    - In Floor, `room` refuses new textures picked by index.
    - Held slots show their texture later.
    - Textures a draw binds directly are never held.
  - **Switch:** `VICTORY_PACE_TEXTURES=0`.
  - **Surface:** `residency.rs` (`prefetch_limit`), `draw.rs:2645,2749-2766`, `resource.rs:1725`.
  - **Size:** ~60 lines plus ~60 of tests.
  - **RED:** a pure `prefetch_limit_for(band, …)` gives 32 MiB in High and 0 in Floor; Calm and Watch equal today's (pinned).
  - **Risk:** item 6 (black or grey textures for longer while loading; no test catches a wrong frame).
  - **Route:** inline; independent verifier (item 6).
  - **Run:** host texture bytes per second fall in High and Floor; commit and private bytes grow more slowly. It also shows how long textures stay grey.
- [x] **T17.6** S10,S8,A16 · No new heap buffer pass copies in the Floor band. **Route (L93):** inline by the parent; independent verifier (item 6). Built: `4f178c5` (L94), verified, advisories fixed in `a218960` (L99); run pending. Done: integrated on `main` (`c810935`), run in runs 14–20 (`ram-16gb-part2.md`, carried over as done).
  - **Problem:**
    - T6.6 caps a pass at 32 MiB in High (`draw.rs:693-709`), but a pass can overshoot by about one copy per thread (`draw.rs:728-732`), and passes run every frame.
    - Deferred lines run to the end in all three runs (L76).
  - **Behaviour where limited:**
    - In Floor, the pass makes no new copies.
    - Deferred slots stay null and are tried at the next pass (S8's mechanism).
    - The other bands are unchanged, and a set `VICTORY_HEAP_PASS_MB` wins.
  - **Switch:** `VICTORY_PACE_HEAP_PASS=0`.
  - **Surface:** `draw.rs:672-709`.
  - **Size:** ~30 lines plus ~40 of tests.
  - **RED:** the budget for Floor is 0; the other bands are unchanged (pinned).
  - **Risk:** item 6 (S8's cost, larger: shaders read zeros from more slots for longer).
  - **Route:** inline; independent verifier (item 6).
  - **Run:** while Floor holds, the heap pass makes 0 new copies and the host copy MB stay flat.
- [x] **T17.7** S10 · Upload buffers go when their list lands. Only if T17.1 shows them as a large share of shared GPU memory alive during the burst. **Set aside (L93):** its condition does not hold; at most 253–257 MB of uploads were alive in runs 14 and 15. Closed in part 3: neither condition holds (`ram-16gb-part3.md` L3).
  - **Problem:**
    - Per-copy upload buffers (`HostList::upload`, `host.rs:7833-7839`) are held until the list's reset (`host.rs:2657`).
    - 2.2–2.6 GB of them were made during the burst; that is a cumulative count (L76).
    - How many are alive at once is unknown (T17.1).
  - **Behaviour where limited:** a list's upload buffers are dropped when it lands (its fence passed), as T6.7 does for the heap pass's refresh clones, instead of at its reset. A list sent again without a reset keeps them (L42's case).
  - **Switch:** `VICTORY_PACE_UPLOADS=0`.
  - **Surface:** `host.rs` (the landing path, the owner of `HostList::upload`'s buffers).
  - **Size:** ~60 lines plus ~80 of tests.
  - **RED:**
    - device test: where limited, a landed list's upload buffers are gone;
    - elsewhere they stay until the reset (pinned);
    - a list sent again keeps them.
  - **Risk:** item 4 (the lifetime of memory the GPU reads against work in flight: the drop must follow the fence).
  - **Route:** inline; independent verifier (item 4).
  - **Run:** upload bytes alive in the trace fall; shared GPU memory at the peak ends under run 12's 4,549 MB.

**Brakes that slow the title** (they use T17.3's hysteresis and its Floor band)
- [x] **T17.8** S10,A16 · DirectStorage admission by band. Only if T17.1 shows DirectStorage streaming during the burst. **Condition met (L91, L92):** 300–600 MB/s through the burst's first 15 s. **Route (L93):** delegated, writer W8 in `wt/t17-8`; independent verifier (item 4). Built: `f45c67e` on `wt/t17-8` (L96); verifier: no blocker; correction `9203c96` (L105, L106), recheck passed (L108); integrated (L109); run pending. Done: integrated on `main` (`c810935`), run in runs 14–20 (`ram-16gb-part2.md`, carried over as done).
  - **Problem:**
    - Requests fill the title's own memory at disk speed (`victory-hle/src/modules/dstorage.rs:1402-1446`).
    - The title polls for completion with `Sleep(1)` (`dstorage.rs:490-502`), and no fence or event exists (`dstorage.rs:1824`), so the title already tolerates a later completion.
    - `Lanes::start` already refuses a start over the staging cap without blocking, and it always admits one request when nothing is staged (`dstorage.rs:871-875`). The cap is the title's 32 MiB (`dstorage.rs:234-244`).
  - **Behaviour where limited:**
    - The cap follows the band: Calm and Watch keep the title's value; High and Floor take A16's values.
    - Workers re-read the band on a timeout. Today they are woken only by submit, finish and starved (`dstorage.rs:799,817-819,1385`).
    - Requests with no staging bytes (`dstorage.rs:990-997`) count by their length.
    - Nothing waits after `start()`: a running job blocks `close_lane` (`dstorage.rs:1013-1018`).
  - **Switch:** `VICTORY_PACE_DSTORAGE=0`.
  - **Surface:** `dstorage.rs` (`Lanes::start`, the worker wait), reading T17.3's band from victory-gpu.
  - **Size:** ~80 lines plus ~80 of tests.
  - **RED:**
    - in High, `start` refuses a second 16 MiB request while 8 MiB are staged;
    - in Floor, any second request is refused;
    - one request is always admitted when nothing is staged;
    - Calm is unchanged (pinned).
  - **Risk:**
    - item 4: the worker's timed wait under the `lanes` lock;
    - item 6: a full lane already blocks the title's `queue()` (`dstorage.rs:1356-1359`) and would block it longer; loads take longer; whether the title has its own time-out per request is unknown.
  - **Route:** inline; independent verifier (item 4).
  - **Run:** DirectStorage bytes per second fall in High and Floor, loading takes longer, and the private bytes and free RAM curves are flatter.
- [x] **T17.9** S10,A16 · Fewer lists in the air under pressure. **Route (L93):** delegated, writer W9 in `wt/t17-9`; independent verifier (item 4). Built: `8e7a6c7` on `wt/t17-9` (L95); verifier: no blocker; correction `0c476df` (L99, L100), recheck passed (L102); integrated (L109); run pending. Done: integrated on `main` (`c810935`), run in runs 14–20 (`ram-16gb-part2.md`, carried over as done).
  - **Problem:**
    - Submissions keep making memory while earlier lists fly, and freed memory comes back only after landing and the bury lag (`host.rs:615-630`).
    - `send_late` already waits until fewer than `late_most()` lists are in the air (default 256, `host.rs:3207-3212`, `6014-6016`).
    - That wait is deadlock-safe, because the relay thread takes no submission lock (`host.rs:4107-4112`).
  - **Behaviour where limited:** `late_most()` follows the band: Calm and Watch as today, High and Floor at A16's values. A wait in High or Floor gives up after A16's limit and sends anyway.
  - **Switch:** `VICTORY_PACE_SUBMIT=0`. A set `VICTORY_LATE_WAIT_LISTS` wins.
  - **Surface:** `host.rs` (`late_most`, the wait in `send_late`).
  - **Size:** ~50 lines plus ~60 of tests.
  - **RED:**
    - a pure `late_most_for(band, set)`;
    - a set switch wins;
    - Calm is unchanged (pinned);
    - the bounded wait returns at its limit.
  - **Risk:**
    - item 4: a wait with `submitted` held, and the order of landings;
    - item 6: the title's submit stalls up to 250 ms per submission in High and Floor.
  - **Route:** inline; independent verifier (item 4).
  - **Run:** lists in the air and private bytes growth in Floor, and frame time while loading.
- [x] **T17.10** S10,A15,A16 · Emergency floor: a bounded stall before draw-time copies. **Route (L93):** delegated, writer W10 in `wt/t17-10`; independent verifier (item 4). Built: `9040aad` on `wt/t17-10` (L98); verifier: no blocker; correction `b5b79a9` (L103, L109), recheck passed, pins `c810935`, integrated (L110); run pending. Done: integrated on `main` (`c810935`), run in runs 14–20 (`ram-16gb-part2.md`, carried over as done).
  - **Problem:**
    - Draw-time windows, buffer copies and host textures are made on the title's recording threads (`draw.rs:1143,1824,1842,4362`; `resource.rs:1520-1527`).
    - Refusing one skips the draw or gives a wrong frame (`draw.rs:1843,2110-2112`).
    - Waiting inside `loose`, `lookup` or `hosted` would hold a global write lock (`shadow.rs:6618,6199`; `resource.rs:1568`).
    - An unbounded wait could deadlock, if the title's submitter waits for a recording thread (inference, L76).
  - **Behaviour where limited:**
    - Only in Floor: before a draw makes a new copy or host texture, at a point where no lock of ours is held, the recording thread sleeps in steps until the band leaves Floor, within A16's limits.
    - Then it goes on as today.
  - **Switch:** `VICTORY_PACE_FLOOR=0`.
  - **Surface:** `draw.rs` (before the callers of `find`), `resource.rs` (before `hosted`), a budget per thread in the `pace` module.
  - **Size:** ~80 lines plus ~80 of tests.
  - **RED** (pure `floor_wait(band, spent_this_second)`):
    - 0 outside Floor;
    - at most 20 ms per call;
    - 0 once 500 ms are spent in that second;
    - old behaviour pinned.
  - **Risk:**
    - item 4: a sleep on the title's thread; a lock its caller holds up the stack is held longer;
    - item 6: frame time while loading, bounded by the cap per second.
  - **Route:** inline; independent verifier (item 4).
  - **Run:** free RAM does not stay long under Floor's entry mark; the reset is gone or later; frame time while loading.
- [x] **T17.11** S10,A14,A18 · An exit margin for the trend (a follow-up to T17.3, L91). Built: `9deee34` (L94), verified, advisory fixed in `a218960` (L99); run pending. Done: integrated on `main` (`c810935`), run in runs 14–20 (`ram-16gb-part2.md`, carried over as done).
  - **Problem:** in runs 14 and 15 the band flapped between High and Watch (nine changes in 1.4 s; four in 1.9 s) while the projection hovered around 2 GiB (1,719–2,455 MB). High by the trend ends as soon as the projection is back at 2 GiB, after the 200 ms dwell (`pace.rs:219`), so a brake that acts in High would switch on and off every 200–250 ms.
  - **Behaviour where pacing:** in High or Floor, the trend holds High while the projection is under 2.5 GiB (A18). Entering High by the trend stays at 2 GiB. The level rules, Floor and the dwell are unchanged.
  - **Switch:** T17.3's `VICTORY_PACE=0`; it refines the band, it is not a brake.
  - **Surface:** `pace.rs` (`pace_band`, a `TREND_EXIT` constant, the docs), `docs/memory.md` (the pace row).
  - **Size:** ~10 lines plus ~40 of tests.
  - **RED:**
    - from High by the trend, a projection of 2.2 GiB keeps High past the dwell;
    - a projection of 2.5 GiB or more moves down after the dwell;
    - from Watch, a projection of 2.2 GiB stays Watch (entry unchanged, pinned).
  - **Risk:** item 6 (High lasts longer, so the brakes that act in High hold longer; no test shows a run's effect).
  - **Route:** inline by the parent; independent verifier (item 6), with T17.6's.
  - **Run:** with wave B's run: no High↔Watch flapping.
- [x] **T17.12** S11,A19 · Log every failed `Map`, and the debug layer's messages when they arrive (diagnostics builds only). Built: `7094598` on `feat/t17-12-map-log` (L118); run 19 done (L120): none of our `Map` calls fails before the removal.
  - **Problem (L114):** the debug layer queues id 834 (`D3D12_MESSAGE_ID_MAP_OUTOFMEMORY_RETURN`) right before each reset, but the log shows neither which `Map` failed nor when. Of the 16 `Map` calls outside tests (7 in every build: `read_backs`, `upload_buffer`, `shared_buffer`, `mapped_card_buffer`, `texback::land` and `inplace::Rig`'s two; 9 in diagnostics-only code), several skip a failure with no log line. The three buffer constructors chain Create, resident and Map, so their warning does not say which step failed. The info queue is read out only after a submission, a settle or a relay batch lands, or in `fail()` (`host.rs:7258`), so a message is logged late, with the time of that read-out.
  - **Behaviour:** (a) one `cpumap::map` (`#[track_caller]`) replaces each `Map` call: it maps as before, and in a diagnostics build it logs a failure at once as `Map failed: site=<file>:<line> hresult=<0x…> <message>`. The time is the log line's own timestamp. (b) With the debug layer on (`VICTORY_D3D12_DEBUG=1`), `ID3D12InfoQueue1::RegisterMessageCallback` logs each message when it is produced, as `D3D12 now: <text>`, with its id and severity. The callback makes no D3D call (spec: https://microsoft.github.io/DirectX-Specs/d3d/MessageCallback.html). The read-out line `D3D12: <text>` and `fail()`'s first error stay as they are. Without `ID3D12InfoQueue1`, a warning says that messages come at the read-out only.
  - **Unchanged:** builds without diagnostics (the wrapper only maps); test-only `Map` calls (they unwrap).
  - **Surface:** `crates/victory-gpu/src/cpumap.rs` (new), `crates/victory-gpu/src/host/arrival.rs` (new), `lib.rs`, the 16 call sites (`host.rs`, `texback.rs`, `inplace.rs`, `capture.rs`, `host/spans.rs`, `popwatch.rs`, `replay/gpu.rs`, `replay/snap.rs`), `docs/memory.md` (what to read), `docs/README-fxceless.md` (`VICTORY_D3D12_DEBUG`).
  - **RED:**
    - `map` returns what `Map` returns: the same error for a buffer in the default heap, and the same pointer for an upload buffer;
    - in a diagnostics build a failed `map` logs one `Map failed:` line naming the caller's file and line and the HRESULT;
    - (ignored: diagnostics plus `VICTORY_D3D12_DEBUG=1`) a debug message reaches the log before any read-out, and the read-out still has it.
  - **Risk:** none (L118): the 7 calls in every build keep their behaviour through a pass-through that `map_returns_what_map_returns` pins; the new lines exist only in diagnostics builds, and the callback only with the debug layer on.
  - **Route:** inline by the parent (one unit, no writer reason; L117).
  - **Run:** run 19 with the user's go, using the script of runs 16 and 18 on a diagnostics build of this branch with `VICTORY_D3D12_DEBUG=1`. TdrDelay did not move the reset (L113), so it may be the default again. The run reads which site's `Map` fails and when, against the heartbeat and the removal.

- [x] **T17.13** S12,A20 · Name the calling thread on the `Map failed:` and `D3D12 now:` lines (diagnostics builds only). Built: `e9c600c` (L123); run 20 done (L125): id 834 came on six threads within 79 ms.
  - **Problem (L120):** in run 19 the four id 834 messages came 1.0 s before the removal, but no `Map` of ours failed. The kernel call that ran out of memory is inside the runtime or the driver, and the line does not say which thread made it. Our threads are named (`victory-submit`, `victory-relay`, `victory-pace`, `title-main` and others).
  - **Behaviour:** `Map failed: site=<file>:<line> hresult=<0x…> thread="<name>" tid=<id> <message>`; `D3D12 now: <text>` gains `thread="<name>" tid=<id>` beside `id` and `severity`. The thread's name is `"unnamed"` without one. The id is `copystat::thread_id` (`GetCurrentThreadId`), which is reused, not copied. The name is the system's thread description (`GetThreadDescription`), not `std::thread::current()`, which panics when the layer calls back while the process ends (L123).
  - **Surface:** `crates/victory-gpu/src/cpumap.rs`, `crates/victory-gpu/src/host/arrival.rs`, `crates/victory-gpu/src/copystat.rs` (`thread_id` made `pub(crate)`, new `calling_thread`), `docs/memory.md` (the two rows).
  - **RED:**
    - a `map` that fails on a thread named `map-probe` logs `thread="map-probe" tid=<its id>` after the HRESULT; the prefix test of T17.12 stays as it is;
    - (ignored: diagnostics plus `VICTORY_D3D12_DEBUG=1`) a message the debug layer raises for a call made on a thread named `debug-probe` arrives naming that thread and its id.
  - **Risk:** none (L123): the fields exist only in diagnostics builds; the callback makes no D3D call and no longer touches Rust's thread-local data.
  - **Route:** inline by the parent (L121).
  - **Run:** run 20 at run 19's conditions: which thread was in the call when id 834 came, and whether the callback ran on it.

### Open decisions
- **D6 (user, no code)** A fixed, larger pagefile (report E2; admin and reboot).
  - Today the pagefile is system-managed and grows during every burst (runs 10–12: 41,887 → 42,917–43,948 MB). Growing it mid-burst is extra disk work while paging peaks.
  - One run at run 12's conditions shows whether a fixed size moves the reset.
  - It is data, not a fix: physical RAM stays 16 GB.
  - **Done (L92):** run 15 with a fixed 40,960 MB pagefile reset at 1 min 11.7 s with 14.5 GB of commit left. Commit is not the trigger.
- **D5 (user, no code)** A higher TdrDelay, to confirm the stall.
  - Set `TdrDelay` (REG_DWORD, seconds) under `HKEY_LOCAL_MACHINE\System\CurrentControlSet\Control\GraphicsDrivers`. Admin is needed, and a reboot: Microsoft's page does not say whether one is needed, so reboot to be safe. The value is the user's choice, for example 10.
  - Source: https://learn.microsoft.com/en-us/windows-hardware/drivers/display/tdr-registry-keys. It says "The default value is 2 seconds", and that the keys are for "targeted testing or debugging", not for end users.
  - One run at run 12's conditions, then restore the value.
  - **Done (L113):** run 18 with `TdrDelay` 10 s reset at 1 min 32.2 s, 3.0 s after the card stopped (runs 15–17 with the 2 s default: 2.4–4.5 s). The reset does not wait for `TdrDelay`: the cause is something else. The value is the user's to restore.
  - Reading:
    - if the reset comes later or not at all, with the same paging, the card was waiting (a stall on paging), not faulting;
    - if it comes at the same time, the cause is something else.
  - It is data for T17, not a fix.
- **D4 (user, decided L22: 256 MiB)** T6.3 lists `VICTORY_WINDOW_BUDGET_MB`. On a limited PC a default budget B keeps up to B more idle window copies in the Watch band (working set ≥ ¼ of RAM: always in a run) and, in the High band (working set ≥ ½ of RAM, ~7.9 GiB here), cuts the idle wait to 2 s and keeps at most B/2: a small B lowers window RAM in High at the cost of more re-copies (item 6). Default a small budget (and which), or none? (L21)
- **D3 (user, decided L16: both paths)** T3.2 lowers the send memory wherever `limited_host_ram()` is true. With `VICTORY_RESIDENCY=1` that is also PCs with 21–32 GiB (and `VICTORY_RESIDENCY_LIMITED=1`), so the opt-in residency path changes there too, against the letter of A4 ("the existing `VICTORY_RESIDENCY=1` path (≤ 32 GB) is unchanged"). The texture budgets of `draw.rs`/`ahead.rs` already apply on both paths; only the device-loss guards (bury lag, spare scratch) were gated in T3.1. Keep it on both paths (A4 reworded), or gate it to the automatic case only (then a 16 GB PC with `VICTORY_RESIDENCY=1` keeps 768 MiB)? (L15)
- **D2 (user, decided L13: keep 1 GiB)** T3.1 also lowers the spare scratch kept from 1 GiB (`SPARE_KEPT`) to 128 MiB on every PC with ≤ 20 GiB. That keep is one of the device-loss guards of `keep_freed` (`host.rs:369-380`, which this document cites as the fixes the bury lag protects). Accept it and watch device losses in the A/B, or keep 1 GiB in the automatic case, as with the bury lag (up to ~0.9 GiB more of GPU-visible system memory)? (L12)
- **D1 (user)** The Series S profile (`--console series-s`) makes the title size its pools smaller. A test note records 7.5 GB private against 10.2 GB for Series X (`host.rs:10903-10918`). The cost is a lower render resolution plus the upscaler. Use it as a fallback if T3–T9 are not enough? T2.2 gives the data. Run 13 (L75) gave it: private bytes at the peak were 21.6 GB against 25.4, and the reset still came at 1 min 11 s. For T17 it stays data only (L76).

## Log

- **L1** 2026-11-26, user's original request, verbatim: "Possiamo lavorare sull obbiettivo di abbassare la ram necessaria a 16GB, analizza con attenzione il codice trova tutti i punti in cui possiamo ottimizzare la gestione della memoria, crea un task ODD per tracciare il compito e una volta tracciato il compito, quando siamo pronti possiamo iniziare con lo sviluppo. Ti darò poi io il via."
- **L2** 2026-11-26, analysis (4 read-only explorers plus parent spot checks of `resource.rs:1018`, `residency.rs:116-122`, `pool.rs:30-37`, `send.rs:122,148`, `copystat.rs:724-729`).
  - Project figures (`docs/findings.md`): 40–46 GB private. Lists' allocators 9 GB, windows 7, uploads 4; title heaps 4.6 GB; title page pool 6.1 GiB (mapped); process heap segments 2.6–3.5 GB, growing ~2 MB/frame.
  - The hard wall, **unverified (T2.1)**: almost all of our host memory is GPU-visible system memory (`Host::shared_buffer`, `host.rs:9741`: custom heap L0, made resident, never `Evict`ed). Windows caps that pool at about half of RAM (~8 GB here) and keeps it locked while resident. Allocators, windows, staging, scratch and send buffers come to ~20 GB of it today.
  - Title memory (`victory-hle/src/modules/xmem.rs`) is pageable. It is a problem only where touched: our CPU zero-fill (T8), DirectStorage writes, read-backs.
  - Not worth it: large pages (already off); the loader (~115 MB, file-backed); bookkeeping (tens of MB); the texture store (off by default; never enable it on 16 GB).
  - The heap growth of ~2 MB/frame is still unexplained. Suspects: the D3D12 runtime with `DRED=light` and the ownership book (T2.2, T14.1); title containers and DXIL kept forever (T11).
  - Pagefile: on a 16 GB PC the commit needed (35–46 GB plus the pool) needs a pagefile of ~40 GB or more until T3–T9 land.
- **L3** Next step: wait for the user's go (S4). T2 needs the user's game dump on this PC; T1 can start without it.
- **L4** 2026-11-26 The Engram mirror `odd/ram-16gb/tasks` is **pending**: the write was refused ("Claude host session registration could not be confirmed"). Resync it when Engram accepts writes. Until then this file is the only copy. (Resynced 2026-11-26 after L7: observation `odd/ram-16gb/tasks`.)
- **L5** 2026-11-26 Split per S5. T1–T7 and T10–T14 became sub-tasks, one behaviour each, so each is measured and committed on its own. T2.2 was added: an A/B with existing switches that ranks the later tasks before any code. A4 was added. A grep (`limited_host_ram()` callers) showed that it also lowers the bury lag (`host.rs:612`); T3.1 keeps that coupled value at 64. No source file was changed.
- **L6** 2026-11-26 The user offered a file as the game dump: a 216 GB `.pkg`. Its title ID `PPSA…` and header `7F 46 49 48` ("\x7FFIH") mark it as a PlayStation 5 package, not an Xbox Series dump, so the project cannot load it. **T2 stays blocked** until a dump of the user's own Xbox Series copy is available.
- **L7** 2026-11-26 The user's go, verbatim: "Parti con il T1". T1.1 premise checked: list scratch chunks are 4 MiB upload buffers (`host.rs:1962,1971`, `D3D12_HEAP_TYPE_UPLOAD`, mapped write-combined), while windows are `shared_buffer`s (`shadow.rs:5578`, custom heap, `WRITE_BACK`, `host.rs:9746`). So the size test at `copystat.rs:726` does put scratch chunks among the windows.
- **L8** 2026-11-26 T1.2 map (one read-only explorer, Mapping trigger: more than 5 lookups across `list.rs`, `host.rs`, `list/thin.rs`, `host/rec.rs`). A host list goes: title or back list slot → `Detached` → `Flight.lists` (`send_late`) → `Line.landed` (settle, relay landing) → `land()` after the bury lag → `recycle` → the idle pool or destroyed. Corrections to this document: the "256 in flight" is `late_most()`, a settle threshold, not a pool; the 1 s sweep never touches host lists; `bury()`/`RETIRED` hold no host lists. `ALIVE[0]` is exact through the RAII `Counted`. Every call on a host list goes through `rec::Rec` (`Deref`, `barriers`). Queued lists (`Held::Run`, `Job::Run`), lists being recorded, never-used lists and the host's own lists (card steps, presenter, capture) fall in none of the five states: they are reported as "elsewhere". A pooled list is reset twice per cycle (by `recycle`, then by the title's reset after it was parked closed); the second recording is empty and is not counted.
- **L9** 2026-11-26 T1 checks: `cargo test --locked -p victory-gpu --features diagnostics`: 425 passed, 1 failed, 34 ignored. The failure, `descriptor::host::tests::views_are_made_beside_the_heap_and_copied_in` (descriptor bytes differ, `descriptor/host.rs:5324`), also fails on the base with T1's changes stashed: pre-existing, not caused by T1. `cargo clippy --locked -p victory-gpu --all-targets`, with and without `diagnostics`: clean. `cargo check` without features: clean. rustfmt (`--edition 2024`): no new diffs in T1's lines. T1 code: 4 files, +366/−34, plus `docs/memory.md`. The running count passes 400, so the chain strategy must be chosen before the first commit (Delivery: `ask-on-risk`). Next: the user's chain strategy, then three work-unit commits (T1.1, T1.2, T1.3).
- **L10** 2026-11-26 Asked for the chain strategy (stacked-to-main or feature-branch-chain), the user answered, verbatim: "per ora non aprire nessuna pr non pushiamo nulla". So: no PR, no push; the chain strategy is asked again when PRs are wanted. Work-unit commits stay local on `feat/ram-16gb`: `3adc43a` T1.1 (+76/−31; alone: 7/7 `copystat` tests, clippy clean), `92a9587` T1.2 (+290/−3; checks in L9), `56a82f6` T1.3 (`docs/memory.md`, +109). Receipt-driven review is off (global), so no review ran (disabled/unmanaged). This document stays untracked, as before. Next: the user's go for the next task; T2 is still blocked on an Xbox Series dump (L6), so T3.1 is the first that can start without it.
- **L11** 2026-11-26 The user's go, verbatim: "finche non abbiamo la build vai con t3.1". T3.1 started. Callers of `limited_host_ram()` (6): `host.rs:404` (RAM idle time), `host.rs:612` (bury lag), `host.rs:2237` (spare scratch 1 GiB → 128 MiB), `draw.rs:2273` (texture staging per frame ≤ 128 MiB), `draw.rs:2400` (prefetch ≤ 64 MiB once staging passes 1 GiB), `texture/ahead.rs:108` (send-ahead 32 MB). Plan: the automatic rule applies only without `VICTORY_RESIDENCY=1`; with it the ≤ 32 GiB rule and the bury lag of 16 stay as they are (A4). Assumption added for the A/B that A3 requires: `VICTORY_RESIDENCY_LIMITED=0` turns the automatic choice off; one log line at start says which budgets apply.
- **L12** 2026-11-26 T3.1 written (5 files, about +85/−9): `limited_for` and the log line `host RAM budgets:` (`residency.rs`), `bury_lag_default` (`host.rs`), comments at `draw.rs:2272` and `texture/ahead.rs:106`, section "Budgets of a smaller PC" in `docs/memory.md`. Checks: `cargo test --locked -p victory-gpu --features diagnostics` 428 passed, 1 failed (the known one, L9), 34 ignored; clippy clean with and without `diagnostics`; rustfmt: no new diffs on new lines. Independent verifier (Risk item 4): **no blockers**. A probe over 108 combinations (switch × `VICTORY_RESIDENCY_LIMITED` × RAM) differs from the base only with the switch off, ≤ 20 GiB and a value other than `0`. Nothing is freed before its GPU work is done: scratch chunks return at a host list's reset, after its submissions and the bury lag; what changes is how much is kept. Advisories: the docs wording (fixed: `=0` has no effect with `VICTORY_RESIDENCY=1`; the log line comes at first use), and D2. `descriptor::tests::records_copied_as_bytes_are_made_at_the_next_sync` failed once in four full runs and passed alone: a race on the global `SHADER_HEAPS` between tests, not in this diff. A real run is still needed (A3). Next: the user's answer to D2, then the T3.1 commit.
- **L13** 2026-11-26 D2 asked; the user chose, verbatim: "Tieni 1 GiB (Consigliato)" (option text: "Nel caso automatico la scratch resta a 1 GiB, come il bury lag. … Abbassarla diventa un sotto-task a parte, da misurare in A/B."). T3.1's first bullet rewritten. `spare_limit`/`spare_limit_for` (`host.rs`): `SPARE_KEPT` with `keep_freed` unless `VICTORY_RESIDENCY=1` and limited; the `keep_freed` doc, the `residency.rs` module doc and `docs/memory.md` say so. RED: 128 MiB ≠ 1 GiB; GREEN. Checks: full suite 429 passed, 1 failed (the known one, L9), 34 ignored; clippy clean with and without `diagnostics`; no new rustfmt diffs; `git diff --check` clean. No new verifier: the correction keeps more memory than before the decision, and both paths are pinned by tests. The five-minute keep of system-RAM caches still drops in the automatic case; it applies only with ≥ 12 GiB free. T3.1 total: 5 files, +117/−10.
- **L14** 2026-11-26 T3.1 committed locally: `978bf56` (`feat(gpu): apply the smaller-PC budgets on their own with 20 GiB of RAM or less`), alone in its commit (Risk item 4). No push, no PR (L10). Receipt-driven review is off (global): no review ran (disabled/unmanaged). Still owed: the real-run A/B on the 16 GB PC (A3), with `VICTORY_RESIDENCY_LIMITED=0` as the other run, watching device losses. Next: the user's go for the next task; T2 is still blocked (L6). T3.2–T3.4, T4.3, T6.1, T10.1, T14.1 need no game dump to write, but each needs a real run to measure.
- **L15** 2026-11-26 The user's go, verbatim: "vai ora con t3.2". Send memory is given back only from `card_done` (`host.rs:4926`), after the plan's submission ran; `give_back` trims only the idle `SPARE` list, so the smaller keep changes how much is kept, never when memory is freed (item 4 not touched). Written in `host/send.rs` (+ tests) and `docs/memory.md`, 2 files, about +62/−6. Checks: `cargo test --locked -p victory-gpu --features diagnostics` 432 passed, 1 failed (the known one, L9), 34 ignored; clippy clean with and without `diagnostics`; rustfmt: no new diffs on new lines; `git diff --check` clean. Independent verifier (Risk item 6): **no blockers**; a probe of 489 cases off the limited-and-not-on-card path differs from the base in none. Advisories: A1 → D3; the docs wording (fixed, and now names `VICTORY_SEND_BAR=1`); eviction drops the largest spare first, so on limited RAM a 256 MiB buffer goes as soon as any other comes back, and one of 256–768 MiB is never kept: more re-allocation, measurable only on a real run (A3). Next: the user's answer to D3, then the T3.2 commit.
- **L16** 2026-11-26 D3 asked; the user chose, verbatim: "Entrambi i percorsi (Consigliato)" (option text: "Come ora: vale anche con VICTORY_RESIDENCY=1, come i budget texture di draw.rs/ahead.rs. Riscrivo A4: restano invariati solo i guard contro i device loss (bury lag, spare scratch). …"). No code change; A4 reworded. T3.2 committed locally: `422116c` (`feat(gpu): keep less send memory where little RAM limits the budgets`), 2 files, +64/−6. No push, no PR (L10). Receipt-driven review is off (global): no review ran (disabled/unmanaged). Still owed: the real-run A/B on the 16 GB PC (A3) of T3.1 and T3.2 (`VICTORY_RESIDENCY_LIMITED=0` turns off both; for T3.2 alone compare builds `978bf56` and `422116c`), watching re-allocation of send memory. Next: the user's go; T2 still blocked (L6). Writable without a dump: T3.3, T3.4, T4.3, T6.1, T10.1, T14.1.
- **L17** 2026-11-26 The user's go, verbatim: "vai con t3.3". `pool.rs`: the STAGING pool keeps `min(limit, most)` empty blocks; `most` is now `staging_kept(limited_host_ram())` (2 or 8), so on limited RAM ≤ 2 on every path (between ticks via `rested`, at the residency tick, at the new tick); TEXTURES untouched. "Let limited RAM enable it" read narrowly: without `VICTORY_RESIDENCY=1` the `room()` tick now sweeps idle staging blocks (`idle_staging`), but memory-pressure sampling stays residency-only: `refresh()` would also run `trim_spare_chunks` (`host.rs:559`, against D2) and change texture prefetch (`draw.rs:2398`). Not done (verifier's option): a staging-only pressure check inside `room()`; it could save at most 64–128 MiB more, only under pressure; a later sub-task if a real run asks for it. Only whole blocks go, and a piece re-enters a block's free ranges only after `REST` (2.5 s), so nothing the card may read is freed. Checks: `cargo test --locked -p victory-gpu --features diagnostics` 434 passed, 1 failed (the known one, L9), 34 ignored; clippy clean with and without `diagnostics`; rustfmt 33 diffs, as at the base (none on new lines); `git diff --check` clean. Independent verifier (Risk item 6): **no blockers**. Advisories: the pressure half (above); docs wording (fixed: "at most 2 … instead of up to 8", since 2 were already kept with the card ≥ 85 % full; `VICTORY_SWEEP=0` named); nit, left as is: `room()` takes the STAGING `try_lock` even when not limited (a no-op once a second); on limited RAM, blocks are freed on the submitting thread at the sweep, plus more re-allocation: real run only (A3). Committed locally: `6550b6b` (`feat(gpu): keep fewer idle staging blocks where little RAM limits the budgets`), 2 files, +64/−4. No push, no PR (L10); receipt-driven review off (disabled/unmanaged). Still owed: real-run A/B of T3.1–T3.3 (A3). Next: the user's go. Writable without a dump: T3.4, T4.3, T6.1, T10.1, T14.1.
- **L18** 2026-11-26 The user's go, verbatim: "vai con t3.4". The spec gives no number: 256 MiB chosen (above). Snapshots are CPU `Vec<u8>`s given back only from `copy_back_done`, after the copy-back, so only how many idle buffers are kept changes (item 4 not touched). `limited_host_ram()` is read before `POOL` is locked. Checks: `cargo test --locked -p victory-gpu --features diagnostics` 436 passed, 1 failed (the known one, L9), 34 ignored; clippy clean with and without `diagnostics`; rustfmt 169 diffs, as at the base; `git diff --check` clean. Independent verifier (Risk item 6): **no blockers**; a probe of 789,328 cases (pools of 0–3 buffers × 16 sizes × 7 `most` values, plus 300,000 chained give-backs) found the not-limited path identical to the base. Advisories: the cap stops at the first buffer that would overflow instead of skipping it, so an idle buffer over ~82 MiB beside the heap's leaves only the heap's kept (as at 512 MiB, at a higher threshold; changing it would change the not-limited path); fewer small snapshots reused may bring back some allocation and page-fault cost: real run only (A3); nits fixed (test constant renamed `IDLE`; docs say "kept for reuse"). Committed locally: `c0b6b80` (`feat(gpu): keep fewer idle snapshot buffers where little RAM limits the budgets`), 2 files, +70/−12. No push, no PR (L10); receipt-driven review off (disabled/unmanaged). T3 is complete. Still owed: real-run A/B of T3.1–T3.4 (A3; `VICTORY_RESIDENCY_LIMITED=0` turns all off). Next: the user's go. Writable without a dump: T4.3, T6.1, T10.1, T14.1.
- **L19** 2026-11-26 The user's go, verbatim: "Procedi attentamente con T4.3". `warm.rs`: the default comes from `jobs_for(asked, cores, limited)`: `--jobs` as it is (at least 1, as before) and the RAM is then not asked; else two thirds of the logical cores, and at most `LITTLE_RAM_JOBS` = 4 where `limited_host_ram()` is true (the spec's upper end; a quarter of the target's 16 threads; `--jobs 3` stays available). Fixed, not core-scaled: the cap is about RAM, so a 32-thread PC with 16 GB also gets 4. The RAM rule is reached through a new `pub fn limited_host_ram()` in `victory_gpu::pipeline::known` (re-exported as `victory_hle::known_pipelines`, the module `warm` already uses); `residency` stays private. Only the parent process computes it; the workers get `--these`. Visible side effect: without `--jobs`, the parent now logs the one `host RAM budgets:` line on stderr (stdout unchanged but for the count). Help text of `--jobs` and `docs/memory.md` (Budgets of a smaller PC) updated. Checks: RED `little_ram_warms_with_at_most_4_processes` 10≠4 while `enough_ram_and_jobs_keep_their_process_counts` (old behaviour pinned: 16→10, 1→1, `--jobs 12`→12, `--jobs 0`→1, RAM not asked with `--jobs`) passed; GREEN. `cargo test --locked -p victory` 23+2+2 passed; `cargo test --locked -p victory-gpu --features diagnostics` 436 passed, 1 failed (the known one, L9), 34 ignored; clippy (`-p victory -p victory-gpu --all-targets`) clean with and without `diagnostics`; rustfmt 10/47/18 diffs, as at the base; `git diff --check` clean. Real binary on this PC (16,287 MiB, 16 threads; `VICTORY_CACHE_DIR` in a temp dir, `warm --limit 0`, no workers): default → 4 processes (`limited=true`); `VICTORY_RESIDENCY=1 VICTORY_RESIDENCY_LIMITED=1` → 4; `VICTORY_RESIDENCY_LIMITED=0` → 10, the base's number; limited with `--jobs 7` → 7 and no RAM line; `--jobs 0` → 1. Risk: none (requested default change; the added function only delegates), so no independent verifier. Committed locally: `8bf58dd` (`feat(warm): start at most 4 processes where little RAM limits the budgets`), 4 files, +52/−3. No push, no PR (L10); receipt-driven review off (disabled/unmanaged). Still owed: a real `victory warm` on this PC to see its peak memory and how much longer it takes (A3), and the real-run A/B of T3.1–T3.4. Next: the user's go. Writable without a dump: T6.1, T10.1, T14.1.
- **L20** 2026-11-26 The user's go, verbatim: "vai con t6.1". Checked first: the non-local budget was already logged at the start (`log_video_memory("right before the swap chain is made")`, at the title's first present); `GPUUploadHeapSupported` was logged by `Host::mapped_card_memory` ("card memory the CPU maps") only when a mapped card buffer was first wanted, so only with `VICTORY_WINDOWS_BAR_MB` or `VICTORY_SEND_BAR=1`: never in a default run. Change (`host.rs`, `host()`): right after the device is made, `mapped_card_memory()` and `log_video_memory("when the device is made")`, two lines side by side; existing lines unchanged (the swap-chain ones stay), the support is asked once as before (same value, earlier). Placed at device creation rather than at the swap chain so every process with a host logs it and it could be seen here without the title. `docs/memory.md` (What to read) gains the `card memory the CPU maps` row. Test-first exception: the effect is a log line whose value depends on the hardware; `victory-gpu` tests have no log capture (adding `tracing-subscriber` would be a new dependency, item 5), so no meaningful RED; checked on the real binary instead. Checks: `cargo test --locked -p victory-gpu --features diagnostics` 436 passed, 1 failed (the known one, L9), 34 ignored; clippy (`-p victory-gpu -p victory --all-targets`) clean with and without `diagnostics`; rustfmt 524 diffs for `host.rs` with its child modules, as at the base (none on new lines); `git diff --check` clean. **Evidence on this PC** (`victory warm --limit 0`, temp `VICTORY_CACHE_DIR`): `host D3D12 adapter adapter="AMD Radeon RX 6800" vendor=0x1002 device=0x73bf vram_mb=16338`, then `card memory the CPU maps supported=false`, then `video memory as the system counts it, when the device is made: the card's own: budget 15570 MB, in use 2 MB, 7913 MB could still be reserved, 0 MB reserved; the PC's shared with the card: budget 7480 MB, in use 0 MB, 3868 MB could still be reserved, 0 MB reserved`. A throwaway probe (reverted, not committed) logged `answered=true raw=false`: the D3D12 runtime knows `OPTIONS16` and the system/driver offers no GPU upload heap (typically Resizable BAR off in the firmware, or not offered by the platform). So T6.2 does not apply as things stand and T6.3 is the path, unless Resizable BAR can be turned on here (the user's call). L2's hard wall: the shared budget is 7,480 MB (~46 % of 16,287 MiB), confirmed at device creation; its use in gameplay is still T2.1. Risk: none (two read-only queries and two log lines at device creation), so no independent verifier. Committed locally: `ea5d294` (`feat(gpu): log at the start whether the CPU can map the card's memory`), 2 files, +12/−2. No push, no PR (L10); receipt-driven review off (disabled/unmanaged). Next: the user's go. Writable without a dump: T6.3 (now the T6 path), T10.1, T14.1.
- **L21** 2026-11-26 The user's go, verbatim: "vai con t6.3". Implemented, not committed: `shadow.rs` `grid(kb, limited)` (unset/invalid `VICTORY_WINDOW_KB` → 1 MiB `LITTLE_RAM_WINDOW` where limited; valid values win) and `tails_for(asked, limited)` (`1` on, `0` off, else `limited`), both from `limited_host_ram()` in their OnceLocks; `docs/memory.md` updated. No condition on GPU upload heap support: T6.2 is not implemented, so a limited PC with Resizable BAR also gets these (BAR windows stay opt-in). RED: `little_ram_cuts_windows_on_a_1_mib_grid` 4 MiB≠1 MiB and `little_ram_makes_tails_unless_turned_off` failed while the old-behaviour tests (`the_grid_is_a_power_of_two_or_the_default`, `enough_ram_makes_tails_only_when_asked`) passed; GREEN. Suite 439 passed, 1 failed (L9), 34 ignored; clippy clean with and without `diagnostics`; rustfmt 169 as at the base; `git diff --check` clean; a throwaway probe (reverted) of the real OnceLocks on this PC: default 1024 KiB/tails on; `VICTORY_RESIDENCY_LIMITED=0` 4096/off; `VICTORY_WINDOW_KB=4096 VICTORY_WINDOW_TAILS=0` 4096/off. Budget left out at first (parent: it only keeps more). Independent verifier (Risk item 6): items 2–3 pass (not-limited path equal to the base over 70,033 cases incl. non-UTF-8; inits before `LOOSE`, values fixed per process); item 4 advisory, no concrete defect (root views keep their copy with the slot, `draw.rs`; shorter tails go idle; GPU writes in one window are not seen by an overlapping one within a submission, but no shader writes windows, `shadow.rs:444-447`; more `LOOSE` write-lock traffic and possibly duplicate bytes where a cell is asked with and without a length: the memory line's cover vs window bytes shows it, A3); item 5 docs nits fixed (grid applies to asks with a length; both switches needed to restore the old windows; the `window()` shortcut reworded); item 1 **blocker for the user**: the budget is right to leave out only for Watch; in High a small budget lowers window RAM (D4). An explicit `0` must then mean off (`window_budget` maps `0` to unset today). Verifier scratch removed. Waiting on D4 before committing.
- **L22** 2026-11-27 D4 asked; the user chose, verbatim: "256 MiB (Consigliato)" (option text: "In Watch tiene fino a 256 MiB di finestre inattive in più (quando c'è margine); in High taglia a 2 s tenendo al massimo 128 MiB delle più recenti, come cuscinetto contro le ricopie. VICTORY_WINDOW_BUDGET_MB=0 lo spegne (oggi 0 vale come 'non impostato': lo cambio solo con poca RAM)."). `shadow.rs`: `window_budget()` → `budget_for(asked, limited)`: parsed `0` none, positive that many MiB (saturating), unset or not a number `LITTLE_RAM_WINDOW_BUDGET` (256 MiB) where limited, else none. `ram_sample()` now runs in `let_go_idle` on limited PCs too: once a second (the sweep is throttled, `host.rs:546-553`), so negligible. `docs/memory.md` names the budget's effects. RED `little_ram_caps_idle_windows_at_256_mib` None≠Some(256 MiB) while `enough_ram_caps_idle_windows_only_when_asked` (old mapping pinned) passed; GREEN. Suite 441 passed, 1 failed (L9), 34 ignored; clippy clean with and without `diagnostics`; rustfmt 169 as at the base; `git diff --check` clean; LF kept (a Python rewrite had turned `shadow.rs` CRLF once; fixed before any commit). Throwaway probe (reverted) of the real OnceLocks on this PC: default `grid 1024 KiB, tails on, budget 256 MiB`; `VICTORY_WINDOW_BUDGET_MB=0` → none; `=64` → 64; `VICTORY_RESIDENCY_LIMITED=0` → `4096, off, none`. Verifier recheck limited to item 1: PASS (a) not-limited mapping equal to the base over 100,020 values; (b) explicit `0` is none where limited; (c) doc comments right; docs nit fixed ("with 2 GiB or more free"). Both verifier scratch dirs removed. Risk: item 6 (more re-copies and `LOOSE` write-lock traffic, possible duplicate bytes across windows; real run only). Committed locally: `7225e77` (`feat(gpu): smaller windows of title memory where little RAM limits the budgets`), 2 files, +138/−24, alone in its commit. No push, no PR (L10); receipt-driven review off (disabled/unmanaged). Still owed (A3): real-run A/B of T6.3 on this PC: the memory line's window bytes and cover, copies, frame time; each part has its own switch (`VICTORY_WINDOW_KB=4096`, `VICTORY_WINDOW_TAILS=0`, `VICTORY_WINDOW_BUDGET_MB=0`), `VICTORY_RESIDENCY_LIMITED=0` turns all off. Next: the user's go. Writable without a dump: T10.1, T14.1.
- **L23** 2026-11-27 The user's go, verbatim: "vai con t10.1". Checked first: no switch turns the early start off; only `VICTORY_EARLY_ALL=1` (start all) exists. `library.rs`: `wanted_early` → `early_for(early_start(), all, listed)` = `on && (all || listed())`; `early_start()` is on unless `VICTORY_EARLY_PIPELINES=0` (the repo's `=0` convention). Off: `make::early` starts none, the list is not looked at for it, but `note_used` still records and saves `early-pipelines.txt` (for `victory warm --used` and for turning it back on). Off wins over `VICTORY_EARLY_ALL=1`, with a one-time warning ("VICTORY_EARLY_ALL=1 is ignored: VICTORY_EARLY_PIPELINES=0 turns the early start off"), so the explicit option is not silently ignored. The existing `title pipelines to start early` line is unchanged when on; when off the line reads `title pipelines listed for an early start, which is off (VICTORY_EARLY_PIPELINES=0)`. Docs: comment where it is read; `docs/memory.md` gains `### Switches to try on a smaller PC`. RED `the_early_start_off_starts_none` (stub ignoring `on`: the list was asked) while `the_early_start_on_starts_the_listed_or_all` (old behaviour pinned: listed, unlisted, ALL without asking the list) passed; GREEN. Suite 443 passed, 1 failed (L9), 34 ignored; clippy clean with and without `diagnostics`; rustfmt 30 as at the base; `git diff --check` clean; LF. Throwaway probe (reverted) of the real OnceLocks, unlisted key: default `on/false`; `VICTORY_EARLY_PIPELINES=0` `off/false`; `VICTORY_EARLY_ALL=1` `on/true` (as before); both set `off/false`; `=1` `on/false`. Risk: none (new switch; default and `VICTORY_EARLY_ALL` unchanged), so no independent verifier. Committed locally: `da82bd2` (`feat(gpu): add VICTORY_EARLY_PIPELINES=0 to turn the early pipeline start off`), 2 files, +72/−6. No push, no PR (L10); receipt-driven review off (disabled/unmanaged). Still owed (A3): a real-run A/B with `VICTORY_EARLY_PIPELINES=0` (private bytes, the pipeline library's size, frames left out and waits in the first minutes). Next: the user's go. Writable without a dump: T14.1.
- **L24** 2026-11-27 The user's go, verbatim: "vai con t14.1". Checked first: in a release build device-removed data and the book do not exist (`dred_*` are `cfg!(feature = "diagnostics")`, `book` is `#[cfg(all(windows, feature = "diagnostics"))]`), so leaving out `VICTORY_D3D12_DRED` matters for `-LowRam -Build diag`. `play.ps1`: `-LowRam` removes `VICTORY_D3D12_DRED` from the settings and sets `$Build = 'release'` only when `-Build` was not passed (`$PSBoundParameters`), so an explicit `-Build` wins; it runs before `-More`, which still wins. Help text in the script's header; README ("How to run it") and `docs/memory.md` ("Running": `-LowRam -Build diag` to measure on a 16 GB PC). No test runner for scripts: a functional harness in a `mktemp -d` scratch (removed) with a fake `victory.exe` (a small Rust program printing its build folder, its arguments and the `VICTORY_*` it gets) and copies of the base and new script. RED: base `-LowRam` → "Impossibile trovare un parametro corrispondente al nome 'LowRam'". Differential, base vs new, identical output for no flags (diag, DRED light, 18 vars), `-Build release`, `-Safe -RayTracing`, `-More @{VICTORY_D3D12_DRED='faults'}`. New: `-LowRam` → release, no DRED (17 vars); `-LowRam -Build diag` → diag, no DRED; `-LowRam -Build release` → release, no DRED; `-LowRam -More @{VICTORY_D3D12_DRED='light'}` → release, DRED light; `-LowRam -Safe` → release, Safe's switches, no DRED. Parser: 0 errors; `play.ps1` stays CRLF in the worktree (`.gitattributes`); `git diff --check` clean. Risk: none (new flag; existing flags unchanged, shown by the differential), so no independent verifier. Committed locally: `9b2afe9` (`feat(scripts): add play.ps1 -LowRam for a PC with 16 GB of RAM`), 3 files, +17. No push, no PR (L10); receipt-driven review off (disabled/unmanaged). All tasks writable without a dump are done: T3.1–T3.4, T4.3, T6.1, T6.3, T10.1, T14.1. Still owed (A3): the real-run A/Bs on this PC (now with `scripts\play.ps1 -LowRam -Build diag`, the T1.3 protocol). Next: the user's go; T14.2 needs T3–T6's measurements; T2 still blocked (L6).
- **L25** 2026-11-27 A game dump is now on this PC; runs 1–4 lost the device while loading (`odd/reports/gpu-device-reset-16gb.md`). The user set a six-step plan; steps 1–2 are done there (runs 3–4: commit pinned at the limit, kernel memory failures, our growth unbounded). The user's go for step 3, verbatim: "Si punto 3". Added S6, T6.5 (measure the holders) and T6.6 (fix). Findings that frame it: `let_go_idle` frees a window only if no `Arc` clone and no descriptor slot holds it, and it is idle; in run 3 nearly every window failed both holder tests, so the budget had nothing to pick from (it was not ignored). Run 4: windows 12 MB → 3,188 MB in 19 s, 0 let go. T6.5 route: one read-only explorer (Mapping trigger), then inline.
- **L26** 2026-11-27 The user allowed up to 4 agents at once (S7). Two read-only explorers started on the debug-layer errors of runs 3–4 (report, Run 3 and Run 4): id 538 (a missing barrier: a card copy of a title buffer copied into, then read as a compute root SRV in the same submission) and id 646 (a STATIC SRV descriptor range set while its slot still holds a UAV). They become tasks once their causes are mapped. Step 5 (T5.x) stays after T6.5/T6.6: parked and buried lists are among the suspected window holders, so the two share code. The user's go for step 4, verbatim: "Sì, parti col punto 4 in parallelo". T4.1 inline; T4.2 one bounded writer (A5: at most 4 workers where limited). `docs/memory.md` is owned by the parent; the writer returns its text.
- **L27** 2026-11-27 Explorer map for T6.5 (parent spot check of `draw.rs:859-948`, verified): the heap buffer pass keeps, per title buffer-view slot, a clone of the window it shows (`BufferSweep.ranges`, no time-based release; a full re-look every 16 passes), makes a host slot that keeps the window's buffer (`mirror(…, true)`), and asks for the window again (refreshing `used`). Title slots keep a buffer until the title rewrites the slot; released dynamic slots until the ring comes round; then the bury lag. Parked lists hold no windows; buried lists (the newest 64 flights, `land()`) and "elsewhere" lists do until recycled or reset. Leading suspect: the heap pass. T6.5 written (counters only, diagnostics); T4.1 written. Checks: `cargo test --locked -p victory-gpu --features diagnostics` 449 passed, 1 failed (the known one, L9), 34 ignored; clippy clean with and without `diagnostics`; rustfmt: no diffs on changed lines (after reflowing them); `git diff --check` clean. Debug-layer explorers: id 538 → T16.1 (`place_copy` leaves a card buffer in COPY_DEST for the compare list's root SRV); id 646 → T16.2 (the ambient stand-in binds a UAV as a STATIC SRV table). One independent verifier for T6.5 and T4.1 started (Risk items 4 and 6). Run 5 is planned with the T6.5 counters, T4.1 and T4.2 once T4.2 lands; `VICTORY_PIPELINE_WORKERS=10` can undo T4.1 alone in a later run.
- **L28** 2026-11-27 T4.2 writer returned `done` (2 files, +252/−23; surfaces respected). Its checks: `cargo test --locked -p victory-formats` 42 passed, 5 ignored; `-p victory-hle` 159+1+1 passed, 2 ignored, the same with `diagnostics`; clippy clean both ways; rustfmt: no new hunks; `git diff --check` clean. Parent spot check: `cargo test --locked -p victory-hle --lib dstorage` 22 passed, 1 ignored. Cap chosen by the writer: 8 MiB per buffer (holds BCPack records of a 2048×2048 BC7 level; anything larger behaves as before). Writer's open points: BCPack is CPU-bound (4 workers ≈ a quarter of 16's throughput: watch pop-in and `bcpack_workers`); request sizes unmeasured (`VICTORY_DSTORAGE_LOG` `R` lines); `into_pages` still allocates per request for scattered pages (not named by T4.2). Native assessment (`gentle-ai review assess`, untracked excluded, `--escalate-item 4`): `high` (agent_escalation item 4, process_boundary); receipt-driven review is off (global), so no native review: one independent verifier for T4.2 started. Writer scratch outside the worktree removed by the parent. `docs/memory.md` gains the writer's paragraph.
- **L29** 2026-11-27 The PC lost power; nothing was lost (tree, diag build, scripts); both verifiers resumed from their transcripts. **T4.2 verifier: no blockers.** S1 pass (code; RAM saved owed to a real run), A5 pass (257 core values equal to the base when not limited), item 4 pass (scratch borrows end inside `execute`, then `trim()`, then completion; destinations get copies), errors pass (`trim()` on every return), memory bound pass. Probes: BCPack 376 cases, 2,256 reused-buffer comparisons equal to the base; DirectStorage 140 cases, 840 comparisons equal. Advisories: scratch now kept on every PC (up to 384 MiB at 16 threads where not limited); +16–24 MiB peak per worker during some requests; BCPack ceiling 4 cores where limited, and no switch for the DirectStorage count alone (only `VICTORY_RESIDENCY_LIMITED=0`). **T6.5/T4.1 verifier:** T4.1 pass (27,136 cases equal to the base when not limited); T6.5 code pass (no deadlock, no lock-order cycle, release unchanged, classification sound), but **B1**: the line did not split list state or comparison, so S6's "le 657 command list sepolte" could not be isolated. Advisories: snapshots at different moments; one key per copy assumed (true today); the busy suffix too narrow and a poisoned pass lock counted busy forever; raw twins documented wrongly; walk cost 25–146 ms per memory line under a shared read of the heap table; "free to go" with `VICTORY_SWEEP=0`; the `pipeline workers` line gains `limited=` (kept: an added field); with `VICTORY_PIPELINE_WORKERS` set on a limited PC the slow limit was 1 (base 2); docs "1 instead of 2" true only at 12–17 threads; flaky tests also at the base (`views_off_their_elements_get_a_copy_of_their_bytes` ~2–3 %, `real_waits_are_recorded_with_who_ended_them` and `a_view_mapped_beside_a_guarded_one_makes_it_check_again` under load). **One correction batch:** B1: `host::line_holders` (buried lists in `LINE.landed`, lists of flights in `LINE.line`, card plans, ranges written back, card steps; lists' keeps by `IUnknown` pointer; try-locks only), `HostList::window_holders` (Refresh, GpuWrite, Placed steps; `kept`), `Detached::state`, `State::root_holders`, `Taken::window_copies`; `Held` now `pass, buried, flying, card, elsewhere, title_slots, dynamic_slots, list_keeps, other_refs, recent` from a `Counts` input; tests rewritten (5 pass; no RED observed for the split: written with the code). Advisories fixed in the same batch: "left out" names exactly what was busy (heap table, passes, the line, lists being recorded); a poisoned pass lock is still read; raw twins doc; `slow_limit_for(asked, processors, limited)`: with `VICTORY_PIPELINE_WORKERS` set the slow limit is the larger PC's quarter (RED 1≠2, GREEN), so `VICTORY_PIPELINE_WORKERS=10` undoes T4.1 alone; docs wording. Checks running; then one recheck limited to B1.
- **L30** 2026-11-27 After the correction batch: `cargo test --locked -p victory-gpu --features diagnostics` 450 passed, 1 failed (the known one, L9), 34 ignored; clippy clean with and without `diagnostics`; rustfmt clean on changed lines (rustfmt's changes applied only inside changed lines; `descriptor/host.rs:2943` is the pre-existing `kept_in`); `git diff --check` clean. Committed locally, each alone (Risk items 6, and 4+6): `d863b8d` T4.1 (+75/−14 with its docs sentence), `0f2b97c` T4.2 (+261/−24 with its docs paragraph). No push, no PR (L10); receipt-driven review off (disabled/unmanaged). T6.5 waits for the verifier's recheck limited to B1 before its commit.
- **L31** 2026-11-27 Recheck limited to B1: **B1 resolved** (buried lists, lists in flight, elsewhere and the card's comparisons are told apart; slots split by heap). T4.1 slow-limit correction: 80,640 cases, 0 differences. **New blocker B2** in the corrected code: card steps (`VICTORY_CARD_STEPS=2`, a `play.ps1` default) put `Step::Refresh`/`GpuWrite` clones in `Taken.own.list` (`card_steps.rs:807,813`) until `Taken::landed`; `line_holders` counts only `Taken.copied`, so those windows show as "elsewhere". One-line fix: also walk `own.list().window_holders(&mut out.card, &mut out.kept)`. Per the correction bounds a new finding earns no second correction: it goes to the user as one decision. Advisories: the meter holds `LINE` 1.4–36 ms per memory line (submission waits; diagnostics only; also affects the T1.3 frame-time run); list keeps not split buried vs in flight; landing flights briefly in "elsewhere"; "being recorded into" label inaccurate for closed lists; runs of spaces in the line (as the base's).
- **L32** 2026-11-27 B2 asked as one decision; the user chose, verbatim: "Correggi e committa (Consigliato)" (option text: "Aggiungo una riga in line_holders che conta anche i passi della lista dei card steps, rieseguo test e clippy, faccio il commit di T6.5 e ricompilo per il run 5. Niente nuovo giro di verifica."). Fixed: `line_holders` also walks `own.list().window_holders(&mut out.card, &mut out.kept)` (a busy list counted). Also fixed: the new log line's `\` continuations had been lost in a scripted rewrite (runs of spaces); restored. Checks: `cargo test --locked -p victory-gpu --features diagnostics` 450 passed, 1 failed (the known one, L9), 34 ignored; clippy clean both ways; rustfmt clean on changed lines; `git diff --check` clean. No further verifier round (user's decision). Committed locally: `5a5e24e` (T6.5, 9 files, +601/−1). No push, no PR (L10); receipt-driven review off (disabled/unmanaged). Diag build rebuilt for run 5 (T6.5 counters, T4.1, T4.2).
- **L33** 2026-11-27 Run 5 (`odd/reports/gpu-device-reset-16gb.md`, Run 5; logs `run5-*`): diag build with T4.1, T4.2, T6.5; other applications closed; 9,062 MB committed before the start. The device went 1 min 45 s after start (runs 3–4: 1:58, 1:40), same phase, `DXGI_ERROR_DEVICE_RESET`, 32 × `Kernel memory failure`; `workers=4 limited=true` for both pipelines and DirectStorage. T4.1 and T4.2 did not move the reset. **Commit was not at its limit** (2,130 MB left, pagefile unchanged) while free RAM was 46–430 MB and paging peaked at ~250,000 pages/s: what runs out is physical RAM (GPU-visible system memory must be resident), commit at the limit in runs 3–4 was a symptom. **T6.5 answer**: last holder line before the reset: 1,345 windows (1,632 MB); heap pass 1,340 (1,615 MB), buried lists 1,341 (1,617 MB), title slots 1,340 (1,615 MB), asked within 2,000 ms or 4 frames 1,340 (1,615 MB), elsewhere 43 (60 MB), dynamic slots 68 (112 MB), other references 42 (68 MB), free 0, heap pass alone 0 (because buried lists hold the same windows). All four holders come from `heap_buffer_pass`: its per-slot clones, the refreshes it queues (held by lists until recycled after the bury lag), the host slots it makes, and its re-asks. Windows 12 (24 MB) → 1,345 (1,632 MB) in under 10 s. S6's "657 command list sepolte" hold windows only as carriers of the heap pass's refreshes. Next: T6.6 design (how to bound the heap pass's windows without GPU page faults), mapped by one read-only explorer (Mapping trigger), then a user decision if the options trade off.
- **L34** 2026-11-27 T6.6 options mapped (one read-only explorer; parent spot check of the run 5 log line 5683, verified: `buffer views of the heap made ready for shaders that pick them by index slots=82123 views=72281 copies=4753 mb=1786 ms=4618` at 11:30:19.75). The burst is the heap pass's **first full sweep** (`passes == 0` takes every buffer slot), not a slow build-up; before it the pass did no work. The 1,632 MB of windows lie over 1,183 MB of title memory (~449 MB duplicated) and only 748 MB of their pages were ever copied. The same pass also makes title-buffer copies (all host copies 198 → 2,692 MB), which `let_go_idle` never frees. A sweep that frees afterwards cannot catch a 5–10 s burst at ~1 fps (4 idle frames plus two bury lags); only limiting what is made can. Safe forgetting of a buffer slot exists (`HostHeap::unmake`, a null of the right kind; never `make_null`, a Texture2D null). Options: **A** cap the new copy bytes each pass may make where RAM is limited, a trickle in the High band, deferred slots stay null (as they are before any pass) and are tried next pass: bounds the burst, frees nothing (no page fault), shaders picking a deferred slot read zeros for a while (wrong pixels or geometry while loading; a hang if data drives control flow), ~120–180 lines. **B** fewer duplicate bytes: first a no-code A/B with `VICTORY_WINDOW_KB=256`, then reuse of covering windows (~100–200 lines): up to ~449 MB overlap plus padding, shrinks but does not cap. **C** drop the pass's `Step::Refresh` clones when a list lands (~20–30 lines): removes one holder, saves nothing alone. **D** forget windows under pressure (`unmake`): thrash or zeros without a demand signal. **E** shaders report the slots they pick (as `SLOT_FAULTS` does for pages): exact demand, 300–600 lines in two crates. **F** zero-copy (T6.4): constraints of `port.rs` (below 4 GiB, one stretch, locked pages, past device removals). Explorer's recommendation: A (gated to limited RAM, trickle in High), the B A/B, C; D only with E; F last. Caution: the pass explains ~2.7 GB of the 1.8 → 6.1 GB growth of shared memory in run 5 (host textures +1.3 GB, upload buffers, allocators the rest), so A alone may not prevent the reset. Product decision for the user (the zeros trade-off).
- **L35** 2026-11-27 The user chose option A for T6.6 (S8). A6 sets the budgets. T6.6 (A) and T6.7 (C) go to one bounded writer, two units with their own tests, each committed alone (Risk items 4 and 6). Route reason: the parent context is far past the ~150k backstop, so the next bounded unit is delegated.
- **L36** 2026-11-27 T6.6 and T6.7 writer returned `done` (5 files, +559/−11; surfaces respected: `draw.rs`, `shadow.rs`, `descriptor/host.rs`, `host.rs`, `docs/memory.md`). T6.6: `pass_budget_for(asked, limited, band)` (A6), own band static `pass_band`, per-thread `shadow::made_here()` bumped where `lookup`/`loose` take a `shared_buffer`, shared atomic `CopyBudget` (overshoot ≈ one copy per thread), `copy_ready`/`shadow::find_made` (no creation), `BufferSweep.deferred` looked at first next pass, new line `heap pass: slots deferred over the copy budget` (≤ 1/s); exact copies (`view_home`) outside the budget. T6.7: `Deferred::landed()` drops `Refresh` steps of **windows only** and clears `refreshed`, from `lists_landed()` at both landing sites; deviation from the task line, accepted by the parent: `shadow::exact` copies are dropped by their table when nothing holds them, so a list's clone is what keeps them for the bury lag. RED: `the_heap_pass_budget_follows_the_ram_band_where_little_ram_limits_the_budgets` None≠Some(256 MiB), `over_the_copy_budget_slots_whose_copy_is_new_wait_for_the_next_pass`, `a_landed_list_lets_its_refreshes_of_windows_go` 4≠3; old behaviour pinned by `without_a_cap_every_slot_is_made_and_none_waits`, `a_list_not_landed_keeps_its_refreshes`; GREEN. Writer checks: suite with `diagnostics` 455 passed, 1 failed (L9), 34 ignored; without 393 passed, 1 failed (L9); clippy clean both ways; rustfmt no diffs on changed lines; `git diff --check` clean. Parent spot check: the 5 new tests pass. Native assessment: `high` (executable_change, agent_escalation item 4); receipt-driven review off: one independent verifier started. Writer scratch removed by the parent.
- **L37** 2026-11-27 T6.6/T6.7 verifier: **no blockers**. T6.6 pass, T6.7 pass (limiting the drop to windows is right), S8 pass, A6 pass (600,522 cases), S6 pass at code level (its effect on the reset owed to a run). Probes: 20,000 random passes equal to the base loop with no cap; deferral over 213,727 passes, every slot eventually made; `find_made` equal to `loose` over 160,000 asks; overshoot under one copy per thread. Concurrency: `each_view` runs each job to completion on one thread, so the per-thread delta is exact; the only new lock (`pass_band`) is a leaf. T6.7: a landed host list is never submitted again; only diagnostics and `reset` touch its steps after landing. Advisories: overshoot can be one large title-buffer copy per thread (docs said "at most": fixed to "about … it can go over by one copy per thread"); deferred slots drain by slot number, not age; a duplicate-slot race heals next pass; copies that cost no RAM (in-place, port, mapped card; opt-in) still wait a pass; per-pass cost while slots wait (watch the heap pass time in run 6); docs overstated what buried lists hold (fixed); the existing `slots=` field includes re-looked deferred slots while deferral is active; unparseable `VICTORY_HEAP_PASS_MB` treated as unset (as other switches); `VICTORY_INPLACE` edge (off by default). Commits, each alone (Risk items 4+6, 4): `02876fb` T6.6 (4 files, +446/−10; checked to compile alone in a temporary worktree, removed), `1be3528` T6.7 (3 files, +114/−1). No push, no PR (L10); receipt-driven review off (disabled/unmanaged). Diag build rebuilt for run 6. Verifier and writer scratch removed by the parent.
- **L38** 2026-11-27 Run 6 (report, Run 6; logs `run6-*`): build with T6.6 and T6.7, other applications closed, 10,394 MB committed before the start. The cap acted (band High, 32 MiB per pass; 62,079 slots deferred at first, 47,908 still waiting at the reset), yet the device went at 1 min 46 s, same phase, 9 × `Kernel memory failure`. Against run 5 at the last memory line: windows 1,632 → 736 MB, host copies 2,692 → 1,714 MB, shared buffers made 2,924 → 1,901 MB, shared GPU memory at the reset ~6.0 → ~4.9 GB; host textures 3,936 → 4,399 MB; private bytes at the reset 22.8 → 21.9 GB; host lists alive 1,165 → 1,528 (buried 306 → 508, parked 137 → 305), "private bytes grew … while lists were made" 9,954 → 13,225 MB, sum of each list's largest recording 79,535 calls. Free RAM 136–1,190 MB, paging up to ~290,000 pages/s, commit within 952 MB of the limit. Windows left: heap pass 285 (332 MB); dynamic slots 398 (700 MB) and elsewhere 287 (478 MB), i.e. made by draws now. Reading: T6.6 took ~1 GB off the burst, not enough on its own; the next consumers by size are the host lists' allocators (T5), host textures (T7) and upload buffers (T13.1). Debug layer: 8 × id 646 (T16.2), 3 × id 538 (T16.1).
- **L39** 2026-11-27 Asked how to go on after run 6; the user chose, verbatim: "Punto 5: allocator (Consigliato)" (option text: "T5.1 e poi T5.2: distruggere le liste inattive e rilasciare l'host list quando una lista del titolo resta ferma (305 parcheggiate, 508 sepolte; registrazioni raddoppiate). È il consumatore più grande che resta e libera memoria per davvero. Rischio: concorrenza (item 4)."). T5.1 and T5.2 go to one bounded writer, two units, each committed alone (Risk item 4); route reason: the long-session backstop. `host_list()` is read in `list.rs` (16), `queue.rs` (6), `indirect.rs` (4), `queue/behind.rs` (1), `copystat.rs` (1).
- **L40** 2026-11-27 The user, verbatim: "Prima di inziare nuove punti vorrei continuare in una nuova sesione". Paused before T5: no writer was started, the tree is clean apart from this document and the report (untracked `odd/`, `.atl/`). Resume in a new session: read this document (Specs, Tasks, L25–L40) and `odd/reports/gpu-device-reset-16gb.md` (Runs 3–6); next is T5.1 then T5.2 by one bounded writer, surfaces `crates/victory-gpu/src/{list.rs,list/thin.rs,host.rs,queue.rs,queue/behind.rs,indirect.rs,copystat.rs}` and `docs/memory.md`, then a verifier (Risk item 4) and run 7 with the same launcher (session scratchpad `run6/run6.sh`; copies of earlier launchers and counters in `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\`). Open as well: T16.1, T16.2 (debug-layer bugs, waiting for a go), plan step 6 (safety valve).
- **L41** 2026-11-27 New session. The user's go, verbatim: "Prossimo passo, già deciso: il punto 5, cioè T5.1 e poi T5.2 (allocator delle host list), con un writer dedicato, file e verifiche come scritto in L40. Poi un verificatore indipendente (rischio item 4), un commit per task, la build diag e il run 7, che lancio io dopo aver chiuso gli altri programmi." and "Puoi usare fino a 4 agenti in parallelo. Niente push e niente PR." T5.1 and T5.2 went to one bounded writer (Writer trigger (b)), with baseline `1be3528` and the surfaces of L40. One writer, not two, because both units edit `list.rs` and `host.rs`. A7 set: like A4 and every earlier low-RAM change, both apply only where little RAM limits the budgets. Before starting T5.2, the writer saves T5.1's diff as a patch, so each task lands in its own commit.
- **L42** 2026-11-27 The T5.1/T5.2 writer returned `done`: 6 files, +328/−46, within its surfaces (`indirect.rs` and `queue/behind.rs` needed no change: the L39 counts for `indirect.rs` and `copystat.rs` were test names, not callers).
  - **T5.1:** `Idle` records when a list entered the pool; `stale_idle(since, now, limited)` and `IDLE_FOR_MS = 2_000`. `list::let_go_idle(now)`, called from `host::sweep()`, drains the oldest entries under the `IDLE` lock and drops them after it. `SWEPT` counts lists, calls and scratch for a new clause on the `memory, host lists:` line. `pools_for(asked)` is a pure refactor.
  - **T5.2:** `taking_for(holds, limited)` → `Park | LetGo | Again`. Where limited, a sent title list holds no host list. At the title's reset, `parked_list()` (`fresh_list` + `close` + `Parked`) runs before the existing `host.reset()`. `run_in_place` is used at the three in-place runs in `queue.rs`. `let_go_unsent` recycles a THIN back list's never-sent host list at `Recording::drop`.
  - **RED:** `little_ram_destroys_host_lists_idle_for_more_than_2_s` 0≠2; `the_host_list_line_names_each_count` E0061; `little_ram_lets_a_sent_list_hold_no_host_list_until_its_reset` Park≠LetGo; `little_ram_runs_an_empty_host_list_for_a_list_sent_again_without_a_reset` Park≠Again. **Pins:** `enough_ram_keeps_idle_host_lists_in_the_pool`, `the_list_pool_switch_keeps_its_meaning`, `enough_ram_parks_a_host_list_on_a_sent_list`. GREEN.
  - **Writer's checks:** with `diagnostics` 461 passed, 1 failed (L9); the same with `VICTORY_RESIDENCY_LIMITED=0`; without `diagnostics` 399 passed, 1 failed (L9); clippy clean both ways; rustfmt no diffs on its lines; `git diff --check` clean.
  - **Differential harness** (real D3D12 title lists, base against the change): identical at `=0`. At `=1`, only the counts of host lists kept differ, not what runs or its order.
  - **Writer's open points for the verifier:** the T5.1 drop skips `retire` (safe only if pooled lists finished on the GPU); up to 512 lists destroyed in one tick inside `Host::submit`; the `let_go_unsent` invariant. Where limited, illegal calls on a sent, not-reset list record nothing (`close` twice: no-op instead of a fatal `fail`; `defer_write` writes at once).
  - **Parent:** spot check, the 7 new tests pass. T5.1 patch kept at the session scratchpad `t5/t51.patch`. Native assessment (untracked excluded, `--escalate-item 4`): `high` (process_boundary, agent_escalation), 6 paths, 374 lines; receipt-driven review off (global), so no native review: one independent verifier started with the whole document and baseline `1be3528`. Writer scratch outside the worktree removed by the parent.
- **L43** 2026-11-27 T5.1/T5.2 verifier: **no blockers**.
  - **Verdicts:** T5.1 pass, T5.2 pass, S1 pass (contributes; RAM saved owed to run 7, A3), A4/A7 pass. Item 4 pass: pooled lists come only from `recycle`, after the bury lag or a waited `execute` (`queue.rs:401`); the sweep runs only with no flights in the air; no lock-order inversion; THIN back lists run only through `jobs_of` → `detach`/`detach_parts`.
  - **Probes** (real title API calls, base against change × limited/`VICTORY_RESIDENCY_LIMITED=0` × relay off/`2`, plus `VICTORY_LIST_POOL=0` and THIN; debug layer on): images identical everywhere; counts identical where not limited; where limited only parked 1→0 per sent list and a never-sent THIN host list goes to the pool. Clippy clean both ways; rustfmt hunk counts equal to the base; `cargo test -p victory-gpu` 399 passed, 1 failed (L9).
  - **Advisories:**
    - A1: one tick destroys up to 512 lists under `Host::submitted` (measured 163–167 ms).
    - A2: the new tests go through helpers only.
    - A3: a failed `parked_list()` at reset records silently with no host.
    - A4: `run_in_place` takes `&mut List` while a `&HostList` into it may be alive (UB by Rust's rules).
    - A5: capture naming on the held path loses the host-list link.
    - A6: three doc inaccuracies.
    - A7: T5.1 alone should free little during loading (pool 0–81 in run 6); T5.2 is the larger lever.
  - **Parent:** one correction batch for A1–A6 (as L29: advisories fixed in the same batch), by the same writer. A1 is capped at 64 lists per tick. The T5.1 fixes are rebuilt into `t51.patch` so each task keeps its own commit. No recheck round: there are no blockers.
- **L44** 2026-11-27 One correction batch for the advisories (same writer).
  - **A1:** `SWEEP_MOST = 64` lists a sweep, oldest first. RED `a_sweep_destroys_at_most_64_host_lists` 512≠64.
  - **A2:** tests through the real paths, each checked by a mutation:
    - `the_sweep_destroys_the_pools_host_lists_idle_for_more_than_2_s` (70 real pooled lists);
    - `queue::tests::a_list_a_queue_holds_lets_its_host_list_go_where_little_ram_limits_the_budgets` (held, then in place, then reset);
    - `list::thin::tests::a_back_list_of_a_recording_never_sent_holds_no_host_list_where_little_ram_limits`.
  - **A3:** a once-only warning, `no host list for a list at its reset: what it records until its next reset is left out`.
  - **A4:** `run_in_place` reads through shared place reads and writes only when the list holds none.
  - **A5:** `captured_names` names held lists before `hold` when frames are captured.
  - **A6:** docs fixed.
  - **Checks (writer):** with `diagnostics` 465 passed, 1 failed (L9), the same with `VICTORY_RESIDENCY_LIMITED=0`; without `diagnostics` 403 passed, 1 failed (L9); clippy clean both ways; rustfmt clean on changed lines; `git diff --check` clean. The T5.1-only copy (base + `t51.patch`) passed 460/398 with the known failure, and clippy was clean.
  - **Parent spot check:** the full suite with `diagnostics` gave 465 passed, 1 failed (L9).
  - **Commits, each alone (Risk item 4):** `82aee66` T5.1 (4 files, +228/−17, from `t51.patch` via `git apply --cached`), `f6a6cb3` T5.2 (6 files, +329/−40). No push, no PR (L10); receipt-driven review off (disabled/unmanaged).
  - **Run 7 prepared:** diag build at `f6a6cb3` (`target\diag\victory.exe`, 14:55). Launcher `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\run7.sh`, the same as run 6 apart from its output folder `run7\`, which holds the localized `counters.txt`. Writer and verifier scratch removed by the parent.
  - **What to read in run 7:** the `memory, host lists:` line (alive, parked, idle, destroyed by the sweep); "private bytes grew … while lists were made"; free RAM and paging in typeperf; the reset time. The verifier expects T5.2 to be the larger lever (A7).
- **L45** 2026-11-27 The user merged the stale video frames fix and vblank pacing into the branch (`847c06b`), then, verbatim: "nel branch ho mergiato una fix per il video iniziale rifacciamo la build e poi eseguiamo il run 7". Diag build rebuilt at `847c06b` (1 min, clean); the parent launched `run7.sh`. Suite not run on the merge, to leave the RAM to the run.
  - **Result:** device reset 1 min 06 s after start (16:00:37 → 16:01:43.6 UTC), same text, empty breadcrumbs, 11 × id 834. The burst started earlier (private bytes flat at about 12.1 GB until 0:43, then 12.1 → 24.7 GB in 23 s). The commit reached its limit and the pagefile grew 41,887 → 43,949 MB; free RAM 5–880 MB in the last 12 s.
  - **T5:** 0 lists parked (305 in run 6), so T5.2 works as built. The sweep destroyed 123 lists in all, only 10 during the burst, while 315 sat idle in the pool. Host lists alive 1,437 (run 6: 1,528).
  - **Elsewhere the burst grew against run 6:** windows outside buffers 1,676 MB (+940, now held by our dynamic slots, the heap pass holds none), host copies of title memory 2,665 MB (+950), shared buffers 2,937 MB (+1,036), host textures 5,878 MB (+1,479). Private bytes at the reset 24.5 GB (run 6: 21.9).
  - **Caveat:** T5 and the video fix are in the same build, so their effects cannot be told apart. Details in the report's "Run 7" section.
  - **Next:** waits for the user's go. One way to tell the two changes apart is to rerun with the build at `f6a6cb3`, which does not have the video fix. The open levers are host textures (T7), upload buffers (T13.1), the dynamic-slot windows, and the safety valve (plan step 6).
- **L46** 2026-11-27 The user, verbatim: "fai il run di confronto con la build a f6a6cb3". The parent checked out `f6a6cb3` detached, built diag (53 s; same size as the earlier `f6a6cb3` build, 14,928,896 bytes), returned to `feat/ram-16gb`, and launched `run7b.sh` (a copy of `run7.sh` writing to `run7b\`). After the run it rebuilt diag at `847c06b`.
  - **Result:** reset 1 min 21 s after start (16:08:37 → 16:09:58.2 UTC), same text, 8 × id 834. Peak private bytes 22.9 GB (run 7: 24.7, run 6: 21.9); the commit came within 299 MB of its limit.
  - **Merge effect:** at about the same private bytes, run 7 had 5,440 MB of host textures against run 7b's 4,216 MB, about 9,400 more alive; the other consumers were within ±0.3 GB. In run 7 the growth after 0:43 turns into the burst at once, in run 7b it stays a slow climb until 1:10. So most of run 7's larger peak comes from the merge, through host textures (fix copies or the same textures made sooner: not shown).
  - **T5:** 0 parked, the sweep destroyed 161 lists, 1,342 lists alive. T5 alone did not move the reset (1:21, earlier than runs 2–6).
  - **Debug layer:** 1 × id 547 (closed command list) came after `RemoveDevice`, so it is a consequence of the removal. The report's run 7 warning attribution was corrected: run 7b has 19 "changed after its upload" warnings without the fix.
  - **Next:** waits for the user's go. Host textures are now the clearest lever: the largest difference between the two runs, and 4–6 GB at the reset. T7 as written covers texture staging, which run 7 shows small (500 alive, 199 MB, plus 384 MB of block staging), so T7 needs re-scoping first: where host textures live and whether they count against physical RAM. Then the dynamic-slot windows, T13.1, and the safety valve (plan step 6).
- **L47** 2026-11-27 New session. The user asked, verbatim: "Prossimo passo: T7, ma va prima ridefinito." Three read-only explorers ran in parallel (Mapping trigger): one on the code of host textures, one on the merge, one on the run 5–7b logs. No code was changed.
  - **Where host textures live:** all are `D3D12_HEAP_TYPE_DEFAULT` and never mapped by the CPU.
    - Render targets, depth and UAVs are committed (`resource.rs:2530-2586`).
    - Textures the title fills are placed in pooled 64 MiB DEFAULT blocks (`pool.rs:700-724`).
    - No CUSTOM heap, no UPLOAD heap, no `OpenExistingHeap*`.
    - "Placed in title memory" covers only the title's `Resource` (`resource.rs:2974-2983`). Its host copy is a separate allocation.
    - On this card that means VRAM, which stood at 9.3 of 15.6 GB at the reset.
    - WDDM charges GPU allocations to the process commit. Evidence: at 54 s in run 7, private bytes minus working set was 5.3 GB against 5.6 GB of card in use. Forum reports say the same; no Microsoft document was found.
    - So host textures count against private bytes and the commit limit, not against physical RAM.
    - The bytes come from `GetResourceAllocationInfo` (`resource.rs:2315-2323`).
  - **The ~28,000 placed:** `texture_at` (`resource.rs:3084-3143`) makes one per distinct (address, description) pair, through `placed_texture` (`descriptor/host.rs:4839`) when a draw reads a texture the title placed in its own memory.
    - `PLACED_TEXTURES` never shrinks (`resource.rs:2990`), so `placed_textures()` is a cumulative count.
    - The sweep frees a host copy only after 600 s idle while VRAM is under 88 % of its budget (`host.rs:168-183`), and never frees copies the host writes. So in a one-minute run, "alive" equals "made".
  - **The merge:** the code shows no way it makes host textures, makes them sooner or keeps them longer.
    - The `LeftOut` path reuses the existing host copy and is dropped at the list's reset (`host.rs:2617-2622`, `host.rs:6946`).
    - The prelude copies into the existing copy (`host.rs:8749`).
    - Vblank pacing only sleeps before `Present` (`vblank.rs:299-391`).
    - Most likely reading: in run 7 the title was further into loading at the same second. The extra textures average ~130 KB against ~221 KB, so they are new textures, not duplicates.
    - Comparing at equal private bytes therefore compares different title phases.
    - To settle it: `VICTORY_VBLANK_PACING=0` on `847c06b`; the fix has no switch.
  - **Which resource runs out:** run 6 reset with 952 MB of commit left, free RAM near 0 and ~290,000 pages/s. So physical RAM is what runs out, and host textures (commit only) are not the lever.
  - **What empties free RAM in runs 7 and 7b:** in the ~5 s before the reset, host copies of title memory go 16 → 2,110 (197 → 2,240 MB) and 16 → 2,412 (192 → 2,441 MB). That is GPU-visible system memory, resident, so physical RAM. Renders-to host textures grow 1.5 GB in VRAM in the same step.
  - **Texture staging:** 199 MB alive plus 384 MB of blocks at the reset; peak 524 + 832 MB at 54 s in run 7, then released.
  - **Side finding (T8 not changed here):** the CPU zero-fill (`resource.rs:1015-1018`) covers the title memory of every committed title resource, of any heap kind. It does not cover host copies, so T8's "every render target is resident in host RAM from creation" holds only for the title side.
  - **Proposal**, as given to the user: "Proposta: riscrivere T7 intorno a questo passo finale. T7.1: un explorer in sola lettura mappa come queste copie scelgono tra memoria di sistema e scheda. Mappa anche quanta RAM tiene una copia che sta sulla scheda: secondo T9 una copia della stessa dimensione, e in quel caso spostarla non farebbe risparmiare niente. T7.2: solo dove `limited_host_ram()` limita i budget, quelle copie vanno sulla scheda e le modifiche arrivano da un ring piccolo. Altrove i test fissano il comportamento attuale. Lo staging attuale resta parcheggiato."
  - **The user's go, verbatim:** "Sì, procedi con la riscrittura di T7." T7 rewritten accordingly: new T7.1 (map) and T7.2 (card placement where limited). The old T7.1 and T7.2 became T7.3 and T7.4, parked. No other task changed.
  - **Next:** T7.1 waits for the user's go.
- **L48** 2026-11-27 The user, verbatim: "Sì, avvia T7.1". One read-only explorer (Mapping trigger) read the document and L47. Covered S1 and A4 (the gate of T7.2). No files changed.
  - **Placement:** every RAM copy of title memory is its own committed `Host::shared_buffer` (CUSTOM heap, write-back, L0, mapped; `host.rs:11009-11052`). It counts once in "shared buffers made so far".
    - Whole buffers (`lookup`, `shadow.rs:5692-5800`): a RAM buffer always comes first. `card_for` may add a card side (`VICTORY_CARD_BUFFERS`, on by default; 4 MiB–2 GiB in run 7; VRAM ≤ 97 % of its budget).
    - Windows (`loose`, `shadow.rs:6032-6127`): a RAM buffer always comes first. A card side is added only with `VICTORY_CARD_WINDOWS_MB` (default 0).
    - `VICTORY_WINDOWS_BAR_MB` needs the GPU upload heap, which this PC lacks (T6.1).
    - `VICTORY_INPLACE=1` keeps windows of private memory in place.
  - **The RAM side of a card copy is always the same size** (`Card::staging`). Parent spot check: `shadow.rs:104-111` and `6100-6118`. It is used for four things:
    - refresh writes into it;
    - `send::take` uploads from it (`host/send.rs:243`);
    - `card_merge` keeps it as the before-bytes of shader-written copies (`shadow.rs:4993-5030`);
    - `upcheck` and `stale_pages` compare against it.

    So no path today puts a copy on the card without a RAM side. The per-submission upload memory is already a small ring (≤ 256 MiB kept where RAM is limited, `send.rs:118-127`). Only its source ties it to the RAM side.
  - **The last step in run 7** (30.9 → 36.3 s; copies 16 → 2,110, 197 → 2,240 MB):
    - about 63 % is windows: ~1.28 GB, ~1.7 MB each. They are read-only for shaders (`shadow.rs:418-421`). Our dynamic slots hold 728 of 759; 353 were asked for with no length (root views, `draw.rs:1143,2195,2316`), so they run to the end of their 4 MiB cell;
    - about 32 % is the RAM sides of 45 new card copies of whole buffers (605 MB, 4–94 MB each);
    - about 100 MB is ~1,300 small RAM-only buffers (inferred by subtraction).
  - **Better variant, as the explorer proposed it** (the same mechanism as T9):
    - What it does: where `limited_host_ram()` holds, a window gets a card side and no RAM side. Its changed pages go from title memory straight into the submission's upload memory.
    - Edit surface: `shadow.rs` (`Card.staging` and `data` optional; `loose`; a pure default for `window_card_most`; a fallback that makes the RAM side when `written` is first set), `host/send.rs` `take`, `host.rs` `card_before`, `copystat`.
    - Size: about 250–300 lines plus about 100 of tests.
    - Item 4: title memory is read at `take`, after the same submission's refreshes, under `QUEUE_ORDER`. This is inferred and needs an independent check, plus COPY_DEST→COMMON barriers.
    - Item 6: a missed change leaves a stale window on the card, and `upcheck` goes blind on those copies.
    - T6.6: `made_here` counts RAM only, so card-only windows escape the heap pass cap; decide whether they should count.
    - VRAM: +1.3–1.7 GB would bring it to about 71 % at the reset.
  - **No-code A/B first, the explorer's suggestion:** one run with `VICTORY_INPLACE=1` shows how many windows stay in place, with no copy. It is untested on this workload.
  - **The counts overlap:**
    - host copies alive are also counted in shared buffers (title length against 64 KiB rounding);
    - a card copy counts in both shared buffers and card buffers;
    - card buffers also include hash buffers and other `uav_buffer` users;
    - upload buffers are a separate set.
  - **Next:** waits for the user's decision: the A/B run with `VICTORY_INPLACE=1`, or the rewrite of T7.2 as the card-only variant.
- **L49** 2026-11-27 The user chose, verbatim: "Run A/B INPLACE=1 (Consigliato)". Option text: "Preparo run8.sh (run7.sh più VICTORY_INPLACE=1) sulla build diag a 847c06b, senza codice. Il run parte solo al tuo via. Mostra quante finestre del passo finale restano in place."
  - **Name collision:**
    - Another interactive session on this repository ran a Series S run 8 (16:39:54–16:41:15 UTC, `run8\` with `play-series-s.ps1`), then copied it to `run8-series-s\`.
    - The parent wrote without first checking the folder. It overwrote `run8\counters.txt` with run 7's copy: same size (278 bytes) and most likely the same localized counter list, but the original cannot be checked. It also wrote `run8.sh`, which did not exist at the session start; whether the other session had made one meanwhile is unknown.
    - The other run's logs, CSVs and script were not touched.
  - The user then said, verbatim: "si", to renaming the launcher to `run9-inplace.sh` and leaving `run8` to the other session.
  - **Done:** `run9-inplace.sh` is `run7.sh` plus `VICTORY_INPLACE='1'` in `-More`, writing to `run9-inplace\`, which holds the localized `counters.txt`. The parent's `run8.sh` was removed after checking it was unchanged.
  - **Build:** diag build at `847c06b` (`target\diag\victory.exe`, 17:12 local), tree clean apart from `odd/` and `.atl/`, no `victory.exe` running.
  - **Next:** the run starts only with the user's go, with other programs closed and not alongside the other session's runs.
  - **What to read in run 9:**
    - the `memory:` line: host copies of title memory and windows outside buffers, against run 7's +2.0 GB step;
    - the in-place windows (`inplace` log lines) and any error 87;
    - free RAM and paging in typeperf;
    - the reset time.
- **L50** 2026-11-27 The user, verbatim: "sì, lancia run 9". The parent first checked that no `victory.exe` or `typeperf.exe` was running, then launched `run9-inplace.sh`.
  - **Result:**
    - The device was reset 1 min 41 s after start (16:45:16 → 16:46:57.2 UTC), the same way.
    - Private bytes climbed slowly, 12.3 → 13.9 GB, until 1:22, then burst to 22.9 GB in 11 s.
  - **In place:** 124 windows, 180 MB. On the last line, 949 were turned down as "view memory or not private memory committed whole"; the host refused none, and no error 87 appeared.
  - **Last memory line** (against run 7):
    - windows outside buffers 1,073 / 1,870 MB (989 / 1,676 MB);
    - host copies 4,358 / 2,750 MB;
    - host textures 4,406 MB;
    - free RAM 138 MB, 317 MB left to commit.
  - **Typeperf:** commit 41,746 MB of 42,917 (the limit grew), available RAM 297 MB, paging up to ~217,000 pages/s, shared GPU memory 6,342 MB.
  - **Reading:**
    - The burst's windows lie mostly in view memory (the page pool), which stage 1 turns down by design (`inplace.rs:65-75`). So no default switch removes them.
    - The later reset follows a later start of the burst, not the 180 MB kept in place.
    - The card-only variant of T7.2 (L48) remains the lever. It reads title memory at the upload, so it covers view memory too.
  - **Report:** new "Run 9" section, plus a row in the runs table.
  - **Next:** waits for the user's decision on rewriting T7.2 as the card-only variant.
- **L51** 2026-11-27 The user, verbatim: "sì, riscrivi T7.2 come variante solo scheda".
  - T7.2 was rewritten as card-only windows: no RAM side where little RAM limits the budgets, and changed pages from title memory straight into the per-submission upload memory. Its surface, tests, open points and risks follow L48.
  - Only T7.2 changed.
  - **Next:** the code waits for the user's go, which also settles T7.2's open points.
- **L52** 2026-11-27 The user, verbatim: "sì, parti con T7.2 con questi valori". The values, as proposed to the user:
  1. "Limite delle finestre sulla scheda (`window_card_most`) dove la RAM è limitata: 2048 MiB. In run 7 la VRAM al reset sarebbe arrivata a circa il 71%."
  2. "Le finestre solo scheda non contano nel tetto di T6.6, perché quel tetto limita la RAM e queste non ne usano. `VICTORY_WINDOW_BUDGET_MB` resta com'è."
  3. "Se la VRAM non ha spazio, la finestra torna in RAM, come succede oggi."
  - **Writer:** "un writer dedicato. Il motivo è il limite di contesto di una sessione lunga". This is Writer trigger (b), with baseline `847c06b`.
  - **Allowed surfaces:** `crates/victory-gpu/src/{shadow.rs,host/send.rs,host.rs,copystat.rs,host/upcheck.rs}` and `docs/memory.md`.
  - **After the writer:** native assessment with `--escalate-item 4`, an independent verifier (items 4 and 6), and one commit by the parent. No push, no PR.
- **L53** 2026-11-27 The T7.2 writer returned `done`: 6 files, +793/−106, all within the surfaces. Forecast ~400 lines; the extra is tests, doc comments and rustfmt's multi-line forms.
  - **Design:**
    - `Shadow.data` became an `AtomicPtr`, null for card-only windows. `Card.staging` is a `OnceLock` plus a `making` mutex.
    - The pure default is `window_cards_for(asked, limited, own)`. `loose` → `new_window` → `card_only_window` (no `shared_buffer`, counted in `CARD_ONLY`, not in `LIVE`) or `ram_window` (today's path).
    - For such windows, refreshes only record dirty ranges, and `send::take` reads title memory (`shadow::copy_all_mapped`).
    - `make_ram_side()` runs at the first declared write and fills the RAM side whole under `copied`.
    - Merges, landings, `refresh_check`, `stale_pages` and `upcheck::look` skip windows with no RAM side.
    - New clause on the `memory:` line: "windows outside buffers on the card alone, with no RAM side".
    - A one-time log line names `card_windows_mb`, `card_only` and `limited`.
  - **The writer's own decision:** the default also needs `send::own()`, so with `VICTORY_SEND_OWN=0` nothing changes, since that path copies from the RAM side. A test pins it.
  - **RED → GREEN:**
    - `little_ram_puts_windows_on_the_card_alone_up_to_2048_mib`: (0, false) ≠ (2 GiB, true);
    - `a_window_with_no_ram_side_sends_title_memory_up`;
    - `the_first_declared_write_gives_the_window_its_ram_side_filled_from_title_memory`;
    - `a_change_to_title_memory_reaches_the_card_at_the_next_send`: no meaningful RED, since today's two-sided window already meets it.
  - **Pins:**
    - `enough_ram_keeps_windows_off_the_card_with_their_ram_side`;
    - `a_set_card_windows_switch_keeps_both_sides_on_any_pc`;
    - `card_only_windows_need_sends_of_their_own`;
    - `a_window_made_as_before_keeps_its_ram_side`.
  - **Differential harness** (base `847c06b` against the change, six modes): identical everywhere except the limited default, where windows are card-only as asked. Buffers are identical in every mode.
  - **Writer's checks:**
    - without `diagnostics`: 445 passed, 1 failed (L9);
    - with `diagnostics`: 507 passed, 1 failed (L9);
    - the same with `VICTORY_RESIDENCY_LIMITED=0`;
    - clippy clean both ways; no rustfmt hunks on authored lines; `git diff --check` clean; diag build clean.
  - **Writer's open point, a RAM risk to watch on a real run:** the per-submission upload memory can briefly exceed 256 MiB in a burst submission.
  - **Parent:**
    - diff checked against the surfaces;
    - spot check: the 21 new and pinning window tests pass with `diagnostics`;
    - native assessment (untracked excluded, `--escalate-item 4`): `high` (executable_change, agent_escalation), 6 paths, 899 lines;
    - receipt-driven review is off (global), so there is no native review; an independent verifier was started with the whole document and baseline `847c06b`.
  - **Scratch to remove after the verifier:** `%TEMP%\t72base.GapI7I`, `%TEMP%\t72chg.8JlawL`, `%TEMP%\t72tmp.T34gTR`, and the writer's files in the session scratchpad.
- **L54** 2026-11-27 T7.2 verifier: **no blockers**.
  - **Verdicts:** S1, A4, L52 values 1–4, item 4 and item 6 all pass.
  - **A4 probe matrix** (base against change, through `find()` → `loose`): only the unset limited default changes (card side, no RAM side). `VICTORY_RESIDENCY_LIMITED=0`, `VICTORY_CARD_WINDOWS_MB=512`, `VICTORY_CARD_WINDOWS_MB=0` and `VICTORY_SEND_OWN=0` are identical to the base.
  - **Item 4:**
    - The asking comes before the read in `send::take`, and a write after the asking is sent again.
    - `make_ram_side` runs before `card_dirty` on every default path.
    - Lock order is acyclic, and barriers are those of today's two-sided card windows.
    - A stress probe (conversion, title writes and refresh/send at once) ended with card == title every time.
  - **Item 6:** every `data()` reader is guarded, or never meets a card copy.
  - **Checks:**
    - with `diagnostics`: 507 passed, 1 failed (L9); base 499 passed, 1 failed;
    - with `VICTORY_RESIDENCY_LIMITED=0`: 506 passed, 2 failed (L9, plus `timeline::report::tests::real_waits_are_recorded_with_who_ended_them`, a timing flake that passed 3/3 alone);
    - without `diagnostics`: 445 passed, 1 failed (L9);
    - clippy clean both ways; diag build clean (scratch target).
  - **Advisories:**
    - **A1 (needs the user's decision):** upload memory has no cap. `size_for` rounds each submission's need up to a power of two; only 256 MiB is *kept*. So "a ring of at most 256 MiB" (L48, T7.2) was wrong. Card-only windows skip the T6.6 cap (L52.2) and are first sent whole, so a burst of ~1.1 GB of new windows could allocate a 2 GiB UPLOAD buffer in RAM for one submission. If that allocation fails, the ranges are noted again and retried in a larger set (`host.rs:4868-4888`).
    - A2: a race in a window's first declared write, fixed at the next refresh.
    - A3: windows of unwatched memory are sent whole every submission (rare: view memory is guarded).
    - A4: with `VICTORY_PICKED_WRITES≥1` (opt-in), windows with unordered views lose the saving.
    - A5: the `window holders` lines still count card-only windows.
    - A6: when `make_ram_side` fails, shader writes stay on the card.
    - A7: idle card-only windows still count in the `VICTORY_WINDOW_BUDGET_MB` keep (more resends).
    - A minor one: once a pass's budget is spent by RAM copies, new card-only windows are deferred too.
  - **Parent:** A1 contradicts what the user was told for L52.2 ("queste non ne usano" RAM): a card-only window's first send uses upload memory in RAM, with no cap. The commit waits for the user's decision on A1, so T7.2 lands as one commit.
  - **Verifier scratch:** `%TEMP%\tmp.4TWYzQzFFo`, to remove at the end.
- **L55** 2026-11-27 The user chose, verbatim: "Contarle nel tetto T6.6 (Consigliato)". Option text: "Il primo invio delle finestre solo scheda conta nel tetto per passata di T6.6 (32 MiB nella banda High). Correzione piccola, con lo stesso writer, e un comportamento già noto. Costo: nel burst queste finestre vengono rimandate come oggi quelle in RAM (zeri per un po', il costo già accettato in S8). Cambia il punto 2 di L52."
  - T7.2's second settled point is rewritten to match; nothing else changes.
  - **Correction batch** for A1, by the same writer:
    - card-only windows count their length in the pass budget, without counting as RAM host copies on the `memory:` line;
    - the verifier's deterministic probes are committed as regression tests.
  - **After the batch:** a recheck limited to A1 by the same verifier, then one commit of T7.2.
- **L56** 2026-11-27 The A1 correction batch returned `done`. The cumulative diff is +1106/−105, still 6 files.
  - **The change:** `card_only_window()` calls `took(len)`, so the window's length counts in `made_here()`, which feeds only the heap pass (`draw.rs:1258`). `LIVE` is untouched, and `CARD_ONLY` stays the count of these windows. `CopyBudget::run` (`draw.rs`, unchanged) holds new card-only windows back once the budget is spent. Doc comments and `docs/memory.md` were updated.
  - **RED → GREEN:**
    - `a_card_only_window_counts_its_length_in_the_heap_pass_budget` (0 ≠ 1 MiB);
    - `a_spent_heap_pass_holds_new_card_only_windows_back`;
    - `a_window_find_makes_is_of_the_kind_its_settings_say` (made bytes 0 ≠ 1 MiB).
  - **Pin:** `a_window_with_a_ram_side_counts_its_length_as_before`.
  - **The verifier's probes, committed as tests:**
    - `a_window_the_card_has_no_room_for_is_made_in_ram`;
    - `writes_reach_the_card_at_the_next_refresh_in_{watched,unwatched}_memory`;
    - `a_window_given_its_ram_side_while_written_and_sent_ends_as_title_memory`.

    The `find()` tests hold a test mutex `ROOM`.
  - **Writer's checks:**
    - without `diagnostics`: 453 passed, 1 failed (L9);
    - with `diagnostics`: 515 passed, 1 failed (L9), the same with `VICTORY_RESIDENCY_LIMITED=0`;
    - clippy clean both ways; rustfmt clean on authored lines; `git diff --check` clean; diag build clean.
  - **Differential harness:** identical to the base in five modes. In the limited default, only the window kind differs, and the made bytes now equal the base's.
  - **Flake:** `host::refresh_tests::unchanged_ranges_are_known` failed once in about 83 runs of the change (base: 0 in 20). Its assertion was not captured.
  - **Parent:** spot check, the 13 new and probe tests pass with `diagnostics`. A recheck limited to A1 was sent to the verifier, with a bounded look at the flake.
- **L57** 2026-11-27 Recheck limited to A1: **no blockers**.
  - **Point 1, A1 partly closed (needs the user's decision):** the cap now holds for windows the heap buffer pass makes. Their first send is bounded by the per-pass budget, plus about one window per view thread past it, plus changed pages. But `CopyBudget` wraps only the heap pass (`draw.rs:1249-1259`), so windows made at draw time stay uncapped:
    - root views (`draw.rs:1143,2195,2316`);
    - draw tables (`draw.rs:3739,3929` → `descriptor/host.rs:3884,3991`);
    - vertex and index buffers (`draw.rs:1824,1842`) and indirect arguments (`draw.rs:4362,4367`);
    - `card_steps.rs:404` and `memory.rs:332`.

    RAM windows made there were never capped either: T6.6 caps the heap pass only. A RAM window holds its RAM for its whole life; a card-only window holds upload memory in RAM only for its submission, but up to about twice its bytes (`size_for` rounds to a power of two). In run 7 the dynamic slots held 728 of 759 windows (L48), so up to ~96 % by count may come from uncapped paths. The code cannot say which path made each window first; a real run can (deferred lines against the growth of card-only MB).
  - **Point 2, pass:** `made_here` has one consumer (`draw.rs:1258`) and `LIVE` is untouched, so the `memory:` line still leaves card-only windows out. The probe matrix matches the base everywhere except the limited default, and `VICTORY_HEAP_PASS_MB=0` turns the cap off.
  - **Point 3, pass with caveats:**
    - the new tests pass in the parallel suite under 6 settings and in 40 loops;
    - `a_spent_heap_pass_holds_new_card_only_windows_back` only mirrors `CopyBudget::run`'s rule, and its last assertion holds for any address never made, so it does not pin the hold-back itself (advisory);
    - `card_before`, relay and upq are still not covered by tests.
  - **Point 4, pre-existing:** `unchanged_ranges_are_known` (`host.rs:12010`) races with other tests' submissions on the global `ask_once`/`ask_once_end`, and its own comment names this. The new tests call neither. 1/83 against 0/20 cannot be told apart; the verifier saw 0/12 on each side.
  - **Second flake, pre-existing, address-dependent:** `views_off_their_elements_get_a_copy_of_their_bytes` (`descriptor/host.rs:5490`) fails when its allocation's page index in the 1 MiB window is ≡ 1 mod 57. It passed 5/5 alone.
  - **Checks:**
    - with `diagnostics`: 515 passed, 1 failed (L9), the same with `VICTORY_RESIDENCY_LIMITED=0`;
    - without `diagnostics`: 452 passed, 2 failed (L9 plus the address flake);
    - 12 full runs each of change and base: only L9.
  - **Parent:** no second correction batch (the bounds: no blocker is left; the caveats are advisories). The commit waits for the user's decision on point 1.
- **L58** 2026-11-27 The user chose, verbatim: "Commit e misuro nel run (Consigliato)". Option text: "Commit di T7.2 così com'è, poi un nuovo run sulla build diag, che parte solo al tuo via. Il run mostra quanta RAM si risparmia, quanta memoria di upload viene allocata e quante finestre del burst vengono dai draw. Il tetto per i draw solo se servirà."
  - **Commit:** `dab512f` `feat(gpu): keep windows of title memory on the card alone where little RAM limits the budgets`. It holds the 6 files, +1106/−105, with no attribution line (user rule). No push, no PR; receipt-driven review off (disabled/unmanaged).
  - **Diag build:** `target\diag\victory.exe` (19:23 local) is up to date with `dab512f`; cargo had nothing to rebuild.
  - **Run 10 prepared:** `run10-t72.sh` is `run7.sh` with its output in `run10-t72\`, which holds the localized `counters.txt`. The name was checked free first (L49).
  - **Scratch:** the writer's and verifier's scratch under `%TEMP%` and in the session scratchpad was removed by the parent.
  - **What to read in run 10:**
    - "windows outside buffers on the card alone" on the `memory:` line, against run 7's windows (989 / 1,676 MB) and host copies (2,665 MB);
    - "upload buffers made so far" and its growth in the burst;
    - heap-pass `deferred` lines against the growth of card-only MB (how many windows come from draws);
    - shared GPU memory, free RAM and paging in typeperf;
    - the reset time, or no reset.
  - **Next:** run 10 starts only with the user's go.
- **L59** 2026-11-27 The user, verbatim: "sì, lancia run 10". The parent checked that nothing was running and that HEAD was `dab512f`, then launched `run10-t72.sh`.
  - **Result:**
    - Reset 1 min 14 s after start (19:30:40 → 19:31:54.6 UTC), `DXGI_ERROR_DEVICE_RESET`, followed by "a host command list did not close … device removed".
    - The start line confirms `card_windows_mb=2048 card_only=true limited=true`.
  - **T7.2 as built:**
    - windows outside buffers with a RAM side: 0 on every memory line (run 7: 1,676 MB);
    - card-only windows: 93 (148 MB) at the last line;
    - the heap pass deferred slots over its 32 MiB budget (5 lines, band High).
    - The last memory line came 12.5 s before the reset, so figures at the peak are missing.
  - **Typeperf, peak against run 7:**
    - private 21.9 GB (24.5);
    - shared GPU memory 4,623 MB (6,059);
    - VRAM 9,113 MB (9,812);
    - free RAM down to 347 MB, paging up to ~226,000 pages/s;
    - the commit reached its limit and the pagefile grew 41,887 → 42,917 MB.
  - **After the burst:** private bytes were flat for ~6 s before the reset, with 2.8 GB of RAM free again after the working set was trimmed 10.4 → 5.3 GB, as in run 8S.
  - **Reading:** T7.2 works and takes ~1.4 GB off shared GPU memory, but the burst still fills physical RAM, and the reset is not moved. The removal names a GPU timeout after the burst; a stall on paging is plausible but not shown.
  - **What is left:**
    - ~8.2 GB of the process's own memory;
    - 4.6 GB of shared GPU memory: card copies' RAM sides (T9, the same mechanism as T7.2), upload buffers (T13.1), shared buffers and staging;
    - the safety valve (plan step 6) is untried.
  - **Report:** new "Run 10" section, plus a row in the runs table.
  - **Next:** waits for the user's decision.
- **L60** 2026-11-27 Asked which lever comes next (the safety valve, recommended; T9; or stop), the user chose, verbatim: "Mi fermo qui per oggi".
  - Paused. HEAD is `dab512f` and the tree is clean apart from the untracked `odd/` and `.atl/`.
  - **Resume:** read this document (Specs, T7, L47–L60) and the report's Runs 9 and 10.
  - **Open:**
    - the safety valve (plan step 6; first a read-only map of what acts on `ram_band`, `host.rs:442`, during a burst);
    - T9 (card copies' RAM sides, the same mechanism as T7.2);
    - T13.1;
    - T16.1, T16.2.
- **L61** 2026-11-27 New session. The user, verbatim: "Ho attivato dal BIOS il re-bar Non so se questo può apportare miglioramenti, in caso verifichiamolo subito con un run. Dopodiché vorrei mettere a lavoro più agenti possibili in parallelo per traguardare quanti più obiettivi possibili, più task quindi possibili dell'ODD relativo alla RAM 16 giga. Quindi cerca di capire bene quali sono i task che possono essere scritti in parallelo, così poi mettiamo a lavorare alcuni agenti. Magari si può pensare un agente per task parallelizzabile."
  - **Run 11** (`run11-rebar.sh`, a copy of `run10-t72.sh` plus `VICTORY_WINDOWS_BAR_MB='2048'`). Same diag build at `dab512f` (no source newer than the build), nothing else running.
    - ReBAR is seen: `card memory the CPU maps supported=true` (run 10: `false`; T6.1).
    - Reset 1 min 28.9 s after start (19:41:10 → 19:42:38.9 UTC), `DXGI_ERROR_DEVICE_RESET`, then the same "host command list did not close". Run 10: 1 min 14 s; run 7b: 1 min 21 s, so ~7 s is the noise.
    - The game started 5 s later in the samples, so run 11's second t matches run 10's t − 5.
    - At the game time of run 10's peak (run 10 t=66, run 11 t=71): shared GPU memory 3,051 MB (run 10: 4,621), VRAM 9,835 MB (9,113), but free RAM 85 MB (1,051). So ~1.6 GB left shared memory, while free RAM was no better.
    - The last memory line, 6.9 s before the reset, shows 1,015 windows (1,782 MB) among host copies of title memory and 0 card-only windows. Inferred, not shown by a counter of their own: they lie in card memory the CPU maps (`window_mapped_for`).
    - The burst lasted longer, ~20 s instead of ~8. Free RAM stayed under ~600 MB for ~18 s (min 28 MB) and paging peaked at ~246,000 pages/s. Private bytes reached 26.4 GB (21.9), working set 11.6 GB (10.7). Shared GPU memory peaked at 4,628 MB (4,623), VRAM at 12,751 MB, 82 % of the 15,569 MB budget. The commit reached its limit and the pagefile grew to 43,948 MB.
    - **Reading:** with ReBAR, windows leave system memory and the title gets further into loading. But physical RAM still runs out in the burst, and the reset comes as before. ReBAR is a lever, not a fix. T6.2's condition now holds on this PC.
  - **Report:** new "Run 11" section, plus a row in the runs table.
- **L62** 2026-11-27 Wave 1. Read-only explorer (Mapping trigger) over the 17 open tasks at `dab512f`: anchors re-located, conflict matrix, grouping. Its finding that T6.2 is unsupported predates run 11 (L61).
  - Question asked, verbatim: "Lancio la prima ondata in parallelo: 4 writer in worktree separati (W1 T9, W2 T13.1+T13.3, W3 T12.1+T11.1, W4 T13.2+T13.4), più T6.2, T16.2 e T16.1 fatti da me inline, con le assunzioni numeriche proposte (T6.2 2048 MiB, chunk da 4 MiB, rilascio dopo 2 s, minimo di 20 s tra i salvataggi)?"
  - The user chose, verbatim: "Sì, ondata completa (Consigliato)". Option text: "4 writer in parallelo più i 3 task inline; verifier sulle unità a rischio 4; ogni unità ha il suo commit, integrato su feat/ram-16gb."
  - New: S9, A8–A11. The go covers T16.1 and T16.2 too.
  - **Routes:** W1 T9; W2 T13.1 then T13.3; W3 T12.1 then T11.1; W4 T13.2 and T13.4. Writer trigger (a): independent units with disjoint files or functions, launched together.
    - Each writer has its own git worktree in `..\victory-wt\` on a branch `wt/<unit>` from `dab512f`. Same-crate units in one tree would break each other's builds.
    - They share the main `target\` (`CARGO_TARGET_DIR`): one build at a time on this 16 GB PC; worktree crates are distinct by path.
    - Writers leave their changes uncommitted. The parent commits each unit in its worktree, then cherry-picks it onto `feat/ram-16gb`.
    - Inline by the parent in the main tree: T6.2, T16.2, T16.1.
  - **Left for a decision:** T5.3 (its gate), T5.4 (weaker premise: budget buffers are made lazily, only for lists with indirect work, and go with the host list T5.1 destroys), T8, T10.2, T11.2, T12.2; T14.2 last.
- **L63** 2026-11-27 Wave 1, inline units by the parent in the main tree (writers W1–W4 running).
  - **T6.2** (`fdd2b81`): `window_mapped_most_for(asked, limited, supported)`, 2048 MiB by default where limited and supported; a set value wins. A startup line `windows of title memory in card memory the CPU maps` gives `windows_bar_mb`, `supported` and `limited`.
    - RED `little_ram_puts_windows_in_card_memory_the_cpu_maps_up_to_2048_mib` (0 ≠ 2147483648); the not-limited, unsupported and set-switch tests passed before the change. GREEN.
    - The first full suite failed in three T7.2 device tests (`card_only_tests`). With ReBAR, a window `find` makes now goes to card memory the CPU maps first.
    - Fix in the tests, not the code: the card-only and RAM tests pad `WINDOW_MAPPED_BYTES` past the most (the same pattern as their `WINDOW_CARD_BYTES` pad), and the kind test gained the mapped branch.
    - Found: mapped windows do not call `took()`, so they stay out of the T6.6 heap pass cap. That is consistent with its purpose (they make no RAM), and they are not held back while loading. Docs say so.
  - **T16.2** (`f742318`): `DESCRIPTORS_VOLATILE` on the depth range. RED `the_depth_tables_views_are_volatile` read the compiled root signature (deserialized at version 1.1): flags `0`. GREEN; `the_passes_build` passes.
  - **T16.1** (`8f92c7e`): COPY_DEST→COMMON on the destination after each placed copy, and COPY_SOURCE→COMMON on a distinct source. Where source and destination are one buffer, COPY_SOURCE→COPY_DEST by a barrier before the second copy, since a buffer read by a copy cannot be promoted to be written.
    - No meaningful RED: the tests have no subscriber for the debug layer's messages.
    - The four `place_copy` device tests (`copies_stand_where_the_list_has_them_*`, `copy_draw_copy_draw`) pass, each in its own process with `VICTORY_RELAY=2 VICTORY_RELAY_COPY=1`.
    - Baseline for the run: id 538 ×16 and id 646 ×16 in run 11 (run 10: 0 and 13).
  - **Checks** (main tree, shared `target\`):
    - `cargo test --locked -p victory-gpu`: 457 passed, 1 failed (the known `views_are_made_beside_the_heap_and_copied_in`).
    - `VICTORY_RESIDENCY_LIMITED=0` on `card_only_tests`, `window_tests` and `ambient`: 29 passed.
    - `cargo clippy --locked -p victory-gpu --all-targets`, with and without `diagnostics`: clean.
    - rustfmt: the authored lines are clean; three unchanged lines in `place_copy` keep the base's format.
  - **Next:** one independent verifier for T6.2 and T16.1 (item 6 and item 4).
- **L64** 2026-11-27 W4 returned `done`, with two commits on `wt/t13-2`.
  - **T13.2** (`e849ddc`, texture.rs +418, docs +8):
    - One `static ZEROS` upload buffer of zeros where limited, held per list by `HostList::keep`; `zeros_from(need, held, limited)` picks own, shared or grown (at least 1 MiB).
    - RED `little_ram_fills_share_one_zero_buffer_that_a_larger_fill_grows` (Own ≠ Grown(1 MiB)) and the device test `a_texture_filled_with_zeros_reads_back_as_zeros`; `enough_ram_gives_each_fill_a_zero_buffer_of_its_own` passed while RED.
    - Beyond the brief: where limited, every subresource is copied from offset 0, so the buffer holds only the largest level filled so far. The verifier judges the scope.
  - **T13.4** (`fbbc69b`): `with_read_kept`/`read_kept_for` cap the buffer at 64 MiB after use where limited. RED 67108865 ≠ 67108864; the old-behaviour tests passed while RED.
  - **The writer's checks:** suite 460 passed and 1 failed (the known one), the same with `VICTORY_RESIDENCY_LIMITED=0`; clippy clean both ways; rustfmt hunks the same as at the base. The scratch it reported was removed by the parent.
  - **Next:** independent verifier on both commits (item 4 and item 6 in T13.2), then the cherry-pick.
- **L65** 2026-11-27 W1 returned `done`: **T9** `bb2fbc9` on `wt/t9`, +653/−117 in 5 files (shadow.rs, host.rs, host/send.rs, copystat.rs, docs), about 330 lines of tests.
  - **What it builds:**
    - `buffer_card_only_for(limited, own)`. `lookup` → `new_buffer` asks `card_room_for` before any RAM buffer, and a yes gives a card-only copy.
    - That copy reports `took(size)` as the RAM copy did (L55) and is counted in `CARD_ONLY_BUFFERS`.
    - A refusal makes today's RAM copy, with only the `VICTORY_CARD_ALL` fallback (`card_own_for`, split out of `card_for`).
    - The memory line gains a clause for title buffers on the card alone.
  - **Beyond the brief, untested:** in `Host::card_before`, `make_ram_side()` now runs for the declared and looked copies before `card_dirty` is taken. Otherwise a RAM side made inside `card_make_before` would come after the take: stale bytes on the card, which `card_merge` would treat as shader writes. The verifier judges it.
  - **RED** against stubs, on 4 rules: `little_ram_puts_buffer_copies_on_the_card_alone`, the heap pass count, title memory sent up, and the first declared write filling the RAM side whole. Six old-behaviour pins passed before and after. **GREEN:** 11 new tests, T7.2's tests unchanged.
  - **The writer's checks:**
    - suite with `diagnostics`: 526 passed, 1 failed (L9); without it: 464 passed, 1 failed;
    - with `VICTORY_RESIDENCY_LIMITED=0`: 526 passed, 1 failed;
    - with `VICTORY_SEND_OWN=0` on the buffer and window card tests: 13 passed;
    - clippy clean both ways, rustfmt clean on authored lines.
  - **Notes:** the surface named `crates/victory-gpu/src/upcheck.rs`, which does not exist (it is `host/upcheck.rs`; not edited). The scratch it reported was removed by the parent.
  - **Next:** independent verifier (item 4, item 6, and the `card_before` change), then the cherry-pick.
- **L66** 2026-11-27 W3 returned `done`, with two commits on `wt/t12`.
  - **T12.1** (`35e683a`, +80/−12):
    - `save(at: SaveAt)` with `Made`/`Drained`/`Exit`, and the pure function `saves(at, since, limited)`. Exit always saves; where limited, making a pipeline never saves; otherwise once 20 s have passed, as before.
    - RED `little_ram_saves_the_library_when_the_workers_drain_not_after_each_pipeline`; the old-behaviour test passed. GREEN.
    - Found: the only exit save is `lifecycle::end()`, so a run ending in a device reset never saves at exit, before or after. On this PC drain saves are the only saves.
  - **T11.1** (`196795a`, +446/−29):
    - DXIL moved into `Translated.dxil: Mutex<Option<Arc<[u8]>>>`; reads go through `Shader::dxil()` (an `Arc` clone under the lock, or a read-back).
    - Read-backs go through `shader_cache::host_shader_again`; on a cache error they translate again. A read-back with other bindings gives `None`.
    - Gate `lets_dxil_go(limited, cache)`. `KEPT[3]` now counts the DXIL held at the moment.
    - RED: the gate; plus a fallback gap found while writing it (a cache error gave a missing shader: os error 5). Both fixed; GREEN.
  - **The writer's checks:**
    - suite 460 passed, 1 failed (the known one); with `diagnostics` 522 passed, 1 failed;
    - clippy clean both ways; rustfmt hunks no more than at the base;
    - not done: the full suite after the last fallback fix (only `pipeline::` and `shader_cache::`, 39/39), and a before/after comparison of `victory shaders`/`victory warm`. Both were handed to the verifier.
  - The scratch it reported was removed by the parent.
  - **Next:** independent verifier on both commits.
- **L67** 2026-11-27 T13.2/T13.4 verifier: **no blockers**.
  - **Offset 0 is within T13.2's scope:** one buffer can serve every layout only from offset 0; the texels are identical.
  - **Device probes with the debug layer on:**
    - 13 texture kinds (3D with mips, BC1/BC3/BC5/BC7 with slices and mips, 1D, D32, RGBA16F, small R8), seeded 0xab, then filled: all read back zeros, with no debug error, limited and not, the same at `dab512f`;
    - a grow between recording and execution keeps the old buffer alive until the reset;
    - 4 threads × 6 rounds: 0 failures.
  - Suite 460 passed and 1 failed (the known one), both ways.
  - **Advisories:**
    - (1) no writer test pins the old buffer's lifetime: with `keep` commented out the 4 `zero_tests` still pass. The tests also miss 3D, BC, 1D, depth and `card_writes`;
    - (2) the shared buffer never shrinks (A12);
    - (3) it is not counted in `ALIVE[6]/[7]`;
    - (4) it uses the upload heap, where `list.upload` would make a custom heap buffer when `stage() > 1`; valid;
    - (5) at integration with T13.1, the zero buffer must not go back to a chunk pool;
    - (6) T13.4 costs a reallocation per read past 64 MiB.
  - **Decision by the parent:** W4 resumed for one more commit: probes (a) and (b) committed as regression tests, and the 16 MiB cap of A12. The rest stay advisories.
  - The verifier's scratch worktrees `tmp.QEA0YZtN7m\v` and `\base` are to be removed after W4 returns (its probe sources are W4's input).
- **L68** 2026-11-27 Wave 1, second round of returns.
  - **Inline verifier (T6.2, T16.1): two blockers.**
    - B1 (T6.2): the new default overrode a set `VICTORY_CARD_WINDOWS_MB` and `VICTORY_SEND_OWN=0`, which `docs/memory.md` still promised.
    - B2 (T16.1): the distinct source's `COPY_SOURCE→COMMON` mismatched a source already promoted to another read state (new id 527).
    - Passed: (b) no deadlock or re-entry of `host()` under `LOOSE`; (c) the precedence; (d) T6.6/L55 invariants; enhanced and legacy barriers mixed cleanly over 300 rounds; every copying path leaves the destination in COMMON.
    - Its probes, base → change: id 538 1 → 0 (next list of the call), 9 → 0 (`copy_draw_copy_draw`), 1806 → 0 (`in_order`).
    - It noted a RED for T16.1 was possible after all.
  - **One correction batch by the parent:**
    - B1: the default applies only with `VICTORY_CARD_WINDOWS_MB` unset and own sends. RED `a_set_card_windows_switch_or_sends_from_ram_keep_windows_out_of_card_memory_the_cpu_maps`, then GREEN. `window_tests` and `card_only_tests` pass (26 each) under the default, `VICTORY_CARD_WINDOWS_MB=512`, `VICTORY_SEND_OWN=0` and `VICTORY_RESIDENCY_LIMITED=0`.
    - B2: the source transition is removed. New device tests `a_placed_copys_destination_is_read_by_the_next_list_of_its_call` (RED id 538 on the base `place.rs`) and `a_source_read_before_its_placed_copy_keeps_its_read_state` (RED id 527), both GREEN. They read the debug layer through a `#[cfg(test)]` hook (`MESSAGES_SEEN`, `Host::messages_seen`).
    - Checks: suite 458 passed, 1 failed (the known one); clippy clean both ways; rustfmt clean on authored lines.
    - Folded into the original commits with fixups, and the messages reworded: T6.2 `18d29a1`, T16.2 `4ad87ac`, T16.1 `f7b451b`. The pre-fix state is kept as branch `backup/wave1-inline-pre-fix`.
    - Recheck limited to B1 and B2: running.
  - **T12.1/T11.1 verifier: no blockers.**
    - The not-limited save rule equals the base's over 300,006 cases.
    - Readers against drains: 5.1 M drains, 11,099 let go, 11,098 read back, 0 bad bytes, `KEPT[3]` balanced.
    - Fallback on missing, damaged or truncated entries and a removed folder; `victory shaders` cache sequence identical to the base.
    - Suite: the known failure only (diagnostics adds the `timeline` flake `real_waits_are_recorded_with_who_ended_them`).
    - Advisories: A1, a read-back with other bindings refuses that pipeline for good (needs another process rewriting the entry); A2, ~0.2–1 ms per stage per read-back; A3, a drain clones every shader under `SHADERS`; A4, a drain within 20 s of the last save writes nothing, and device-lost runs never save at exit, so the last stretch is lost (Risk item 6, as named).
  - **T9 verifier: one blocker (ray tracing only).** `memory.rs` `opens` → `keep_stores` on a card-only buffer does not make its RAM side. `take` then sends whole pages over the structure builder's stores. Probe: store `[be,ba,fe,ca]` → `[7b,72,75,6c]`.
    - The `card_before` change is needed and correct, and it also fixes an existing T7.2 defect for windows (probe: old order puts stale card bytes into title memory).
    - Larger PC differential identical; counters balanced; merges with `feat/ram-16gb` except `docs/memory.md` (keep both).
    - W1 resumed for one correction batch: `keep_stores` → `make_ram_side`, plus both probes as regression tests.
  - **W4 follow-up** `2774d3d`: the 16 MiB cap (A12; RED Grown(16777217) ≠ Own), and two regression tests. The lifetime test fails with `keep` removed (observed), and every texture kind reads back zeros. Suite 463 passed, 1 failed (the known one), both ways.
  - **W2 returned `done`:**
    - **T13.1** `9518837`, host.rs +561. The chunks are 4 MiB D3D12 heaps with buffers placed in them on 64 KiB, not `shared_buffer` slices, because the callers read from offset 0. It saves per-copy creation and the mapping wait, not bytes per copy. Up to 16 idle chunks are kept; the sweep lets go of those idle over 2 s.
    - **T13.3** `112141d`. RED→GREEN for both.
    - Suite 464 passed, 1 failed (the known one); diagnostics 526/1; debug layer clean on the chunk tests; the relay end-to-end tests pass.
    - Independent verifier launched.
  - **Scratch:** finished verifiers' worktrees and the writers' scratch were removed by the parent. An empty `d.txt` left by an agent in the main tree was removed.
- **L69** 2026-11-27 Recheck of B1 and B2 (inline units).
  - **B1 resolved:** each switch gives the base's window kind (`VICTORY_CARD_WINDOWS_MB=512`: both sides; `VICTORY_SEND_OWN=0`: RAM; `VICTORY_RESIDENCY_LIMITED=0`: RAM). The default gives mapped windows, as T6.2 intends.
  - **B2:** the 527 is gone, but leaving the distinct source as promoted brings back chain errors in `in_order`: 0 at `8f92c7e` → 196 + 176 (538 "invalid as destination" plus 527) at `f7b451b`. The base had 983 + 823.
    - The verifier classed them as advisories (present at the base) and named three options: back to `8f92c7e`'s source barrier, keep `f7b451b`, or track the source's state per list.
  - **Parent's decision, by evidence: keep `f7b451b`.**
    - Every id 538 in the debug-layer runs (run 4: 0, run 5: 7, run 6: 3, run 10: 3, run 11: 16) is `ExecuteCommandLists … SetComputeRootShaderResourceView`: the compare list reading a placed copy's destination, the case T16.1 fixes.
    - No run showed the chain case or a 527 at the base, where the source had no barrier. So `f7b451b` keeps the base's behaviour for the source and removes the only error seen in real runs.
    - The `8f92c7e` form would add a 527 whenever shaders read the source earlier in the list, a case the runs cannot rule out.
    - The next run checks it: id 538 and 527 should both be 0.
  - The verifier's scratch was removed by the parent.
- **L70** 2026-11-27 Integration and the T9 correction.
  - **Cherry-picked onto `feat/ram-16gb`** (verified units), all clean (`docs/memory.md` auto-merged):
    - W3: T12.1 `20b2826`, T11.1 `3a32cea`;
    - W4: T13.2 `c5330b2`, T13.4 `e029b17`, A12 cap and tests `2e7c3a2`.
    - No attribution lines in the branch's commits since `dab512f`. The branch is now +1,576/−62 in 12 files over `dab512f`.
  - **W1 correction** `e06775d` on `wt/t9`:
    - `keep_stores` → `make_ram_side` before `changes_only`.
    - Tests: the builder's store survives a title write in its page (RED `[7b,72,75,6c]` ≠ `[be,ba,fe,ca]`, then GREEN); the two-sided pin; the `card_before` ordering (RED with the loop moved after `card_dirty`: title@Q `[34,59,48,9]` ≠ `[bb;4]`, then restored).
    - Suite with diagnostics 529 passed, 1 failed (the known one), both ways; clippy clean.
    - The commit body notes the `card_before` ordering also fixes T7.2 windows. Recheck limited to B1: running.
  - Still running: the T13.1/T13.3 verifier.
- **L71** 2026-11-27 T9 recheck: **B1 resolved at `e06775d`.**
  - The first and third new tests fail with their fix switched off (no `make_ram_side` in `keep_stores`: `[123,114,117,108]` ≠ `[190,186,254,202]`; old `card_before` order: title@Q `[34,59,48,9]`). All pass by default and with `VICTORY_RESIDENCY_LIMITED=0`.
  - Lock order: the same as the existing `memory.rs:737` path. No change on a larger PC.
  - Advisories:
    - the first `opens` of a card-only copy fills its whole RAM side on the recording thread under the arena lock (once per copy, ray tracing only);
    - by reading only: a builder dispatch still in flight from an earlier submission could store into such a copy before the next whole send.
  - **Cherry-picked:** T9 `3f9f7e2` (conflict in `docs/memory.md`: both paragraphs and both new table rows kept, T9's version of the `memory: ` row), and the correction `9863d5f`.
  - **Seam spot check on the merged tree** (debug layer on, one process each): the two T16.1 tests, `copies_stand_where_the_list_has_them_mixed`/`_on_the_card` and `copy_draw_copy_draw` pass. Their 4 MiB buffers are card-only now (T9).
  - The verifier's scratch was removed by the parent.
- **L72** 2026-11-27 T13.1/T13.3 verifier, the last integration, and the seam check.
  - **T13.3: pass.** Relay tests pass, plain and with a thread freeing fetch buffers and chunks every 50 µs (1,130 frees in one test), with and without the debug layer. Advisories: (e) its sweep test changes process-wide `RELAY_INTO`/`CARD_WORK` in the parallel suite; (f) no test pins the relay lock discipline; (g) a fetch over 2 s is let go at the next sweep (harmless).
  - **T13.1: blocker B1, it raises RAM on this driver, against S1.**
    - Committed small upload buffers cost about their size here: 4 KiB costs 4 KiB, a 100 KiB shared buffer about 100 KiB. A placed slice always takes 64 KiB, and up to 16 idle chunks (64 MiB) plus the current one stay.
    - Probe, 2,048 copies of 4 KiB: base +72 MB, T13.1 +192 MB; plus 512 × 100 KiB: 138 → 272 MB; 64 mip chains of 512² RGBA8: 150.8 → 192.0 MB. Not limited: identical to the base.
    - Gain: allocation about 5× faster. Item 4 passed every probe (6 threads, a sweeper every 200 µs, 12,229 uploads, 0 bad bytes).
    - The fix would hand callers an offset, with slices at 512 B.
    - B2 (a new clause on the memory line) is waivable, as with T5.1 and T7.2.
  - **Parent's call:** T13.1 is not integrated; it stays on `wt/t13-1` and its worktree is kept. It needs the user's decision (park it, or redesign with offsets). On this driver the base is already close to exact size, so a redesign would mostly buy allocation speed, not RAM.
  - **T13.3 alone cherry-picked** as `c8c0c18`. The conflicts with T13.1's code in `sweep()`, its comment, the block after the chunk tests and the docs paragraph were resolved by hand. Compared with `git diff 9518837 112141d`, the result is identical except the intended adjustments (the `sweep` comment, `limited` inlined). The fetch tests pass (8).
  - **Seam check on `c8c0c18`:**
    - `cargo test --locked -p victory-gpu --features diagnostics --no-fail-fast`: 555 passed, 1 failed (the known `views_are_made_beside_the_heap_and_copied_in`);
    - the default suite: 493 passed, 1 failed (the same);
    - `VICTORY_RESIDENCY_LIMITED=0` with diagnostics: 555 passed, 1 failed (the same);
    - clippy clean both ways.
    - The debug-layer `place_copy` tests passed on the merged tree (L71).
  - **Diag build** `cargo build --locked --profile diag -p victory --features diagnostics`: 55.5 s, clean, `target\diag\victory.exe` 15,100,416 bytes, 22:52 local.
  - **Run 12 prepared, not launched:** `run12-wave1.sh` is `run10-t72.sh` with its output in `run12-wave1\` (counters copied; the name was checked free). Windows in mapped card memory are now the default, so no `-More` switch is added. It waits for the user's go.
  - Worktrees `t9`, `t12` and `t13-2` were removed; their `wt/*` branches are kept. Every verifier's scratch was removed, except the T13.1 RAM probe sources in the session scratchpad (`probe_ram_only.rs`, `probe_mips.rs`), kept as evidence for the decision.
  - **Branch:** 11 wave-1 commits over `dab512f`.
- **L73** 2026-11-27 The user, verbatim: "si lancia il runa". The parent checked that no `victory.exe` or `typeperf.exe` was running, that HEAD was `c8c0c18` with a clean tree and that no source was newer than the diag build, then launched `run12-wave1.sh`.
  - **Result:**
    - Reset 1 min 12.6 s after start (22:10:42 → 22:11:54.6 UTC), `DXGI_ERROR_DEVICE_RESET`, then "no host list for a state prelude; device removed".
    - The start lines confirm `windows_bar_mb=2048 supported=true limited=true` (T6.2) and `card_only=true limited=true send_own=true` for title buffers (T9).
  - **Debug layer:**
    - id 538: 0 (run 11: 16); id 646: 0 (16); no id 527. T16.1 and T16.2 confirmed on a real run.
    - id 971: 58 warnings ("library does not have a pipeline stored"), all in the last 10 s. Run 11 ended in a reset with no exit save, so its burst's pipelines were missing from the library (T12.1's A4); they are made again, harmless.
    - "Kernel memory failure": 13, as in runs 10 (16) and 11 (7).
  - **Last memory line**, 3 s before the reset:
    - host copies 4,614 (2,984 MB), of them 1,203 mapped windows (2,004 MB);
    - card-only windows 0;
    - **T9's card-only title buffers: only 8 (82 MB)**, since most of the burst's large buffers are written by shaders and keep their RAM side.
  - **Typeperf**, aligned on the first sample with private bytes over 1 GB:
    - the burst came ~5 s earlier than run 10 and ~13 s earlier than run 11, and rose faster (private 12.8 → 25.7 GB in ~17 s);
    - least free RAM 182 MB (run 10: 9, run 11: 28);
    - paging peak 309,165 pages/s (226k, 246k);
    - private 26.0 GB, working set 11.3 GB, shared GPU memory 4,549 MB (≈ runs 10–11), VRAM 12,808 MB.
  - **Reading:** wave 1 does not move the reset. The levers take off hundreds of MB, while the burst asks for several GB within seconds. Physical RAM at the peak is a working set of ~11 GB plus ~4.5 GB of shared GPU memory.
  - **Next:** waits for the user. Candidates: the safety valve (plan step 6: pace the burst on `ram_band`, `host.rs:442`; a read-only map first), or a read-only map of what grows the working set in the burst's ~17 s.
  - **Report:** new "Run 12" section, plus a row in the runs table.
- **L74** 2026-11-27 The user, verbatim: "Allora, visto che da quanto ho capito regolare il ritmo del burst è fondamentale al fine di poter avviare il gioco, direi di creare un sottotask ODD molto dettagliato per questo punto. Dobbiamo trovare in tutte le maniere un modo per poter sistemare questo problema. A tal fine proporrei di fornirmi un prompt da utilizzare in una nuova sessione al fine di creare questo sottotask ODD."
  - The parent wrote the prompt for a new session; no code changed. Anchors checked at `c8c0c18`: `RamBand` at `host.rs:433` and `ram_band` at `host.rs:442`; the heap pass budget per band at `draw.rs:705`; the safety valve as the report's "Next steps" names it.
  - **Next:** the new session creates the burst-pacing sub-task (T17) from that prompt. T13.1's decision and the push stay open.
- **L75** 2026-11-27 The user, verbatim: "possiamo lanciare l ultima build con profilo xbox serie s e resize bar e raytracing off?"
  - Read as: the diag build at `c8c0c18` (the run 12 build; no source newer than it), `--console series-s`, `VICTORY_WINDOWS_BAR_MB=0` (T6.2's windows in card memory the CPU maps off; ReBAR itself stays on in the firmware, so the 4 KiB awake buffer still uses it), no `-RayTracing`. Everything else as run 12 (debug layer, DRED, `-LowRam`, typeperf).
  - **Run 13** (`run13-series-s-nobar.sh`; its `play-series-s.ps1` is `scripts\play.ps1` at `c8c0c18` with absolute paths and `--console series-s`, diff checked). Output in `run13-series-s-nobar\` (counters copied; the name was checked free). Nothing else was running; HEAD `c8c0c18`, clean tree.
  - **Run 13 result:** device reset at 1:11.1 (22:25:29.1 UTC; run 12 1:12.6, run 8S 1:15). Debug ids 538/527/646 at 0; 971 ×87 (run 12 ended in a reset); 547 once, after the removal.
    - Series S lowers private bytes before the burst (9.2 against 11.8 GB at 40 s) and at the peak (21.6 against 25.4 GB); VRAM 10.2 GB against 12.8; the burst starts a few seconds later.
    - RAM still runs out (least free 3 MB; paging 207k pages/s). With the mapped windows off, the windows went to the card alone (1,127, 1,915 MB).
    - **Reading:** neither the profile nor the mapped windows move the reset; the burst decides it. Next stays the burst pacing (T17, L74).
  - **Report:** new "Run 13" section, plus a row in the runs table.
- **L76** 2026-11-27 New session. The user pasted the prompt of L74; verbatim:

  ~~~text
  Lavoriamo sulla feature ODD "ram-16gb" (branch `feat/ram-16gb`, HEAD `c8c0c18`, nessun push).
  Obiettivo di questa sessione: creare un sottotask ODD molto dettagliato, T17 "Regolare il ritmo del burst
  di caricamento", senza scrivere codice. Le mie parole, da riportare testuali nella spec:
  "visto che da quanto ho capito regolare il ritmo del burst è fondamentale al fine di poter avviare il gioco,
  direi di creare un sottotask ODD molto dettagliato per questo punto. Dobbiamo trovare in tutte le maniere
  un modo per poter sistemare questo problema."

  ## Leggi prima
  1. `odd/tasks/ram-16gb.md`: header, `## Specs`, `## Tasks`; poi nel `## Log` le voci L45–L74
     (soprattutto L47, L59, L61, L72, L73, L74). Recupera anche il mirror Engram `odd/ram-16gb/tasks`.
  2. `odd/reports/gpu-device-reset-16gb.md`: tabella dei run, sezioni "Run 10", "Run 11", "Run 12",
     "Next steps for the clean session" (l'ultimo punto è la "safety valve").
  3. I log dei run in `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\`
     (`run10-t72\`, `run11-rebar\`, `run12-wave1\`: log del gioco + `system.csv`/`process.csv` di typeperf a 1 s).
     La cartella è condivisa con altre sessioni: non scrivere su file che esistono già.

  ## Cosa sappiamo (verifica sui file, non fidarti di questo riassunto)
  - Il PC: 16 GB di RAM, RX con 15,6 GB di budget VRAM, ReBAR attivo, pagefile gestito dal sistema.
  - Run 12 (tutta l'ondata 1): reset del device a 1:12 dall'avvio (`DXGI_ERROR_DEVICE_RESET`, timeout GPU).
    Nel burst i byte privati salgono da 12,8 a 25,7 GB in ~17 s. RAM libera minima 182 MB, paging fino a
    ~309k pagine/s. Al picco: working set ~11 GB + ~4,5 GB di memoria condivisa GPU, VRAM 12,8 GB (82%).
  - Le leve dell'ondata 1 tolgono centinaia di MB; il burst ne chiede diversi GB in pochi secondi.
    Il reset arriva dopo il burst, con un timeout GPU: plausibile uno stallo per paging, non dimostrato.
  - `ram_band` (`crates/victory-gpu/src/host.rs:442`, `RamBand` a :433) legge la pressione su RAM e commit.
    Oggi su di essa agisce almeno il budget della heap pass (`draw.rs:705`, T6.6). Non sappiamo cos'altro.

  ## Cosa fare (protocollo ODD, solo lettura sul codice)
  1. Mappa in sola lettura con explorer in parallelo (fino a 4), ognuno con un compito stretto e una
     risposta ≤ 2k token con evidenza path:line:
     a. Chi legge `ram_band` e la pressione RAM/commit oggi, e cosa fa durante un burst. Con quale
        ritardo il segnale vede la crescita: ogni quanto viene campionato, e da quale thread.
     b. I produttori del burst, cioè tutto ciò che alloca memoria in quei 17 s: streaming DirectStorage
        (`victory-hle` dstorage), worker delle pipeline (`pipeline/make.rs`), upload e send-ahead delle
        texture (`texture/ahead.rs`), texture host piazzate (`resource.rs`), finestre e copie create
        ai draw (`shadow.rs` `loose`/`lookup`), host list, memoria di send.
        Per ognuno: dove si può frenare o mettere in coda senza deadlock (lock tenuti, thread del
        titolo contro thread nostri), e cosa vede il titolo se lo rallentiamo.
     c. I segnali disponibili e il loro costo e ritardo: memoria fisica disponibile, commit,
        working set, budget DXGI locale e non-locale (`QueryVideoMemoryInfo`), page fault/s,
        `CreateMemoryResourceNotification`.
     d. La timeline dei run 10–12 secondo per secondo: quale categoria cresce quando (righe
        `memory…` del log e typeperf, allineate sull'avvio del gioco), e se il reset segue un picco di paging.
  2. Da quella mappa, scrivi nel documento il blocco `### T17 Regolare il ritmo del burst`:
     - una nuova spec S10 con le mie parole testuali (sopra);
     - assunzioni numerate A13+ dove i numeri mancano, segnate come assunzioni;
     - sottotask T17.1…T17.n, ognuno un solo comportamento, misurabile A/B con uno switch
       (`VICTORY_…=0` per tornare alla base) e da solo in un run. Per ognuno indica: problema, evidenza
       path:line, comportamento dove la RAM limita i budget (`residency::limited_host_ram()`, altrove
       invariato), superficie di modifica, dimensione stimata, test RED, riga Risk (high-risk item 1–6),
       route (inline o writer), il run che lo misura e cosa deve mostrare;
     - prima i sottotask di sola misura o diagnosi, poi i freni sui produttori nostri (pipeline,
       upload, copie, send), per ultimi quelli che rallentano il titolo (per esempio il completamento
       delle richieste DirectStorage), con isteresi tra le bande e un pavimento d'emergenza;
     - tra le alternative "in tutte le maniere", tieni anche gli esperimenti senza codice che spettano
       a me: TdrDelay più alto (registro, admin, riavvio) per confermare lo stallo, pagefile fisso più
       grande, profilo Series S solo come dato (D1). Presentali come decisioni mie (D-numerate),
       non come fix.
  3. Aggiungi la voce di Log (L75 in poi) con questa richiesta testuale, gli explorer usati e le
     conclusioni, e aggiorna la riga Status e il mirror Engram.
  4. Chiudi con il piano T17 in breve, il primo sottotask consigliato, e una sola domanda per il mio via.

  ## Vincoli
  - Niente modifiche al codice né run in questa sessione: solo il documento e il mirror Engram.
  - Ogni task e ogni run aspettano il mio via; una domanda alla volta.
  - Artefatti in inglese; specs con le mie parole testuali; nessun requisito che non ho chiesto.
  - T13.1 resta fuori (non integrato, decisione aperta); niente push né PR.
  ~~~

  - **Numbering:** while this session worked, another session wrote L75 (run 13), so this entry is L76. The block keeps the document's English title, "T17 Pace the loading burst".
  - **Explorers:** four ran in parallel, read-only (Mapping trigger; S7 allows up to 4): (a) the readers of `ram_band` and the sampling delay; (b) the burst's producers and where to brake them; (c) the signals, with their cost and delay, from Microsoft Learn; (d) the second-by-second timeline of runs 10–12.
    - Parent spot checks: `host.rs:442-482`, `dstorage.rs:228-246,865-878`, `residency.rs:62-78`, `host.rs:6008-6020`, `make.rs:358-382`, `copystat.rs:1013`, `host.rs:10613`, `xmem.rs:1945-1960`, `crates/victory-hle/Cargo.toml:11`, run 10 log L7620-7622/8011/8133, and the run 12 log (grep).
    - A web fetch of the Microsoft TDR registry page.
  - **(a) What reacts to pressure today:**
    - Two readers keep their own band. The heap pass caps new copies at 256/128/32 MiB per band and samples once per pass, at most once per title frame (`draw.rs:715-723`, `2401-2411`). The window sweep samples at most once a second, only before a submission (`shadow.rs:3672-3676`, `host.rs:548-557`).
    - In Watch and High the window sweep keeps 256 or 128 MiB of idle copies that Calm would free.
    - Nothing blocks, sleeps or holds back the title's allocations, DirectStorage, pipeline workers or uploads on a RAM signal.
    - `VICTORY_RESIDENCY`'s checks are off by default. The only line naming a band is the heap pass's deferred line (`draw.rs:817`).
  - **(b) Producers, ranked:**
    - Ours to brake, costing only time: early and slow pipelines (`make.rs:361-380`), DirectStorage admission (`dstorage.rs:871-875`), textures picked by index (`draw.rs:2749-2766`, `resource.rs:1725`).
    - Ours, but the title reads zeros: the heap buffer pass budget.
    - Only by slowing the title: lists in the air (`send_late`, `host.rs:6014-6016`), and draw-time copies and host textures, with a bounded wait only, before the locked calls.
    - Not safe: requested and screen pipelines, refused draw copies, refused send memory.
    - `loose` and `lookup` allocate under global write locks (`shadow.rs:6618,6199`), and `pool::staging` holds the pool lock across a 64 MiB allocation (`pool.rs:426-436`). So a brake must sit before those calls.
  - **(c) Signals:**
    - `GlobalMemoryStatusEx` and `K32GetProcessMemoryInfo`: documented as instant, already called before each submission, and the exact inputs of `ram_band`.
    - `QueryVideoMemoryInfo`: already on hot paths. `RegisterVideoMemoryBudgetChangeNotificationEvent` is never used.
    - PDH: its interval is in whole seconds. `NtQuerySystemInformation`: undocumented layout. `CreateMemoryResourceNotification`: no documented threshold.
    - `residency.rs:66-75` already limits sampling to once per 32 ms with an atomic: a pattern for T17.3.
  - **(d) Timeline of runs 10–12:**
    - The same order in all three: host textures first (title-filled copies, then render targets), then windows, card, shared and upload buffers in one interval. Host textures grow most (+2.7, +4.8, +4.8 GB).
    - The loss comes 11–24 s after the biggest paging peak, within 1 s of a second ~190–220k pages/s spike, with nothing of ours on the card. Consistent with a stall on paging; not proven.
    - Memory lines come every ~5.1 s, and one is missing in each burst.
    - **Correction:** in run 10 the device was gone at 19:31:48.50 UTC (log L7621-7622, spot-checked). That is 6.1 s before the `RemoveDevice` line at 54.56, which only marks when the debug layer's queue was read. So the report's run 10 reading, "reset 6 s after the burst, private bytes flat", describes a game that had already lost the device. The report was not changed in this session (the document only): correction owed.
    - The report's typeperf t counts samples (~1.015 s apart), so it runs ~1 s behind after t≈60.
  - **Other checks:**
    - The memory line's upload figure is a cumulative "made so far" (`copystat.rs:1013`).
    - "0 DirectStorage writes" counts only writes into mapped physical pages (`host.rs:10613`), not DirectStorage activity.
    - The title never called `XMemGetWorkingSetStatistics` in run 12 (its first call logs; 0 lines), so that is not a lever.
    - The TDR page: `TdrDelay` is a REG_DWORD in seconds, "The default value is 2 seconds", "only during the driver development process"; it does not say whether a reboot is needed.
  - **Reconciled:** the Tasks lines of T6.2, T16.1 and T16.2 named their pre-fix commits. They now name `18d29a1`, `f7b451b` and `4ad87ac`, as L68 and the mirror have.
  - **Written:** S10, A13–A17, T17 (T17.1–T17.10), D5, D6, D1's run 13 data, and the Status line. No code changed; no run.
  - **Next:** T17.1 waits for the user's go. D5 and D6 are the user's, at any time. T13.1's decision and the push stay open.
- **L77** 2026-11-28 The user, verbatim: "Concentriamoci ora sul task 17. Se possibile utilizza più agenti in contemporanea per velocizzare il lavoro. Presta molta attenzione a questo task, molto importante. Nessuno ci corre dietro, buon lavoro."
  - Read as the go for T17's code (S4, S7). Each run still waits for the user's go (T17's rules). Receipt-driven development is off (global), so there is no native review: verification follows each Risk line.
  - **Plan, by dependency:**
    - **Wave A, now:** W1 T17.1, W2 T17.2, W3 T17.3, three writers launched together. Writer trigger (a): three independent units of several files each. Each writer has its own worktree in `..\victory-wt\` on `wt/t17-<n>` from `c8c0c18` and shares the main `target\` (L62's pattern: one build at a time). Writers leave their changes uncommitted; the parent commits each unit in its worktree and cherry-picks it.
    - **Shared files:** `copystat.rs` (W1, W2); `draw.rs:715-723` and `shadow.rs:3651-3676` (W1's band mirrors, W3's band). The parent merges them, then puts T17.2's latencies and T17.3's band on T17.1's line.
    - **Wave B, after T17.3 is verified and integrated:** T17.4, T17.5, T17.9 and T17.10 by four writers, on the `pace` API; T17.6 inline by the parent (~70 lines).
    - T17.7 and T17.8 keep their condition: they wait for T17.1's run.
    - At most four writers at once (S7).
  - **The `pace` API wave B builds on** (W3 makes it): `pace::Band { Calm, Watch, High, Floor }`; `pace::band()`, the process band; `pace::brake(switch) -> Option<Band>`, `Some(band)` only where limited, with `VICTORY_PACE` and the brake's own switch not `0`.
- **L78** 2026-11-28 W2 returned `done`: **T17.2** committed by the parent as `8db21e8` on `wt/t17-2` (new `host/heartbeat.rs` 523 lines, of them 163 of tests; `host.rs` +10; docs +4).
  - `crate::host::heartbeat::heartbeat_latency_us() -> Option<(u64, u64)>` gives (last, largest since the previous call); `largest` also counts a beat still waiting, so a stall shows while it lasts. A beat over 500 ms logs one `GPU heartbeat slow:` line with the RAM and video memory figures. Started in `create()`, stopped by `Drop` (in a run the host is a static, so the thread ends with the process or the device).
  - RED → GREEN for each rule: the switch (`only_0_switches_the_heartbeat_off`, `with_the_switch_at_0_no_queue_is_made`), the idle device (17 µs; 12–214 µs over 5 runs), a stall told once, the slow line's numbers, the host's start.
  - The writer's checks: suite 493 passed, 1 failed (the known one); diagnostics 561/1, the same with `VICTORY_GPU_HEARTBEAT=0`; clippy clean both ways; no rustfmt hunk on its lines.
  - **Parent's call:** the heartbeat is not gated on `VICTORY_PACE`. `VICTORY_PACE=0` turns off T17.3 and the brakes (T17.3's switch line); the instruments T17.1 and T17.2 stay, so a brakes-off run can be compared.
  - Assessment: `high` with item 6 named; independent verifier launched (RDD off: no native review).
- **L79** 2026-11-28 W3 returned `done`: **T17.3** committed by the parent as `a62e531` on `wt/t17-3` (new `pace.rs` 781 lines, of them 338 of tests; draw.rs +31, shadow.rs +45/−2, host.rs ±2, lib.rs +2, docs +23).
  - API for wave B: `pace::Band { Calm, Watch, High, Floor }` (`Ord`; `Band::ram_band()` maps Floor to High), `pace::pacing()`, `pace::band()` (Calm before the first sample and where not pacing), `pace::brake(switch) -> Option<Band>` (`None` also before the first sample), `pace::shared_band() -> Option<RamBand>` for the heap pass and the window sweep.
  - One detached thread, "victory pace", samples `ram_sample()` every 50 ms and stores the band in one `AtomicU8` (a sentinel until the first good sample). `made_host()` is no longer diagnostics-only, so the thread can read video memory at a band change.
  - The readers: `pass_band()` returns the shared band first; `let_go_idle()` has a new first branch through the pure `window_limits`, the old sampling kept behind `else if`.
  - Log line at each change, every build where pacing: `memory, pace: the process RAM band changed from=… to=… free_mb=… headroom_mb=… working_mb=… private_mb=… projected_mb=… shared_mb=…`.
  - Readings where A14/A15 leave a case open (in doc comments): a rise is never projected; fewer than 4 samples use the oldest; real timestamps; no band before the first sample; a failed sample changes nothing; Floor's exit also needs its entry to stop holding; Floor exits to High only; the 200 ms count from entering the band; `ram_band`'s previous band is the process band with Floor as High; video memory only at a change; Floor shows as "high" on the heap pass line.
  - RED → GREEN for each rule (High entered at ~2,750 MiB free, ~969 ms before the 2 GiB level; Floor; Floor's exit; the level rules; the dwell; `brake`; the readers; Floor as High for both readers; the heap pass's own sample where not pacing, run alone). Also: one spawn from 8 racing threads; a brake switch read once per name.
  - The writer's checks: suite 506 passed, 1 failed (the known one), the same with `VICTORY_PACE=0` and with `VICTORY_RESIDENCY_LIMITED=0`; diagnostics 568/1; clippy clean both ways; no rustfmt hunk on its lines.
  - Open for the merge: `window_limits` repeats the old Watch/High numbers, kept apart for W1's merge.
  - Assessment: `high` with item 4 named; independent verifier launched.
- **L80** 2026-11-28 W1 returned `done`: **T17.1** committed by the parent as `212387b` on `wt/t17-1` and cherry-picked onto `feat/ram-16gb` as `8cce4d1` (+546/−2 in 8 files; `host.rs` untouched).
  - victory-gpu's public `stream_request_started()` / `stream_request_finished(bytes)` exist in every build and do nothing without diagnostics (the `timeline::span` pattern), so victory-hle needs no switch; DirectStorage's `work()` calls them around `execute`, outside the lanes lock.
  - The band mirrors: `copystat::band_seen(BandReader, RamBand)`, two lines each in `pass_band` and `let_go_idle`.
  - The thread "victory-pressure-trace" starts at the first submission (`copystat::submission_begins`), so device creation stays W2's.
  - It reads `video_memory_groups()`, not `video_memory()`: the latter keeps the last look for its 256 MB budget-change line, so frequent reads would change when that line fires.
  - "Requests in flight" counts requests a worker runs (at most 4), not those queued in lanes. Window and buffer copy bytes are one figure (`shadow::took`). Texture staging (`texture::STAGED`, private) is left out of "upload alive".
  - RED → GREEN: `the_pressure_line_gives_the_interval_and_both_bands`, `the_pressure_line_names_what_is_not_there_yet`, `the_switch_at_0_starts_no_trace`, `the_switch_sets_the_period`, `pipelines_are_counted_by_the_queue_they_are_taken_from`; plus the wiring test `a_look_reads_the_producers_counters`.
  - The writer's checks: victory-gpu 493/1 (the known one), diagnostics 561/1; victory-hle 159 passed with and without diagnostics; the touched modules with `VICTORY_RESIDENCY_LIMITED=0` pass; clippy clean for both crates both ways; no rustfmt hunk on its lines.
  - Assessment: native `high` from `process_boundary` (a new thread), with no item named. Parent's reading: no high-risk item applies, as T17.1's Risk line says. Every change is diagnostics-only and only counts (`Pending::made_as` included), so the writer's self-verification stands and there is no verifier.
  - **Owed at the integration:** the pace band and T17.2's latencies on this line. T17.2's slow line and T17.3's band-change line call `video_memory()`; they should read `video_memory_groups()` for the reason above.
  - Parent spot check on `8cce4d1`: `cargo test --locked -p victory-gpu --features diagnostics --lib -- pressure_tests pipelines_are_counted_by_the_queue`: 6 passed.
- **L81** 2026-11-28 T17.2 verifier: no blocker against the letter of the spec, and one finding that defeats its purpose.
  - **Finding:** probes in scratch on this PC. With two other copy queues saturating the copy engine (256 MiB copies, 7 ms each), an empty signal on an idle copy queue stays at p50 7 µs, max 59 µs (idle: 7 and 41 µs). A 4-byte `CopyBufferRegion` then a signal goes from p50 231 µs idle to 5,683 µs busy. An empty signal on a direct queue takes ~1 µs. So an empty signal completes without waiting for the engine, and "with no work" cannot show a copy engine held up by paging. The doc's claim ("the card, or the system's memory manager feeding it, stood still") is unsupported for that case.
  - **Parent's decision, by that evidence:** each beat runs one pre-recorded 4-byte copy between two 64 KiB buffers of its own before its signal; it falls back to the empty signal if they cannot be made. T17.2's Behaviour line is rewritten. This is an instrument's detail and serves T17.2's own Problem line; S10 is unchanged.
  - Also in the same correction batch: one more line with a logged slow beat's full length when it completes (advisory 1: otherwise a recovered stall's length is logged nowhere); `video_memory_groups()` in the slow line (advisory 2); the verifier's probes as regression tests (a stray event set mid-stall completes no beat; the fence at `u64::MAX` ends the thread; the busy-engine case, `#[ignore]` if not deterministic); the doc claims fixed.
  - **Other verifier results:** item 6 probe, direct-queue empty-signal round trips, 3 s each with the heartbeat on/off/on/off: p50 1 µs and p99 2 µs every time, max 100–161 µs; no difference beyond noise. Builds without diagnostics: the test list and outcomes equal the base's. Concurrency: no defect (`made_host` is `OnceLock::get`, so `create()` cannot deadlock; the thread takes no lock of ours).
  - **Mutations:** "Drop sets no stop event", "no `waiting()`" and "not told once" are each caught. "The event decides completion" survives the 6 tests; the new test a) is for it. "`from_env` ignores the variable" survives a default run and is caught only with `VICTORY_GPU_HEARTBEAT=0`, so that run joins the unit's checks.
  - Advisories left as they are: with `VICTORY_RECORD` the recorder lists this queue (`record.rs:1271`); one event handle stays open on a stop mid-stall (tests only); `VICTORY_PACE` is ignored (L78's call; T17.1 does the same).
  - W2 resumed for one correction batch; the recheck is limited to these items.
- **L82** 2026-11-28 W2's correction batch returned `done`; the parent folded it into the T17.2 commit, now `186f712` on `wt/t17-2` (heartbeat.rs +448/−65, docs ±3).
  - Each beat re-executes one list recorded once: a 4-byte `CopyBufferRegion` between two 64 KiB DEFAULT buffers in COMMON state (promoted implicitly on the copy queue), then the signal. If the copy cannot be made, the start line is a warning and the beat is an empty signal.
  - A slow beat logs again when it completes, with its full length; the slow line reads `video_memory_groups()`.
  - **Beyond the brief:** GPU work now names the heartbeat's buffers, so the thread frees them, its queue, fence and event only when it stops between beats. Mid-beat, on a failed signal or with the fence at `u64::MAX` it forgets them (128 KiB, a queue and an event leak after a real device loss).
  - **Measured** (4-byte copy plus signal): 1.4–1.6 ms on an otherwise idle card (some 0.3–0.5; a GPU waking at 10 Hz, inferred), 0.19–0.6 ms while other GPU tests ran, 7.8–15.2 ms with the copy engine busy. The empty signal was 12–69 µs idle and 10–43 µs busy.
  - Tests: (a) `a_stray_set_of_the_event_completes_no_heartbeat` and (b) `a_fence_set_to_all_bits_ends_the_heartbeat` each fail under their mutation; (c) `a_busy_copy_engine_holds_the_heartbeat_up` was RED against the empty signal (idle median 50 µs, busy 13 µs) and passed 16 of 16 after (192 MiB of VRAM); the stall test now asks for two lines, RED 1 ≠ 2; plus `without_its_copy_the_heartbeat_still_runs`.
  - The writer's checks: heartbeat filter 10 passed, the same with `VICTORY_GPU_HEARTBEAT=0`; diagnostics suite 565/1 twice; default suite 493/1; clippy clean both ways; rustfmt clean on heartbeat.rs.
  - Recheck by the verifier, limited to these items: running.
- **L83** 2026-11-28 T17.2 recheck of `186f712`: items 1, 2, 3, 5, 6 and 7 pass, and the first finding is fixed (without `ExecuteCommandLists`, test (c) fails: busy median 32 µs). Tests (a) and (b) catch their mutations. The `mem::forget` paths have no use-after-free; they leak once per process on a real device loss.
  - **One blocker, caused by the correction:** test (c) failed in 1 of 5 runs of the parallel diagnostics suite (idle median 560 µs, busy 1,907 µs, under 4×), because other GPU tests load the card in either phase. No other test failed in those runs.
  - **Advisories:** on a real device loss, a slow beat first logged "completed after N ms", then "device is gone"; the module doc said the thread ends only on drop or device loss, and that "it changes nothing" although each beat now uses the copy engine.
  - **The parent's inline fix,** in the same worktree, uncommitted:
    - (c) takes up to three tries of (5 idle, 5 busy), passing at the first that shows the hold. An empty signal fails every try (busy ~30 µs, under the 1 ms floor).
    - The device-gone check comes before the "completed" line.
    - The module doc's two claims are corrected.
  - Proof: `rustfmt --edition 2024 --check` on heartbeat.rs is clean, and clippy with diagnostics built with no warning. The verifier's repro (the diagnostics suite five times) was stopped by Claude Code before its first test, because the PC ran low on memory (the T17.3 verifier was running too). It is to be run again only on the user's word.
  - Question asked, verbatim: "Claude Code ha fermato per mancanza di RAM le 5 esecuzioni della suite diagnostica che dovevano confermare la correzione di T17.2 (test instabile sul copy engine occupato). Come procedo?" The user chose, verbatim: "Dopo il verifier T17.3 (Consigliato)". Option text: "Aspetto che il verifier di T17.3 finisca, poi rilancio le 5 esecuzioni una alla volta, senza altri build in parallelo."
  - The user, verbatim: "ok, procedi pure". No cargo process was running: the T17.3 verifier's background mutation run had been stopped too, so it was asked to finish in the foreground.
- **L84** 2026-11-28 T17.3 verifier (`a62e531`): the behaviour meets S10 and A13–A15; one blocker, in the tests only.
  - **Pass:** one thread, 50 ms, one atomic; the level rules plus the trend, Floor, hysteresis and dwell; the readers, with Floor as High (`window_limits` equals the old match); one line per change; no thread and today's sampling elsewhere; a set `VICTORY_HEAP_PASS_MB` wins; the three `ram_band` tests untouched.
    - Probes: from 6 GiB at 0.76 GB/s, High at 2,737 MiB free and Floor at 1,215 MiB; Floor's exit at exactly 500 ms (550 Floor, 600 High); each move up in one sample.
    - Item 4 passes: one start (mutant caught); the reader's path is a `OnceLock` fast path plus two relaxed loads; the sentinel is never decoded; spawn failure leaves the readers on their own sampling. With `VICTORY_PACE=0` or `VICTORY_RESIDENCY_LIMITED=0` the code paths equal the base's.
  - **B1 (blocker, tests):** `the_heap_pass_samples_its_own_band_where_not_pacing` uses `pacing()` as its own oracle, so nothing pins the switch. Mutant: `VICTORY_PACE` read as `None` → `VICTORY_PACE=0 cargo test … pace:: heap_pass window_tests`: 40 passed. Fix: pure `pacing_from(limited, read)` and `pass_band_from(shared, own)` with tests.
  - **Readings a)–k):** a, b, c, f, g, h, k pass; d, e, j defensible.
    - **i) has an effect:** after a High held by the dwell or the trend, the next level is taken from High's Calm marks (free ≥ 4 GiB) instead of Watch's (≥ 6 GiB). Probe: free 1.9 → 3.9 → 5 GiB gives Calm after 200 ms where `ram_band` chained alone stays Watch until 6 GiB. Fix: chain the level on its own output and take the highest of it, the trend and Floor.
  - **Item 6, step response:** one drop is projected ×5 for 200 ms. 500 MiB at 4.4 GiB free gives High for 200 ms; 1.2 GiB at 6 GiB free gives Floor for 700 ms, then High for 200 ms. With T17.10 a single large allocation would brake the title's threads up to ~0.9 s. The projection's Floor entry (< 512 MiB) buys Floor at 1,215 instead of 1,024 MiB free in the burst, ~0.25 s earlier. A spec-level matter of A15: the user's decision before wave B.
  - **Other advisories:** M6, the sweep ignoring the shared band, fails no test; a 17th brake switch name would read the environment on every call (T17 has 7); the band lags by its own page-fault stalls (real timestamps keep the slope honest); the T17.1 band mirrors stay Calm while pacing, so the trace must read `pace::band()`; `video_memory()` from the thread (owed, L80); docs could say that Floor shows as "high" on the heap pass line.
  - **Mutants caught:** no dwell, Floor exits at once, a spawn per call, no trend, Floor exits to the level, the timer kept under the marks, and `pass_band` ignoring the shared band (alone). **Not caught:** M3 (B1), M6.
  - Checks: suite 506/1; with its 7 probes, 513/1 under `VICTORY_PACE=0` and `VICTORY_RESIDENCY_LIMITED=0`, diagnostics 575/1; clippy clean both ways; rustfmt clean on pace.rs.
  - Next: the T17.2 suite runs (L83), then one correction batch to W3: B1, i), M6, `video_memory_groups()`, the docs line, the verifier's probes as tests, and A15's Floor entry as the user decides.
- **L85** 2026-11-28 Question asked, verbatim: "A15: la proiezione della RAM libera (calo degli ultimi 200 ms moltiplicato per 5) deve poter far entrare la banda in Floor, o solo in High?" The user chose, verbatim: "Floor solo sui livelli (Consigliato)". Option text: "Floor entra con RAM libera < 1 GiB o margine di commit < 1 GiB; la proiezione resta solo per High (< 2 GiB). Nel burst Floor arriva ~0,25 s più tardi (1,0 invece di ~1,2 GiB liberi); una singola grossa allocazione non porta mai in Floor, quindi i freni di T17.10 non scattano a vuoto."
  - A15 rewritten; T17.3 reopened for the correction batch. Floor's exit rule then needs no projection clause (reading f).
- **L86** 2026-11-28 T17.2's proof and integration.
  - The diagnostics suite five times, alone: 565 passed, 1 failed (the known one) each time. (c) passed at its first try every time: idle beats 0.12–12.8 ms, busy 0.13–23 ms, busy medians 6.5–10.8 ms.
  - The parent's fix folded in: T17.2 is `72aa6a7` on `wt/t17-2`, cherry-picked onto `feat/ram-16gb` as `6ee3405`. One conflict, in `docs/memory.md`: both switch rows kept.
- **L87** 2026-11-28 W3's correction batch returned `done`; folded into the T17.3 commit, now `1ef737a` on `wt/t17-3` (pace.rs +274/−65, draw.rs +41/−14, shadow.rs +75/−29, docs ±).
  - B1: `pacing()` calls the pure `pacing_from(limited, read)`. The heap pass is `pass_band_from(shared_band(), own_pass_band)`, the old body in `own_pass_band()`. Each mutant fails a test: `VICTORY_PACE` read as `None` in `pacing()` (under `VICTORY_PACE=0`) or inside `pacing_from` (3 tests); `pass_band` passing `None`; `pass_band_from` always taking its own sample.
  - M6: the sweep's limits come from `sweep_limits()` → `sweep_band_from(shared_band(), own_sweep_band)`; the old inline match is gone and `window_limits` holds the numbers. Both mutants fail a test.
  - i): `Pace.level` chains on its own output; wanted is the highest of it, the trend's High and Floor. RED `[High ×4, Calm, …]` against Watch until 6 GiB, then GREEN.
  - A15 (L85): `FLOOR_PROJECTED` removed. RED: one 1.2 GiB drop at 6 GiB free gave Floor for 700 ms; the burst entered Floor at 1,215 MiB; a fall projected under 512 MiB gave Floor. GREEN: High at ≥ 2 GiB free, Floor at the first sample under 1 GiB.
  - The change line reads `video_memory_groups()`; the verifier's probes are tests (Floor's exit boundary, moves up through any level, a 144-point grid against `ram_band` chained alone); docs updated.
  - The writer's checks: suite 516/1, diagnostics 578/1, `VICTORY_PACE=0` 516/1, `VICTORY_RESIDENCY_LIMITED=0` 516/1 (the known one only); clippy clean both ways; rustfmt clean on pace.rs and its lines.
  - For the merge: W1's band mirrors go into `own_pass_band()` and `own_sweep_band()`.
  - Recheck by the verifier, limited to these items: running.
- **L88** 2026-11-28 The user asked, verbatim: "Su questo PC la banda va in High quando il working set supera 8 GB non so se è dovuto al fatto che in questo memeoto sto giocando ad un gioco".
  - Answer, from the code: the working-set clause of `ram_band` reads our own process (`ram_sample()`: `K32GetProcessMemoryInfo(GetCurrentProcess())`), so another program does not move it. It moves the system-wide clauses (free RAM < 2 GiB, commit headroom < 1 GiB), and shares this PC's RAM and card with our builds and tests. Runs need the PC free.
- **L89** 2026-11-28 T17.3 recheck of `1ef737a`: all 7 items pass and B1 is closed.
  - The `VICTORY_PACE` mutant inside `pacing_from` fails 2 tests in a default run; the one in `pacing()`'s closure fails under `VICTORY_PACE=0` (enough: the name is pinned by default). The M6 mutant fails. The not-pacing sweep path equals `c8c0c18`'s (budget None, a failed sample, a good one). The level chains on its own output. The 1.2 GiB step gives High, never Floor. The band-change line reads `video_memory_groups()`. Docs match.
  - Advisory: `moves_up_take_one_sample…` raised after 250 ms in Calm, so a dwell applied to moves up passed it. **Parent's fix:** the raise comes at the very next sample (50 ms). The mutant now fails it (RED observed, then the file restored; `pace::` 17 passed). Folded into the T17.3 commit, now `a55c466`.
- **L90** 2026-11-28 Wave A integrated on `feat/ram-16gb`.
  - T17.3 cherry-picked as `5351295`. `draw.rs` merged by itself, with W1's mirror inside `own_pass_band()`. In `shadow.rs` the parent took `sweep_limits()` and moved W1's mirror into `own_sweep_band()`. In `docs/memory.md` the parent kept T17.3's heap pass row, then the pace row and T17.2's three rows.
  - **Integration** `e776763`: T17.1's line gains `RAM bands: process {band}` (`pace::traced_band()`, which never starts the thread; *unsampled* where not kept) and `GPU heartbeat: last … ms, largest … ms` (`heartbeat_latency_us()`, its `allow(dead_code)` removed; `none` when none runs). RED: both line tests failed on the new parts (fields added, not printed); GREEN after. Docs row updated.
  - **Seam check on `e776763`** (nothing else running):
    - `cargo test --locked -p victory-gpu --features diagnostics --no-fail-fast`: 594 passed, 1 failed (the known one);
    - the default suite: 516 passed, 1 failed (the same);
    - diagnostics with `VICTORY_PACE=0`: 594/1, and with `VICTORY_RESIDENCY_LIMITED=0`: 594/1 (the same);
    - `cargo test --locked -p victory-hle --features diagnostics --no-fail-fast`: 159 passed, 2 ignored, plus the other targets;
    - clippy with and without diagnostics: 0 warnings;
    - rustfmt: pace.rs and heartbeat.rs clean, no hunk on the integration's lines.
  - Worktrees `t17-1`, `t17-2` and `t17-3` removed (branches `wt/t17-*` kept). The writers' and verifiers' scratch removed.
  - **Branch:** 4 commits over `c8c0c18`. T17.1–T17.3 are built and verified; their run is pending (each run waits for the user's go).
- **L91** 2026-11-28 Question asked, verbatim: "L'ondata A (traccia, heartbeat, banda) è integrata. Faccio prima un run della traccia, o parto subito con l'ondata B (freni T17.4, T17.5, T17.6, T17.9, T17.10)? Il dubbio: su 16 GB la banda va in High quando il working set di victory.exe supera ~8 GB (nel run 12 era 11,3 GB al picco), quindi probabilmente resta in High anche in gioco, e i freni previsti per High agirebbero anche lì, non solo nel caricamento." The user chose, verbatim: "Prima il run 14 (Consigliato)". Option text: "Faccio la build diag a e776763 e preparo run14 (copia di run12-wave1.sh); lo lanci tu a PC libero. La traccia mostra quanto dura High, quale produttore cresce di più, se DirectStorage è attivo (T17.7/T17.8) e quando l'heartbeat sale. Poi l'ondata B, ordinata sui dati."
  - **Diag build** `cargo build --locked --profile diag -p victory --features diagnostics` at `e776763` (clean tree): 57.2 s, `target\diag\victory.exe` 15,125,504 bytes, 15:22 local.
  - **Run 14 prepared, not launched:** `run14-wave-a.sh` is `run12-wave1.sh` with its output in `run14-wave-a\` (counters copied; the name was checked free; diff: the header line, the folder and the log name). Same conditions as run 12: Series X, `-LowRam`, debug layer, DRED, typeperf; the trace, the heartbeat and the band are on by default. It waits for the user's go, with the PC free (no game or other heavy program running).
  - The user, verbatim: "ok, procedi pure". The parent checked that no `victory.exe` or `typeperf.exe` was running, that HEAD was `e776763` with a clean tree and no source newer than the diag build, and that 11.1 GB of RAM was free with no game among the largest processes. **Run 14 launched** at 2026-11-28T14:23:42Z, as a process of its own (PowerShell `Start-Process` of Git Bash), so that Claude Code's low-memory stop of its background shells cannot end the run; a monitor watches the log and `end.txt`.
  - **Run 14 result** (details: the report's new "Run 14" section and table row):
    - Reset: `RemoveDevice` read at 14:24:56.58 UTC, 1 min 14.6 s after start (run 12: 1:12.6). The submitting thread had been between submissions for 2,347 ms; three compute pipeline makes had run 3.5–7.2 s. "Kernel memory failure" ×7.
    - A17 figures: least free RAM 6 MB (trace), 18 MB (typeperf); paging peak 268,001 pages/s (typeperf), 418,000 page faults/s of ours (trace); free RAM under 600 MB from ~56 s to the loss (~18 s); the burst never ended (the loss came first).
    - Trace: 268 lines, largest gap 253 ms (T17.1's check passes).
    - **Heartbeat: never slow.** Largest beat 23.3 ms (63 s); 0.3 ms at 74.5 s; no slow line, no "device is gone" line. The copy engine was not stalled before the loss.
    - **Band:** Calm 7.6 s, Watch 9.7 s, High 48.9 s by the projection, then nine High↔Watch changes in 1.4 s (the trend has no exit margin), Floor at 55.3 s to the end (19 s).
    - **Commit:** headroom 11.0 GB at the burst's start, 285 MB at 64 s; then for 10 s the pagefile grows in ~1 GB steps (limit 41,887 → 47,053 MB) just behind the commit, headroom 285–1,529 MB, until the loss.
    - **Producers in the burst:** DirectStorage 746 MB in its first second, 300–470 MB/s to 58 s (5.7 GB in the run); host textures 6.3 GB made, alive 1.1 → 6.1 GB; picked textures 2.3 GB; copies 2.4 GB, alive to 3.3 GB from 59 s; uploads 3.0 GB made, but only ~250 MB alive; early and slow pipelines all made at 35–45 s, none in the burst; host lists 754 → 1,347.
  - **Reading:** wave A changed nothing, as expected. The heartbeat argues against a paging stall of the copy engine; commit at its limit with the pagefile growing behind it, plus kernel memory failures, makes commit exhaustion the leading hypothesis (not proven). By the data: T17.4 has nothing to hold in the burst and T17.7 little to free; T17.5, T17.6, T17.8, T17.9 and T17.10 have active producers; Floor holds for the whole burst. New: the trend needs an exit margin (the High↔Watch flapping). D6 (a fixed, larger pagefile) now tests the leading hypothesis directly.
  - Question asked, verbatim: "Il run 14 indica come ipotesi principale l'esaurimento del commit: negli ultimi 10 s prima del reset il pagefile gestito dal sistema cresce a scatti di ~1 GB appena dietro al commit, e il margine scende fino a 285 MB. Qual è il prossimo passo?" The user chose, verbatim: "Prima D6, pagefile fisso (Consigliato)". Option text: "Imposti tu un pagefile fisso più grande su C: (iniziale = massimo, ad esempio 40.960 MB; servono admin e riavvio), poi rifaccio lo stesso run con la stessa build (run 15). Verifica direttamente l'ipotesi del commit, costa ~10 minuti del tuo tempo, e dice quanto pesano i freni dell'ondata B."
  - Before: `C:\pagefile.sys` system-managed (`AutomaticManagedPagefile` True), 25,600 MB allocated after run 14 (it reached ~30.7 GB in the run: limit 47,053 MB minus RAM).
  - **Run 15 prepared, not launched:** `run15-pagefile.sh` is `run14-wave-a.sh` with its output in `run15-pagefile\` (counters copied; the name was checked free). Same build `e776763`. It waits for the user's pagefile change, the reboot, and the user's go. After it, the user may restore the system-managed pagefile (D6 is data, not a fix).
  - **Resume after the reboot** (this session ends with it): `mem_context`, then the mirror `odd/ram-16gb/tasks`, then this document from L90. Check the pagefile (`Get-CimInstance Win32_PageFileUsage`, `AutomaticManagedPagefile` False), that nothing heavy runs, HEAD `e776763` and the diag build, then launch `run15-pagefile.sh` as a process of its own (as run 14) and read it against run 14 with `trace_table.py` in the runs folder (`python -I trace_table.py <log without ANSI codes> 4 20 <start.txt>`; strip ANSI codes first with `sed -E 's/\x1b\[[0-9;]*m//g'`).
  - What it must show (T17.1–T17.3's Run lines, A17): the reset (time, or none); least free RAM; the paging peak; seconds under 600 MB free; the time to the burst's end; the trace with no gap over 500 ms; which producer grows first and fastest; whether DirectStorage streams during the burst (T17.8); upload bytes alive (T17.7); every band change and how long High and Floor last; whether the heartbeat climbs before the loss, and by how many seconds.
- **L92** 2026-11-28 The user, verbatim: "riprendi t17, avvia il run 15".
  - Checks before the launch: `AutomaticManagedPagefile` False; `C:\pagefile.sys` fixed at 40,960 MB (initial = maximum, allocated 40,960, in use 0); last boot 15:36 local; no `victory.exe` or `typeperf.exe`; 11.2 GB free, no game among the largest processes; HEAD `e776763`, clean tree, no source newer than the diag build (15:22).
  - **Run 15 launched** at 2026-11-28T14:38:23Z, as run 14 (PowerShell `Start-Process` of Git Bash, a process of its own); a monitor watches the log and `end.txt`.
  - **Run 15 result** (details: the report's "Run 15" section and table row):
    - Reset: `RemoveDevice` read at 14:39:34.71 UTC, 1 min 11.7 s after start (run 14: 1:14.6), `DXGI_ERROR_DEVICE_RESET`, "on a different Device Context". The submitting thread had been preparing a submission of 40 lists for 4,577 ms; four compute pipeline makes had run 5.1–5.5 s. "Kernel memory failure" ×3. No TDR event in the System log.
    - **Commit never ran short:** the limit stayed at 57,247 MB (the pagefile never grew); least headroom 14,560 MB (typeperf), 14,505 MB (trace); at most 42,687 MB committed.
    - A17 figures: least free RAM 10 MB (typeperf), 14 MB (trace); paging peak 249,382 pages/s (typeperf); free RAM under 600 MB for 11 s (typeperf); the burst never ended (the loss came first).
    - Trace: 269 lines, largest gap 256 ms (T17.1's check passes).
    - **Heartbeat: it stalled this time.** Beats stayed at or under 2.8 ms through the burst (largest at 63.3 s). The last one completed at about 67.2 s; the next never completed: "GPU heartbeat off: the device is gone; the last heartbeat waited 4505 ms". From 67.3 s the trace shows no new bytes from any producer, video memory frozen at 12,181 MB and 1,375 host lists. So the card stopped completing our copies about 4.5 s before the loss was read. In run 14 it did not.
    - **Band:** Calm 4.2 s, Watch 6.2 s, High 45.3 s, then four High↔Watch changes to 47.2 s (no exit margin, as in run 14), Floor 53.0–69.6 s (16.6 s), then High, Watch and High during the stall, while the system trimmed the working set (8.7 → 6.4 GB) and free RAM rose (235 → 2,849 MB).
    - **Producers:** the same burst as run 14, starting at about 44 s: DirectStorage 5,697 MB in the run; host textures 6,221 MB made, alive 1,101 → 6,076 MB; picked 2,150 MB; copies 2,346 MB, alive to 3,124 MB; uploads 3,147 MB made, 257 MB alive; early (1,156) and slow (560) pipelines all made at 31–41 s, before the burst; private bytes 11.7 → 26.7 GB.
  - **Reading:**
    - D6 rules out commit exhaustion as the trigger: 14.5 GB of commit left at the loss, no pagefile growth, and the reset at the same point. The kernel memory failures remain, so they do not come from commit.
    - What every reset shares is physical RAM at its end: free RAM between 10 and ~400 MB for 11–15 s before the loss, with paging peaks near 250,000 pages/s. Physical RAM exhaustion during the burst becomes the leading hypothesis again, as run 5 read it (not proven).
    - The heartbeat stall fits a hang that TDR detects after its 2 s timeout, then recovers. Where the hang is stays unknown ("a different Device Context").
    - For T17: the brakes act on free RAM and the working set (High, Floor), which is what runs out. Wave B stays next, plus an exit margin for the trend. D6 is done; the pagefile setting is the user's to restore.
- **L93** 2026-11-28 Question asked, verbatim: "Il run 15 (pagefile fisso a 40.960 MB) si è resettato a 1:11,7 con 14,5 GB di commit libero: il commit è escluso. Resta la RAM fisica a zero, e l'heartbeat GPU si è bloccato 4,5 s prima del reset. Qual è il prossimo passo per T17?" The user chose, verbatim: "Ondata B ora (Consigliato)". Option text: "Freni T17.5 (texture per indice), T17.6 (zero copie nuove in Floor), T17.8 (ammissione DirectStorage), T17.9 (meno liste in volo), T17.10 (stallo limitato prima delle copie al draw), più il margine di uscita della banda (High↔Watch oscilla). T17.6 la scrivo io inline, gli altri vanno a writer in parallelo; una suite alla volta. Poi il run 16 con i freni."
  - **Written:** A18 (the trend's exit margin, 2.5 GiB) and T17.11. T17.4 and T17.7 are set aside by the data; T17.8's condition is met.
  - **Routes, wave B:**
    - W5 T17.5, W8 T17.8, W9 T17.9, W10 T17.10: four writers launched together. Writer trigger (a): four independent units of ~110–160 lines across 2–3 files each, disjoint by function. Same-crate units in one tree would break each other's builds, so each writer has its own worktree in `..\victory-wt\` on `wt/t17-<n>` from `e776763`, sharing the main `target\` (`CARGO_TARGET_DIR`; cargo's lock keeps one build at a time on this 16 GB PC). Writers run focused tests only and leave their changes uncommitted; the parent commits each unit in its worktree and cherry-picks it.
    - Inline by the parent in the main tree, on `feat/ram-16gb`: T17.6, then T17.11, each its own commit.
    - **Shared files** (the parent merges at the cherry-pick): `draw.rs` (W5 at the texture pass and `room`'s caller; W10 before the callers of `find`; T17.6 at the heap pass budget), `resource.rs` (W5 at `room`; W10 before `hosted`), `pace.rs` (W8 visibility and a public band for victory-hle; W10 the per-thread budget; T17.11 the trend), `docs/memory.md` (every unit).
    - **Verification:** each unit names item 4 or 6, so each gets one independent verifier after its own checks (T17.6 and T17.11 share one). Then one seam check by the parent, alone. Then the diag build and run 16, which waits for the user's go.
    - Receipt-driven development stays off (L77): no native review.
- **L94** 2026-11-28 Wave B launched: W5, W8, W9 and W10 in `wt/t17-5`, `wt/t17-8`, `wt/t17-9`, `wt/t17-10` (all from `e776763`). RDD read: off (decided by global).
  - **T17.11** committed as `9deee34` (pace.rs +56/−3, docs +4/−2): a `TREND_EXIT` of 2.5 GiB holds High by the trend once the band is High or Floor. RED: `high_by_the_trend_holds_while_the_projection_is_under_2_5_gib` failed at the base (the band went to Watch); GREEN after, `pace::` 20 passed. The boundary test (`…moves_down_at_2_5_gib_projected`) and the entry pin (`watch_with_2_2_gib_projected_stays_watch`) passed at the base; mutants killed them (TREND_EXIT 1 MiB higher; the mark in every band, which also failed `free_ram_under_1_gib_enters_floor`). Clippy 0 with and without diagnostics; rustfmt clean; `git diff --check` clean.
  - **T17.6** committed as `4f178c5` (draw.rs +76/−10 with tests, docs +4/−1): `paced_pass_budget` gives 0 where the band chose the budget and `pace::brake("VICTORY_PACE_HEAP_PASS")` is Floor. RED: `the_floor_band_gives_the_heap_pass_no_new_copies` failed (left `Some(33554432)`, right `Some(0)`); GREEN after, `heap_pass_budget_tests` 8 passed with and without diagnostics. The pin `out_of_floor_the_heap_pass_budget_is_unchanged` asserts the brake is not asked where `VICTORY_HEAP_PASS_MB` is set or RAM is not limited. The wiring line to `pace::brake` has no test of its own (it reads the live band). Clippy 0 both ways; rustfmt 117 diffs in draw.rs as at the base; `git diff --check` clean.
  - One independent verifier for T17.6 and T17.11 (item 6) launched, in scratch copies outside the workspace.
- **L95** 2026-11-28 W9 returned `done`: **T17.9** committed by the parent as `8e7a6c7` on `wt/t17-9` (host.rs +195/−10, of them ~110 of tests; docs +16).
  - `late_pace()` reads `pace::brake("VICTORY_PACE_SUBMIT")` once per submission: `late_most_for(band, set)` (a set `VICTORY_LATE_WAIT_LISTS` wins; Floor 16, High 64, else 256) and `late_wait_within(band)` (250 ms in High and Floor). `wait_until` adds an optional deadline to the same condvar wait; only the relay's "until fewer" wait takes it.
  - RED in two stages (writer): `high_and_floor_hold_fewer_lists_in_the_air` (left 256, right 64), `in_high_and_floor_a_wait_gives_up_at_250_ms` (None vs 250 ms; then met after 5.0 s), `a_set_number_of_lists_wins_over_the_band` (left 64, right 200); GREEN 6 passed; three pins passed at every stage. Writer's checks: 15 passed with and without diagnostics; clippy 0 both ways; rustfmt no hunk in its ranges; `git diff --check` clean. Parent's spot check: `late_most_tests` 6 passed.
  - **Writer's choices, accepted by the parent as readings of the spec:** the 250 ms limit follows the band even when `VICTORY_LATE_WAIT_LISTS` is set (the set value wins over the count, the spec's "wins"); the limit applies only to the relay's second stage, the default path (`VICTORY_RELAY=1` or no relay keep the full wait at the most); no counter for waits that gave up. Both documented in `docs/memory.md`. `pace.rs` keeps `allow(dead_code)` on `brake`: removed at integration.
  - Independent verifier for T17.9 (item 4) launched.
- **L96** 2026-11-28 W8 returned `done`: **T17.8** committed by the parent as `f45c67e` on `wt/t17-8` (dstorage.rs +385/−25, of them ~223 of tests; lib.rs +8; pace.rs ±3, visibility only; docs +15).
  - `Lanes::start(band)` asks a pure `admits(band, title, (staged, held), request)`: with no brake, Calm or Watch, today's rule; in High and Floor each request counts by `held_bytes` (its staging bytes, or its length when it has none) against `staging_cap` (`min(title, 8 MiB)` in High, 0 in Floor: one request at a time). A new `Lanes::held` counter, added in `start` and taken off in `finish` with the same function. The worker's wait moved into `next()`; `idle_wait` gives a 20 ms timed wait only in High or Floor while a request is held back. victory-gpu exports `PaceBand` and `pace_brake` (`#[cfg(windows)]`); `pace.rs` changes visibility only and drops `brake`'s and `brake_on`'s `allow(dead_code)`.
  - RED against band-blind stubs (writer): `in_high_a_second_16_mib_request_waits_while_8_mib_are_staged`, `in_high_a_request_with_no_staging_counts_by_its_length`, `in_floor_any_second_request_waits`, `a_worker_held_back_in_high_or_floor_looks_again_after_20_ms`, `a_request_held_by_the_band_starts_when_the_band_eases`; five pins passed against the stubs. Writer's checks: hle `modules::dstorage::tests` 32 passed (1 ignored) with and without diagnostics; `pace::` 17 passed; clippy 0 on hle and gpu, both ways; rustfmt 47 hunks in dstorage.rs, all base code (the base has 48); `git diff --check` clean. Parent's spot check: 32 passed.
  - **Readings accepted by the parent** (the spec leaves them open): High's cap is `min(title, 8 MiB)`, since a brake is never looser than the title's value (`in_high_a_smaller_title_buffer_stays`); a request's length is `max(destination, source)`, the size `start` already uses for its round robin; the `staging_waits` debug figure now also counts the 20 ms retries.
  - Writer's scratch (4 files in the session scratchpad) removed by the parent. Independent verifier for T17.8 (item 4) launched.
- **L97** 2026-11-28 W5 returned `done`: **T17.5** committed by the parent as `d67d5c4` on `wt/t17-5` (draw.rs +23/−7, residency.rs +102, resource.rs +38; ~85 lines of tests; docs +13).
  - `residency::texture_brake()` is the only reader of `pace::brake("VICTORY_PACE_TEXTURES")`. A pure `prefetch_limit_for(band, …)`: today's `prefetch_limit` with no brake, Calm or Watch; `min(limit, 32 MiB)` in High; 0 in Floor. A pure `resource::picked_room(card, band, bake)`, applied only at `room`'s caller in `heap_textures` (so `room`, `room_lately` and `OnDemand::uploaded`, the paths of textures a draw binds, are unchanged); the band is read again at the 32 MiB re-ask. The card's own diagnostics take the card's answer; a Floor hold logs its own once-line.
  - RED against stubs (writer): `prefetch_in_the_high_band_is_at_most_32_mib_a_frame` (left 402653184, right 33554432), `prefetch_in_the_floor_band_is_nothing`, `the_floor_band_refuses_new_textures_picked_by_index`, `the_texture_brake_follows_its_switch`; pins passed on the stubs. Writer's checks: 16 passed with and without diagnostics; 14 with `VICTORY_PACE_TEXTURES=0` and with `VICTORY_PACE=0`; clippy 0 both ways; rustfmt hunk counts equal the base (7, 45, 117); `git diff --check` clean. Parent's spot check: 16 passed.
  - **Readings accepted by the parent:** High is today's limit capped at 32 MiB (a lower limit, such as critical commit's 16 MiB, stays lower); a draw of the title's bake is exempt from the Floor refusal (a bake reads its textures once for the run, so a held slot would never show); a set `VICTORY_TEXTURE_STAGE_MB` skips the band's budget, as it skips today's caps, but not the Floor refusal. "Textures a draw binds are never held" holds by construction (no unit test: the band cannot be forced to Floor from outside `pace.rs`). A16's 32 MiB is per frame; frames can be ~2 s apart while loading, so the run shows the rate.
  - Independent verifier for T17.5 (item 6) launched.
- **L98** 2026-11-28 W10 returned `partial` (every check passes; the stall's place needed the parent's decision): **T17.10** committed by the parent as `9040aad` on `wt/t17-10` (pace.rs +276/−2, draw.rs +46, resource.rs +51; docs +16).
  - **The place moved:** a stall just before a make cannot hold no lock of ours. `HostHeap::mirror` holds a descriptor slot lock shared by the recording threads around `make` → `host_copy` → `hosted`, `hosted` takes the texture's own lock, and `lookup`/`loose` take the shadow write locks. So `floor_stall()` is the first statement of `State::draw`, `draw_indexed`, `dispatch`, `dispatch_mesh` and `execute_indirect`, where the only lock of ours is the title list's own `List::state` (`with_state`); its other takers (`tables_done`, `detach`, `detach_parts`) run on the submitting thread for closed, submitted lists only. In Floor it fires when the thread's production mark (`shadow::made_here()` plus a new per-thread `resource::hosted_here()`) changed since its last draw in Floor; so it comes one draw after the first new copy, and may fire once at the start of a Floor episode.
  - Bounds: a pure `floor_wait(band, spent)` (`min(20, 500 − spent)` in Floor, else 0); a per-thread `FloorBudget` reset each fixed second of `now_ms`; steps of at most 5 ms, the band read again between steps. No lock, no wait but `sleep`.
  - RED against stubs (writer; 8 failed of 26): `floor_wait_is_zero_outside_floor` (left 1000, right 0), `floor_wait_is_at_most_20_ms_a_call`, `floor_wait_is_zero_once_500_ms_are_spent_in_the_second`, `the_floor_stall_sleeps_in_steps_of_5_ms_while_floor_holds` (left (0, []), right (20, [5, 5, 5, 5])), `a_thread_stalls_at_most_500_ms_a_second`, `the_floor_stalls_only_a_thread_that_made_something_new`, `draw::tests::each_draw_and_dispatch_asks_the_floor_once`, `resource::tests::a_host_texture_made_counts_one_for_its_thread`; the pin `outside_floor_a_draw_goes_on_with_no_clock_and_no_sleep` passed at both. Writer's checks: 26 passed with and without diagnostics; clippy 0 both ways; rustfmt clean on its lines; `git diff --check` clean. Parent's spot check: 26 passed.
  - **Parent's decisions** on the writer's open questions: the draw-start stall triggered by the production mark is accepted (the spec's own "no lock of ours held" forces it); dispatches stay in (they make copies at bind too); the one info line at the first stall stays (for run 16); the 500 ms cap uses fixed seconds (up to 1 s can straddle a boundary, still bounded). In diagnostics builds `copystat::recorded` time includes stall time.
  - Independent verifier for T17.10 (item 4) launched.
- **L99** 2026-11-28 Verifier results, first two.
  - **T17.6 and T17.11: pass**, no blocker. RED of T17.11 reproduced at the base; all four mutants killed; a differential fuzz of `pace_band` against the base (4,000 walks, 588,145 steps) diverged only where the band was High or Floor with a projection in [2, 2.5) GiB; T17.6's differential over 8 `VICTORY_HEAP_PASS_MB` values, limited or not and every band, and a multi-pass probe (held slots first at the next pass) pass. Advisories: the heap pass row in `docs/memory.md` still gave Floor High's budget; a `TREND_EXIT` of 2 GiB + 160 MiB survived the tests; T17.6's wiring to `pace::brake` had no test (T17.3's B1 was of that kind). Note, intended by A18's letter: High entered by the level is also held until 2.5 GiB of free RAM.
    - **Parent's fix** `a218960` on `feat/ram-16gb`: the hold test uses 2,559 MiB (with the 2,560 MiB move-down test it pins `TREND_EXIT` exactly); `HEAP_PASS_FLOOR_SWITCH` and `heap_pass_floor` carry T17.6's wiring, pinned by `the_heap_pass_floor_brake_reads_its_switch_and_acts_on_floor_alone`; the docs row fixed. 29 passed; the 160 MiB mutant and a `== Some(High)` mutant both fail; clippy 0 both ways; rustfmt clean on pace.rs, 117 hunks in draw.rs as at the base.
  - **T17.9: no blocker**, item 4 safety passes (same condvar and mutex, deadline computed once, no lost wake-up, no new lock, send and landing order kept). Advisories: A1, after a 250 ms give-up nothing caps lists in the air in High and Floor, so they can pass 256 when landings are slow, looser than Calm and without the run-45 guard on descriptor slots; A2, with `VICTORY_LATE_WAIT_LISTS` set the limit still applies, unlike T17.6's "a set value wins"; A3, the switch name has no test (a wiring mutant survived); A4, on paths that are not the default, Floor's 16 makes full settles frequent (documented); A5, a set value that is not a number now counts as unset (out of domain); A6, rustfmt hunks on new lines (the writer's "none" did not reproduce); A7, no way to see a give-up in a run.
    - **Parent's decision:** a brake is never looser than the base (as T17.8's `min`), so the 250 ms limit applies only between the band's count and the old cap (the set value, else 256); at or above it the wait is today's. That settles A2: with a set value there is no bounded zone. Correction batch to W9: the cap (A1, A2), a pinned switch constant (A3), a once-a-second line when a wait gives up (A7), the rustfmt hunks on new lines (A6). A4 and A5 stay documented.
- **L100** 2026-11-28 W9's correction batch committed by the parent as `0c476df` on `wt/t17-9` (host.rs +190/−38, docs +20/−13).
  - A pure `late_wait_for(band, set, flying)`: the old cap is the set value, else 256; at or above it the wait is the base's, with no limit; between the band's count and the cap, the band's limit (250 ms in High and Floor); with a set value the count is the cap, so the wait is today's in every band. `PACE_SUBMIT_SWITCH` pinned by `the_submission_brake_reads_its_switch`. A give-up logs "memory, pace: a submission stopped waiting for fewer lists in the air after 250 ms" at most once a second (lists, most, band), documented in What to read.
  - RED against a stub copying `8e7a6c7`: `in_high_and_floor_the_cap_of_before_still_holds_with_no_limit` (left `Some((64, Some(250ms)))`, right `Some((256, None))`), `a_set_number_of_lists_keeps_the_wait_of_before` (left `Some((128, Some(250ms)))`, right `Some((128, None))`); GREEN `late_most_tests` 10 passed. Writer's checks: 19 passed with and without diagnostics; clippy 0 both ways; rustfmt 323 → 316 hunks on host.rs (base 317), none on its lines; `git diff --check` clean. The writer corrected its first report's rustfmt claim (an empty grep). Parent's spot check: 19 passed.
  - Recheck by V-t17-9, limited to A1, A2, A3, A6, A7 and item 4: running. Writer's scratch removed by the parent.
- **L101** 2026-11-28 **T17.5 verifier: no blocker**, every item passes. RED reproduced at the base (4 rule tests failed with band-blind stubs; the pins passed). Held slots refused in Floor go through the same `texture_slot_held` path as on a full card and come back once the card has room and the band is not Floor; `HEAP_TEXTURES_FULL` only feeds the memory line. With no brake every expression equals the base's; touched modules 35 passed (1 ignored) both ways; clippy 0.
  - Advisories: (1) a budget of 0 ends the walk before its first slot, so in Floor the pass also stops letting go of host copies of streamed-out textures and its re-check looks, as when any frame's budget is spent; (2) the band is read once per pass for the budget, so a move to High mid-pass keeps the pass-start budget (up to 128 MiB, 384 with catch-up) until the next pass, and the Floor once-line is logged only at a pass's start; (3) a bake keeps its own large budget in Floor (up to 2 GiB per bake budget, 1,500 ms per frame); (4) the docs group `VICTORY_TEXTURE_STAGE_MB` with the exemptions without saying the Floor refusal still applies. Surviving mutants: the re-ask without the brake, and the pass start without the brake (only `unused variable` would flag the pair); nothing runs `heap_textures` (it needs a live heap and video memory, and the band cannot be forced from outside `pace.rs`).
  - **Parent's decisions:** (1) accepted as the reading of A16's 0; (2) fixed: one correction batch to W5, which re-caps the budget by the band read at each 32 MiB re-ask (a pure helper, tested), logs the Floor line there too, (4) fixes the docs and pins the switch name as a constant; (3) stays as accepted in L97, and run 16 checks whether a bake falls inside a Floor period. The wiring inside `heap_textures` stays without a test of its own (advisory).
- **L102** 2026-11-28 **T17.9 recheck of `0c476df`: pass** on A1, A2, A6, A7 and item 4; no new finding. Lists in the air never pass the base's bound (the cap plus one submission); both cap mutants fail two tests; with a set value every band waits as the base; the give-up line fires only on a give-up, at most once a second, and takes `line` under `submitted` as `send_late` already does; rustfmt 323 → 316 hunks on host.rs, none on changed lines (checked by mapping rustfmt's lines against `git diff -U0`). A3 partial: a misspelled switch fails a test, but a `late_pace` that ignores the switch (M4) passes the tests and is caught only by clippy's dead-constant warning, which the 0-warning gate of the seam check enforces. A4 and A5 stand as documented. Verifier's scratch removed by the parent.
- **L103** 2026-11-28 **T17.10 verifier: no blocker**; S10, A15, A16, item 4, old behaviour, docs and clippy pass. A real-clock probe (60 draws in Floor): worst draw 21,113 µs, 500 ms per fixed second, then 0. Every taker of `List::state` checked: `with_state` and the cut and replay paths on the recording thread; `tables_done`, `detach`, `detach_parts` on the submitting thread for submitted lists; diagnostics read only moved-out state; nothing of ours is held while the stall sleeps. RED reproduced (7 of 26 failed at the base with inert stubs); mutants M1–M6 killed.
  - Surviving mutants, all in `floor_stall`'s production wiring: M7 the mark drops `hosted_here`, M8 the mark is constant 0 (the brake never fires), M9 the re-read becomes `|| Some(Floor)`, M10 the sleep in microseconds, M12 another switch name. Advisories: (1) that wiring is unpinned; (2) fixed seconds let a thread be held ~1 s across a boundary; (3) the trigger's scope (the draw after the one that made; host textures made outside draws arm it; copy-only lists never stall; copies in CPU-mapped card memory do not arm it); (4) stall time lands in `copystat::recorded`; (5) where pacing, every draw (45–60k a frame) runs `brake()` with string compares over up to 5 switch slots, even in Calm; (6) under `VICTORY_THIN=1` the stall runs on our translation threads; (7) `brake` keeps a stale `allow(dead_code)` here.
  - **Parent's decisions:** (5) and (1) fixed before the run, one correction batch to W10: outside Floor the per-draw cost is `pacing()` plus one atomic band load, with no switch read (pinned), and `floor_stall` becomes a thin call of a tested seam that pins the switch, the production mark, the re-read and the sleep's unit; (2) and (6) go into the docs; (3) and (4) stay as accepted readings (L98); (7) at integration.
- **L104** 2026-11-28 W5's correction batch committed by the parent as `93f9675` on `wt/t17-5` (draw.rs +25/−13, residency.rs +57/−4, docs +8/−4).
  - A pure `prefetch_limit_again(band, budget, capped)` caps the remaining budget by the band read at each 32 MiB re-ask, never raising it, through a `band_cap` shared with `prefetch_limit_for`; a bake or a set `VICTORY_TEXTURE_STAGE_MB` is not capped. The re-ask gate is now `since_asked >= 32 MiB` with room re-asked inside only while room is true (writer's reading: no change with no band; a full card still sees the band rise). The Floor once-line is one closure called from the pass start and the re-ask. `PACE_TEXTURES_SWITCH` pinned. Docs: a set `VICTORY_TEXTURE_STAGE_MB` keeps the Floor refusal; the band is read at each re-ask for both.
  - RED: `a_pass_that_finds_a_higher_band_at_a_reask_takes_its_budget` (left 402653184, right 33554432) against a stub of `d67d5c4`'s behaviour; the switch pin failed to compile before its constant. Writer's checks: 18 passed with and without diagnostics; 3 with `VICTORY_PACE_TEXTURES=0`; clippy 0 both ways (after a touch); rustfmt 117 and 7 hunks as at `d67d5c4`, none on changed lines (by rustfmt's own line numbers); `git diff --check` clean. Parent's spot check: 18 passed.
  - Recheck by V-t17-5, limited to advisories 2 and 4, the switch, the once-line and the changed gate: running. Writer's scratch removed by the parent.
- **L105** 2026-11-28 **T17.8 verifier: no blocker**; S10, A15, A16, item 4, the export, docs and clippy pass. RED reproduced (5 failed at the base with band-blind stand-ins; the spec's pins passed). Mutants M1–M10 killed (M9, `start` adding no `held`, panicked on underflow and hung a real-scheduler test; the verifier killed that test process). A wiring probe: no env gives None, then Calm; each of `VICTORY_PACE_DSTORAGE=0`, `VICTORY_PACE=0`, `VICTORY_RESIDENCY_LIMITED=0` gives None. Surviving: M11 `paced()` returns None, M12 a misspelled switch, M15 `next` always polling in High or Floor.
  - Advisories: (1) a set `VICTORY_DSTORAGE_STAGING_MB` is overridden in High and Floor, documented nowhere; (2) a stale `starved` makes idle workers poll every 20 ms until the next finish (bounded by one request's run); (3) the wiring is untested; (4) the first `pace_brake` call runs under the `lanes` lock, once per process; (5) real-scheduler tests now run with the live band (they pass in every band); (6) the docs do not spell out max(destination, source) nor the `staging_waits` change; (7) "admitted when nothing is staged" is read as "nothing running" in High and Floor.
  - **Parent's decisions:** (1) a set value wins, as in T17.5, T17.6 and T17.9, so the brake changes nothing when `VICTORY_DSTORAGE_STAGING_MB` is set; (3) the switch name pinned as a constant (M11 stays, as other brakes' wiring); (6) docs; one correction batch to W8. (2), (4), (5) and (7) accepted.
- **L106** 2026-11-28 W8's correction batch committed by the parent as `9203c96` on `wt/t17-8` (dstorage.rs +80/−9, docs +13/−6).
  - `staging_floor_mb()` reads `VICTORY_DSTORAGE_STAGING_MB` once (trim, u64; unset or not a number is None) and is shared with `set_staging_buffer_size` (same value as before). A pure `paced_for(staging_set, band)` gives None when the value is set, without asking the band, so admission and the worker wait are today's in every band. `PACE_SWITCH` (already a constant) now pinned by a test. Docs: a request's length is the larger of what it reads and writes; `staging_waits` also counts the 20 ms looks; a set value (0 included) turns the brake off.
  - RED: `a_set_staging_value_turns_the_brake_off` ("High: 8 + 16 MiB fit in 32") against a band-passing stub; the pin `an_unset_staging_value_keeps_the_brake` passed on the stub. Writer's checks: 35 passed (1 ignored) with and without diagnostics; clippy 0 both ways; rustfmt 47 → 46 hunks (a base hunk rewritten), none on changed lines; `git diff --check` clean. **Reading accepted:** 0 counts as set, as `VICTORY_HEAP_PASS_MB=0` wins in T17.6. Parent's spot check: 35 passed.
  - Recheck by V-t17-8, limited to advisories 1, 3 and 6: running. Writer's scratch removed by the parent.
- **L107** 2026-11-28 **T17.5 recheck of `93f9675`: pass** on every item; no blocker, no new finding outside them. The re-ask caps and never raises; a bake or a set `VICTORY_TEXTURE_STAGE_MB` is kept; with no band the pass equals `d67d5c4`'s and the base's, the changed gate included (a full card: room stays false, budget unchanged). The Floor line is one `Once`, logged once from either place. Docs accurate. rustfmt 117 and 7 hunks at `93f9675`, `d67d5c4` and `e776763`, none on changed lines (mapped against `git diff -U0`). 44 passed (1 ignored) both ways; clippy 0.
  - Surviving, as before (wiring inside `heap_textures`, which no test runs): the re-ask's call line removed (only "does not need to be mutable" warns) and the call site passing `capped = true`. An ignored switch is caught only by clippy's dead-constant warning.
  - **New advisory, a correction to the verifier's first report:** under `VICTORY_PACE_TEXTURES=0`, `the_texture_brake_follows_its_switch` catches an ignored switch only when other tests started the sampler first; run alone, its first `texture_brake()` gets None before any sample. Already so at `d67d5c4`, in the test only. **Parent:** fixed at integration, by waiting for a sampled band before asserting None. Verifier's scratch removed by the parent.
- **L108** 2026-11-28 **T17.8 recheck of `9203c96`: pass** on items 1–5; no blocker. A probe of `paced()` by `VICTORY_DSTORAGE_STAGING_MB`: unset, `abc` and `-1` give the band; `0` and ` 256 ` give None (the brake off). Mutant MA (`paced_for` ignores the set value) killed; MB (`paced()` passes false), M11 and M12b (a literal typo inside `paced()`) survive: no test goes through `paced()` (wiring, as other brakes). MC and MD (the floor's reader) survive at the base too. rustfmt 46 hunks, none near changed lines. 35 passed both ways; clippy 0; item 4 unchanged. Verifier's scratch removed by the parent.
- **L109** 2026-11-28 Integration on `feat/ram-16gb`, so far:
  - T17.9: `be83369` (from `8e7a6c7`) and `b4ad274` (from `0c476df`), clean.
  - T17.5: `b490edb` (from `d67d5c4`, a conflict in `docs/memory.md` only: both paragraphs and both table rows kept, T17.9's first) and `05a3651` (from `93f9675`, clean); `draw.rs` merged with T17.6 by itself. **Parent's test fix** `0553e75`: under `VICTORY_PACE_TEXTURES=0`, `the_texture_brake_follows_its_switch` now waits for a sampled band (`pace::shared_band()`) before asserting None; alone and with the switch at 0 it passes, and a brake that ignores its switch now fails it when run alone (RED observed with that mutant, then the file restored). rustfmt 7 hunks on residency.rs as at the base; clippy 0.
  - T17.8: `e158162` (from `f45c67e`, the same kind of docs conflict, both kept) and `93ba92b` (from `9203c96`, clean).
  - Focused tests of every integrated unit together: victory-gpu 65 passed; victory-hle `modules::dstorage::tests` 35 passed (1 ignored).
  - W10's correction for T17.10 committed by the parent as `b5b79a9` on `wt/t17-10` (pace.rs +150/−23, draw.rs +52/−3, docs +7/−1): `floor_band()` reads `pacing()` and the band atomic; a seam `floor_stall_from` asks the switch only in Floor, then runs the stall with a `Duration::from_millis` sleeper; `production_mark()` in draw.rs; RED `outside_floor_a_draw_does_not_read_the_switch` ("switch read"); M7–M12 now killed. Writer's checks: 30 passed both ways; clippy 0; rustfmt counts as at `9040aad`, none on changed lines (with a positive control). Parent's spot check: 30 passed. Recheck by V-t17-10 running; its integration follows.
- **L110** 2026-11-28 **T17.10 recheck of `b5b79a9`: pass** on every item; no blocker. Outside Floor a draw reads `pacing()` and one atomic band, no switch compare, thread-local, clock or sleep; `floor_band`'s `start()` is equivalent to `sampled()`'s (only the sampler writes the band); M7–M12b now killed; docs accurate; item 4 unchanged (the five sites and `list.rs` untouched); rustfmt counts as at `9040aad`, none on changed lines; 30 passed by default, with diagnostics and with `VICTORY_PACE=0`; clippy 0. **New finding:** six wiring survivors (N1 `|_| true` for the switch, N2 `|| None` for the band, N3 `|| 0` for the mark, N4 `floor_band` without its `pacing()` gate, N6 the budget wrapper not keeping the budget, N7 a sleep that does not wait). Correct as written; N4 and N6 guard more than the brake ("elsewhere unchanged" and item 4's per-second bound).
  - **Parent's pins** `c810935`: `floor_band_for(pacing, load, start)` and `on_thread_budget`, pinned by `the_floor_band_is_kept_only_where_pacing` and `the_floor_budget_lasts_from_draw_to_draw_on_its_thread` (on threads of their own). N4 and N6 applied together: both tests fail; restored. `pace::` 32 passed; clippy 0 both ways; rustfmt clean. N1–N3 and N7 stay argument lines (advisory).
  - **Integrated:** T17.10 `889f126` (from `9040aad`, docs conflicts kept both) and `1b8efb5` (from `b5b79a9`, clean). The verifier's scratch removed by the parent.
  - **Seam check on `c810935`** (nothing else running):
    - `cargo test --locked -p victory-gpu --features diagnostics --no-fail-fast`: 633 passed, 1 failed (the known one, L9), 36 ignored;
    - the default suite: 555 passed, 1 failed (the same);
    - diagnostics with `VICTORY_PACE=0`: 633/1, and with `VICTORY_RESIDENCY_LIMITED=0`: 633/1 (the same);
    - `cargo test --locked -p victory-hle --features diagnostics --no-fail-fast`: 172 passed, 2 ignored, plus the other targets;
    - clippy on victory-gpu and victory-hle, with and without diagnostics: 0 warnings;
    - `git diff --check e776763..HEAD` clean; rustfmt hunks against `e776763`: pace.rs 0/0, draw.rs 117/117, residency.rs 7/7, resource.rs 45/45, dstorage.rs 48/46, host.rs 317/316 and lib.rs 10/10 (by stdin, since a path check follows `mod` declarations).
  - **Branch:** 15 commits over `e776763` (wave B: T17.11, T17.6, T17.9, T17.5, T17.8, T17.10, each with its verifier's corrections). Worktrees `t17-5`, `t17-8`, `t17-9`, `t17-10` still there (branches `wt/t17-*` kept).
  - **Diag build** `cargo build --locked --profile diag -p victory --features diagnostics` at `c810935` (clean tree): 57.3 s, `target\diag\victory.exe` 15,122,432 bytes, 17:32 local.
  - **Run 16 prepared, not launched:** `run16-wave-b.sh` is `run15-pagefile.sh` with its output in `run16-wave-b\` (counters copied; the name was checked free; diff: the header line, the folder and the log name). The pagefile is still the user's fixed 40,960 MB, so run 16 against run 15 changes only the brakes. It waits for the user's go, with the PC free.
  - What run 16 must show (T17.5–T17.11's Run lines, A17): the reset (time, or none) and, if none, whether play is reached; least free RAM; the paging peak; seconds under 600 MB free; the time to the burst's end; every band change, with no High↔Watch flapping (T17.11); the heap pass's `budget_mb=0` lines in Floor (T17.6); the Floor line of textures picked by index and host texture bytes per second (T17.5); DirectStorage bytes per second in High and Floor (T17.8); the give-up lines and lists in the air (T17.9); the floor stall line, and frame time while loading (T17.10); whether a bake falls inside a Floor period (L101); the heartbeat.
- **L111** 2026-11-28 Question asked, verbatim: "L'ondata B (freni T17.5, T17.6, T17.8, T17.9, T17.10 e margine T17.11) è integrata a c810935, con build diag pronta. Lancio il run 16 adesso? Il pagefile è ancora fisso a 40.960 MB, quindi rispetto al run 15 cambiano solo i freni. Serve il PC libero, senza giochi o altri programmi pesanti aperti." The user chose, verbatim: "Lancia il run 16 ora (Consigliato)".
  - Checks: HEAD `c810935`, clean tree, no source newer than the diag build; 11.3 GB free; pagefile fixed at 40,960 MB; no `victory.exe`, `typeperf.exe`, cargo or rustc running; no game among the largest processes.
  - **Run 16 launched** at 2026-11-28T16:47:15Z, as runs 14 and 15 (a process of its own); a monitor watches the band, the brakes' lines, errors and `end.txt`.
  - **Run 16 result** (details: the report's "Run 16" section and table row):
    - Reset: `RemoveDevice` read at 16:48:53.27 UTC, 1 min 38.0 s after start (run 15: 1:11.7), "on a different Device Context". The submitting thread had been preparing a submission of 23 lists for 2,433 ms; no pipeline make running. The heartbeat's last beat waited 2,362 ms (the stall began at about 95.7 s). The burst started later, at about 72 s (run 15: about 44 s): from the band's first High to the loss, 25.4 s (run 15: 26.4 s).
    - A17 figures: least free RAM 3 MB (trace), 133 MB (typeperf); paging peak 209,317 pages/s (typeperf; run 15: 249,382); free RAM under 600 MB for 7 s (typeperf; run 15: 11 s); commit headroom never under 21.4 GB; the burst never ended.
    - **The brakes acted:** Floor 82.6–98 s (15.4 s); T17.10's stall line at Floor's start (20 ms); T17.5's Floor line; T17.6: 4 deferred lines, all `budget_mb=0`; T17.9: 16 lists in the air, about 43–48 ms a frame waiting for them, no give-up line; T17.8: DirectStorage 48–101 MB/s in Floor (300–600 before); T17.11: one High→Watch change at a projection of 2,580 MB, then High (run 14: nine changes). The three bakes ran at 74.4–77.3 s, in High, not Floor.
    - **The burst made much less:** picked textures 997 MB (run 15: 2,150); host textures 4,226 MB (6,221); copies 1,180 MB (2,346); uploads 1,800 MB (3,147); DirectStorage 4,523 MB (5,697); peak private bytes 19.9 GB (26.7); video memory 7.4 GB (12.2); shared 3.5 GB (4.5).
    - **But a wave in Floor:** at 89.6–91.6 s host textures +443 and +873 MB, copies +424 and +460 MB, uploads +513 MB, page faults up to 330,000 in 250 ms, private bytes +5.6 GB in 6 s, free RAM 148–492 MB; host lists 766 → 1,569. These are draw-time host textures (bound by draws, never held by T17.5) and draw-time copies, which T17.10 only slows (at most 500 ms a second per thread). The stall began about 6 s into that wave.
    - Frame time while loading: 33 ms until the burst, 229 ms/frame at about 79 s, 782 ms/frame at about 92 s.
  - **Reading:** the brakes do what they were built to do: the burst makes 20–55 % less, comes later, and spends less time under 600 MB; the High↔Watch flapping is gone. They do not prevent the loss, which still follows near-zero free RAM by a few seconds. What is left is the draw-time path (textures and copies the title's draws need now), which no brake refuses. Physical RAM exhaustion stays the leading hypothesis; the heartbeat stall (2.4 s here, 4.5 s in run 15) fits a GPU waiting on paging that TDR ends after 2 s. D5 (a higher TdrDelay) now tests that directly.
  - Worktrees `t17-5`, `t17-8`, `t17-9` and `t17-10` removed (clean; branches `wt/t17-*` kept). The session scratchpad is empty; every worker's and verifier's scratch was removed by the parent.
  - Next: the user's decision among D5 (a higher TdrDelay, data), a stronger draw-time brake (T17.10's caps), or the Series S profile with the brakes (D1).
- **L112** 2026-11-28 The user's choice after run 16, verbatim: "Proviamo prima la strada numero 3, che è quella che possiamo provare al volo." That is D1 with the brakes: the Series S profile on build `c810935`, no code change.
  - **Run 17** (`run17-series-s-brakes.sh`; its `play-series-s.ps1` is run 13's copy, since `scripts\play.ps1` is unchanged from `c8c0c18` to `c810935`). As run 16 (diag build, debug layer, DRED, `-LowRam`, typeperf), plus `--console series-s`. Unlike run 13, `VICTORY_WINDOWS_BAR_MB` is not set. Started 19:21:54 UTC; output in `run17-series-s-brakes\`. HEAD `c810935`, clean tree; nothing else running.
  - **Result:** `RemoveDevice` at 19:23:32.07 UTC, 1 min 38.0 s after start (run 16: 1 min 38.0 s). The log confirms `Console Xbox Series S`.
    - Band: first High at 69.3 s (run 16: 72.6 s), one 150 ms dip to Watch, Floor from 78.9 s to the end (19.1 s). First High to the loss: 28.7 s (run 16: 25.4 s).
    - Heartbeat: the last beat waited 3,087 ms, so the card stopped at about 95.0 s. The submitting thread was not stuck (preparing 30 lists for 0.5 ms; one submission in the air, its first list a dispatch 8x8x4, compute `0fc1b11eb36efdb2`). In runs 15 and 16 it had been stuck as long as the heartbeat (4.6 s, 2.4 s). A pipeline make had been running for 84 s (since the library miss at 13.8 s); other runs show a make running at the loss too, each a different hash.
    - A17 figures: least free RAM 109 MB (trace), 314 MB (typeperf; run 16: 133); under 600 MB for 5 s (run 16: 7 s); paging peak 161,956 pages/s (run 16: 209,317); commit headroom never under 25.0 GB.
    - Made in the burst, against run 16: picked textures 1,214 MB (997); host textures 3,570 MB (4,226); copies 1,151 MB (1,180); uploads 1,734 MB (1,800); DirectStorage 4,846 MB (4,523); peak private 19.4 GB (19.9); video memory 7.7 GB (7.4); shared 3.7 GB (3.5).
    - The same draw-time wave in Floor (82–86 s: host textures +422, +263, +280 MB; copies +339, +269 MB). After 95 s nothing was made; free RAM climbed from 268 to 1,335 MB and page faults fell to about 700 in 250 ms, and the card did not come back.
  - **Reading:** with the brakes on, Series S changes almost nothing (0.5 GB less private at the peak; same wave; the loss at the same time to the tenth of a second). The loss lines up with how far loading has got more than with how low free RAM goes, and the card stayed hung about 2.5 s while RAM recovered. That weakens a plain CPU paging stall as the whole story; it leaves a stall in the card's own memory work (residency, not seen in the process page-fault count) or a real GPU hang at a point of loading. D5 (a higher TdrDelay) tells them apart: a stall survives it, a hang does not. D1 stays a user decision; it does not prevent the loss.
  - Next: the user's decision; recommended D5.
- **L113** 2026-11-28 The user's go for D5, verbatim: "ho attivato quello che mi hai chiesto a 10s ora possiam9 eseguire il run". Checked before the run: `TdrDelay` = `0xa` (10 s) under `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers`, last boot 21:04 local (after run 17), and the log reads it (`victory_gpu::tdr: ... delay=10`). The pagefile is still fixed at 40,960 MB; 10.9 GB free at the start; nothing else running.
  - **Run 18** (`run18-tdr10.sh`, run 16's script with only the folder renamed): build `c810935`, default profile, the wave B brakes, diag build, debug layer, DRED, `-LowRam`, typeperf. Only `TdrDelay` changes from run 16. Started 20:08:56 UTC; output in `run18-tdr10\`. HEAD `c810935`, clean tree.
  - **Result:** `RemoveDevice` at 20:10:28.23 UTC, 1 min 32.2 s after start (run 16: 1 min 38.0 s), `DXGI_ERROR_DEVICE_RESET`, "on a different Device Context".
    - Heartbeat: the last beat waited 2,986 ms, so the card stopped at about 89.2 s. Runs 15–17 with the 2 s default: 4.5, 2.4 and 3.1 s.
    - Our main queue was still finishing work until about 89 s: the frame account at 88.4 s reset its lists, and the sweep let go of staging buffers no list held 3.2 s before the loss. So no engine had been stuck for 10 s.
    - The submitting thread was not stuck (preparing 2 lists for 0.8 ms; one submission in the air; submissions started 5,476, finished 5,475). The same pipeline make as in run 17 was running: `cf9885034b6cec5d…` (compute `39f0e9aeb156a61c`), for 85.9 s, since its library miss at 6.4 s (run 17: 84.3 s). Run 16 had no make running at the loss.
    - Band: a first High at 55.7 s for 200 ms, High again from 67.1 s, Floor at 70.8 s and from 74.7 s to 90.9 s. From the second High to the loss: 25.1 s (run 16: 25.4 s).
    - A17 figures: least free RAM 10 MB (trace), 15 MB (typeperf; run 16: 133); under 600 MB for 11 s (run 16: 7 s); paging peak 214,623 pages/s (run 16: 209,317); commit headroom never under 16.1 GB.
    - Made in the burst, against run 16: picked textures 1,668 MB (997); host textures 5,596 MB (4,226); copies 1,585 MB (1,180); uploads 2,528 MB (1,800); DirectStorage 5,135 MB (4,523); peak private 24.7 GB (19.9); video memory 10.2 GB (7.4); shared 3.9 GB (3.5). Same build and settings as run 16, yet this burst started about 7 s earlier (about 65 s against 72 s) and made more; the logs do not say why.
    - After about 89.4 s nothing was made; free RAM climbed from 408 to 2,094 MB (trace) and the card did not come back.
    - The System event log has no display event for the window (no 4101), as before; `C:\Windows\LiveKernelReports` still needs admin.
  - **Reading:** the reset did not wait for `TdrDelay`. The card stopped about 3 s before the loss, the same gap as with the 2 s default, and no engine had been stuck for 10 s. By D5's own reading ("if it comes at the same time, the cause is something else"), this is not a stall on paging that more time would let finish. It points to a reset the driver makes on its own, for a hang or a fault it detects at a point of loading. That fits the "different Device Context" text in every run and the missing 4101 event, but it is not proven: the kernel's own report (`LiveKernelReports`, admin) would say. D5 is done; per D5, the user restores `TdrDelay` (admin and reboot).
  - Next: the user's decision; recommended reading `LiveKernelReports` for 21:10 local (admin, no code).
- **L114** 2026-11-28 The user's go to read the kernel reports: "si". The user ran `copy-kernel-reports.ps1` (runs folder) in an elevated PowerShell: "Copied 10 files to ...\kernel-reports". It copied `C:\Windows\LiveKernelReports` and the kernel WER reports since 2026-11-27, plus a full listing (read-only on the sources).
  - **No run left a kernel dump.** Since 2026-11-27 the dumps are: 0x141 (`VIDEO_ENGINE_TIMEOUT_DETECTED`, a real TDR) at 2026-11-27 10:36:01 UTC and 2026-11-28 12:51:48 UTC; 0x1B0 at 10:46:00; 0x1A8 and 0x1B8 together at 10:55:55 (2026-11-27). None falls in a run: runs 1–4 were at 08:29–09:02 UTC, run 5 at 11:28, runs 14–18 at 14:23–20:10 UTC on 2026-11-28. Runs 1–4 came more than three weeks after the previous 0x141 dump (2026-11-01), and run 18 came on a fresh boot, so dump throttling does not explain the gap. Header read: `PAGEDU64`, bug check code at 0x38, parameters at 0x40, system time at 0xFA8.
  - **"Kernel memory failure" is a failed `Map`.** Debug-layer id 834 is `D3D12_MESSAGE_ID_MAP_OUTOFMEMORY_RETURN` (Windows SDK 10.0.26100 `d3d12sdklayers.h:2778`): an `ID3D12Resource::Map` returned `E_OUTOFMEMORY`. Runs 16, 17 and 18 each queue three of them right before the removal message; earlier runs had 4–70 (run 3: stored in the 3.7 s before the reset). Our log has no line of its own for a failed `Map`; the code has 39 `Map` call sites, some of which skip silently on error.
  - **Reading:** a Windows TDR on this PC writes a 0x141 dump, and none of our resets wrote one. With run 18 (the gap does not follow `TdrDelay`), the reset is not a TDR timeout. What precedes it every time is the kernel failing to map memory for the CPU (`E_OUTOFMEMORY`) in the last seconds. That points to a reset after the graphics kernel runs out of memory to page with, which is physical RAM again, not commit (D6) and not GPU time (D5). Not proven: which `Map` fails, and whether it comes before or after the card stops, is not logged.
  - Next: the user's decision; recommended a diag-only line for every failed `Map` (site, HRESULT, time) and the debug layer's messages logged when they happen, then one run.
- **L115** (2026-11-30) User, verbatim: "sì, fallo" (set the new repo as origin). The project is published on https://github.com/iFrosty-tech/VIctory16r16vr: this branch is its `main` (README rewritten, `14e8d3b`), every local branch is pushed, and the old `main` is `legacy/7900xtx-main`. Remotes: `origin` is the new repo; the old remote was removed later (L116). Local `feat/ram-16gb` is renamed `main`, and every local branch tracks its namesake on `origin`.
- **L116** (2026-11-30) User, verbatim: "Vorrei rimuovere tutti riferimenti al vecchio repo quidi sia il ramo di "backup" si la history dei commit. In sostanza la history dei commit deve essere solo la mia". Asked whether the 374 `local` commits are theirs: "No, sono di un'altra persona". The history was rewritten: everything up to the old base `9576c45` became one import commit `f8e76a7` by the user, the user's commits were replayed on it, and README.md lost the old clone URL in every snapshot. The README credits the fork this one builds on for the 7900 XTX work. **Every commit hash in this document before L116 is a pre-rewrite hash**: the old → new table is in `odd/reports/history-rewrite-map.md`.
- **L117** (2026-11-30) User, verbatim: "sì, procedi con il log dei Map falliti". This is the go for the step L114 recommended: S11, with A19 as its reading. Task: T17.12.
- **L118** (2026-11-30) T17.12 built inline as `7094598` on branch `feat/t17-12-map-log`, taken from `main` at `66c84c0`.
  - **RED:** `a_failed_map_is_logged_with_its_site_and_hresult` failed with no line logged (`left: 0, right: 1`). `Map` on a default-heap buffer does fail on the RX 6800. With the callback not yet registered, `a_debug_message_is_logged_before_the_read_out_and_kept_for_it` (diagnostics, `VICTORY_D3D12_DEBUG=1`, `--ignored`) failed: no message arrived before the read-out.
  - **GREEN:** `cpumap::map` logs the failure; `host::arrival` registers the callback at device creation. Both tests pass, and the read-out still has every message the callback logged, so the queue's storage is unchanged. `map_returns_what_map_returns` pins the pass-through: the same error for a default-heap buffer, the same pointer for an upload buffer.
  - **Sites:** 16 `Map` calls go through `cpumap::map`: 7 in every build, 9 in diagnostics-only code. The 15 calls left in victory-gpu, and victory-shader's 6, are test-only.
  - **Checks:** clippy `-D warnings`, plain and `--all-features`: 0. rustfmt: the new files are clean, and the changed files have the base's counts (capture 162, host 2333, spans 43, inplace 644, lib 56, popwatch 104, texback 75, replay 0/0). `cargo test --workspace --no-fail-fast`: 1219 passed, 1 failed, 47 ignored. With `--all-features --test-threads=1`: 1303 passed, 1 failed, 49 ignored. The one failure is `descriptor::host::tests::views_are_made_beside_the_heap_and_copied_in`, which fails the same way at the base `66c84c0` (checked in a temporary worktree) and only on the RX 6800. victory-gpu with `--all-features` on WARP (`VICTORY_D3D12_WARP=1`, as in CI): 637 passed, 0 failed.
  - **Docs:** `docs/memory.md` (rows `Map failed: ` and `D3D12 now: `), `docs/README-fxceless.md` (`VICTORY_D3D12_DEBUG=1`).
  - **Next:** run 19 (T17.12's **Run**), with the user's go. Restoring TdrDelay (D5) is up to the user and may come first.
- **L119** (2026-11-30) User, verbatim: "sì, lancia il run 19". The go for T17.12's run.
  - **Checks before the launch:**
    - `AutomaticManagedPagefile` False; `C:\pagefile.sys` fixed at 40,960 MB.
    - `TdrDelay` 10 (as in run 18); last boot 2026-11-29 18:00 local.
    - 11 GB free; no `victory.exe`, `typeperf.exe`, cargo or rustc running; no game among the largest processes.
    - HEAD `4f3aa6c` on `feat/t17-12-map-log`; only `odd/` is changed.
  - **Diag build:** `cargo build --locked --profile diag -p victory --features diagnostics`, 64 s, clean. `target\diag\victory.exe` is 15,075,328 bytes, built 19:54 local; no source is newer.
  - **Run 19 launched:** `run19-map-log.sh` is `run18-tdr10.sh` with its output in `run19-map-log\` (counters copied; the name was checked free). The diff is the header line, the folder and the log name. Against run 18, only T17.12's logging changes.
- **L120** (2026-11-30) **Run 19** (`run19-map-log\`, started 18:54:25Z, ended 18:55:49Z, `exit=0`). The device was removed at 18:55:42.659Z, 1 min 17.7 s after the start (run 18: 1:32.2; runs 16 and 17: 1:38.0). The arrival callback was on (`debug layer messages logged when they arrive`, 18:54:28.705Z). It logged 1,187 messages as they came; 1,182 came again at the read-out.
  - **Id 834, when it happens:** four `D3D12 now: Kernel memory failure. There might be a memory leak. id=834` lines at 18:55:41.651–41.655Z, 1.0 s before the removal. Each comes with the layer's `ReportLiveDeviceObjects` hint and `Live ID3D12Device ... Refcount: 31790`. The text names no API.
  - **No `Map` of ours failed then.** The run's only three `Map failed:` lines come at 18:55:44.990Z, 2.3 s after the removal, with `hresult=0x887a0005` (device removed): `shared_buffer` (`host.rs:11649`, twice) and `mapped_card_buffer` (`host.rs:11739`). The only creation warnings (`no shared buffer`, `no buffer in card memory the CPU maps`) are also after the removal, with the same HRESULT. Id 834 is `D3D12_MESSAGE_ID_MAP_OUTOFMEMORY_RETURN` in the SDK header (`d3d12sdklayers.h:2778`), so this run corrects L114's reading: the kernel call that ran out of memory is not one of our 16 `Map` calls, and which call it was is not known.
  - **Heartbeat:** its last beat waited 3,289 ms and ended when the device was gone (`GPU heartbeat off`, 18:55:44.989Z), so it began about 18:55:41.70Z: the GPU stopped completing work about 50 ms after the four 834 messages.
  - **Memory just before:** 882–933 MB free RAM (under the Floor's 1 GiB), 16.7–16.9 GB left to commit, private bytes 23.1–23.3 GB, working set 5.5–5.9 GB, 41,000–62,000 page faults every 250 ms. After the 834 messages free RAM rose again (1,014 MB at 42.015Z, 1,130 MB at 42.516Z) while the card stayed hung.
  - **The removal's own text:** `DXGI_ERROR_DEVICE_RESET: The hardware took an unreasonable amount of time to execute a command on a different Device Context, or the hardware crashed/hung. ... The current Device Context was NOT executing commands when the hang occurred.`
  - **Reading (not proven):** the order is the same as in runs 16–18. A kernel memory failure comes first, while free RAM is under 1 GiB. The GPU stops about 50 ms later. The reset follows about 1 s after that. The failing call is inside the runtime or the driver, reached through some D3D12 call, and not through a `Map` of ours. Which thread made it is not logged: the callback line has no thread name, although our threads are named (`victory-submit`, `victory-relay`, `victory-pace`, `title-main` and others).
  - **Next:** the user's decision. Recommended: add the thread's name and id to the `D3D12 now:` and `Map failed:` lines, diagnostics builds only, then one run. Open, and the user's to decide: merge `feat/t17-12-map-log` into `main`, push, and TdrDelay (still 10).
- **L121** (2026-11-30) User, verbatim: "sì, procedi con il nome del thread e poi il run 20". S12, with A20 as its reading; task T17.13. The go covered run 20, until L122.
- **L122** (2026-11-30) User, verbatim: "ok aspetta po il mio via  a lanciare il run 20". This replaces L121's go for the run: run 20 is prepared and waits for the user's go.
- **L123** (2026-11-30) T17.13 built inline on `feat/t17-12-map-log`.
  - **RED:** `a_failed_maps_line_names_its_thread` failed: the line had no `thread=`. `a_debug_message_names_the_thread_that_made_the_call` (diagnostics, `VICTORY_D3D12_DEBUG=1`, `--include-ignored`) failed: the arrival recorded no thread. The Map validation message it caught begins `ID3D12Resource3::ID3D12Resource::Map:`. Run 19's four id 834 messages name no API, which again points away from a `Map`.
  - **A bug found on the way:** with `std::thread::current()` for the name, all five tests passed, but the test process then panicked on `main`: `use of std::thread::current() is not possible after the thread's local data has been destroyed`. The debug layer calls back while the process ends, and a panic in an `extern "system"` function aborts. A run of the game would have hit the same thing at exit. `calling_thread` now reads `GetThreadDescription` on the current thread (the pattern of `timeline/report.rs`), and the process exits with 0.
  - **GREEN:** all five `cpumap` and `arrival` tests pass. The callback runs on the thread that made the call (`debug-probe`), at least for a check of a call.
  - **Checks:**
    - clippy `-D warnings`, plain and `--all-features`: 0.
    - rustfmt: the new files are clean; `copystat.rs` 254 = base.
    - `cargo test --workspace --all-features --no-fail-fast -- --test-threads=1`: 1304 passed, 1 failed, 50 ignored. The failure is the known `views_are_made_beside_the_heap_and_copied_in` (L118).
    - The plain build's code is unchanged: every change is under `diagnostics`.
  - **Docs:** `docs/memory.md`, the `Map failed: ` and `D3D12 now: ` rows.
  - **Commit:** `e9c600c`.
  - **Diag build:** `cargo build --locked --profile diag -p victory --features diagnostics`, 55 s, clean. `target\diag\victory.exe` is 15,063,040 bytes, built 20:07 local; no source is newer.
  - **Run 20 prepared, not launched (L122):** `run20-threads.sh` is `run19-map-log.sh` with its output in `run20-threads\` (counters copied; the name was checked free). The diff is the header line, the folder and the log name. It waits for the user's go, with the PC free.
- **L124** (2026-11-30) User, verbatim: "lancia il run 20". The go for run 20 (L122).
- **L125** (2026-11-30) **Run 20** (`run20-threads\`, started 19:21:57Z, ended 19:23:19Z, `exit=0`). The device was removed at 19:23:11.847Z, 1 min 14.8 s after the start. The callback logged 1,228 messages as they came, and the read-out had 1,227.
  - **Id 834 on six threads within 79 ms:**
    - `victory-card-awake` at 19:23:10.593Z;
    - `victory-list-4`, `victory-list-1`, `victory-list-3` and `victory-list-5` at 10.594Z (all four within 0.13 ms);
    - `victory-gpu-heartbeat` at 10.672Z.
  - **No `Map` of ours failed in the whole run.** The `D3D12 now:` line of the removal came on `victory-card-awake`.
  - **Heartbeat:** no beat completed after its own 834 (`largest 0.0 ms` from 10.883Z on), so the heartbeat stopped at that call.
  - **The end:** `fail()`: `a host command list did not close (0x80004005): a command recorded into it was invalid; device removed: ... (0x887A0007); debug layer: Kernel memory failure. There might be a memory leak.`
  - **Memory just before:** free RAM fell from 528 MB (09.630Z) to 336 MB (10.633Z), the lowest of any run. Page faults reached 136,629 in 250 ms (10.382Z). The working set grew from 4.7 to 5.7 GB in one second, with private bytes at 23.8 GB. The PC's memory shared with the card was 3.55–3.72 GB in use (budget 7.48 GB), the card's own 10.2–10.4 GB (budget 15.6 GB). The process band was Floor. Free RAM rose again afterwards (710 MB at 11.634Z, 819 MB at 11.884Z).
  - **Card awake:** `scripts\play.ps1` sets `VICTORY_CARD_AWAKE=1` for every run (`play.ps1:22`), so the thread that keeps the card's clocks up, with about 500 submissions a second on a compute queue (`host/awake.rs`), ran in all of runs 1–20.
  - **Reading (not proven):** the kernel refused memory to every thread that called into D3D12 in that moment: one card-awake submission, four recording threads and the heartbeat. So the cause is not one call of ours; the system ran out of the memory its graphics kernel needs, while free RAM was about 340 MB. The brakes held the Floor band, and free RAM still fell from 528 to 336 MB in one second, while our working set grew by about 1 GB through page faults. That is paging in, which the brakes do not cover.
  - **Next:** the user's decision.
- **L126** (2026-11-30) The user asked for unattended runs and a new document (verbatim in `odd/tasks/ram-16gb-part2.md` S1). **This document is frozen here.** New entries, the open tasks and the runs from run 21 on are in `odd/tasks/ram-16gb-part2.md`, on branch `feat/ram-16gb-part2` (from `3d5aedf`). Its L2 corrects L111 and L112: the reset follows the A press by 54–60 s with or without the brakes.
- **L127** (2026-12-01) The user, verbatim: "ovviamente i task fatti nella parte 3 vanno spuntati anche sui documenti della parte 1 e della parte 2, così che tutti i documenti siano coerenti fra di loro." Every task left open here is ticked, with where it was closed: T14.2 in part 2 (`ram-16gb-part2.md` L29); T17.1–T17.3, T17.5, T17.6 and T17.8–T17.11, integrated on `main` at `c810935` and run in runs 14–20, as part 2 carries them; T2.1, T2.2, T5.3, T5.4, T6.4, T7.3, T7.4, T8, T10.2, T11.2, T12.2, T13.1 (not integrated), T15, T17.4 and T17.7 in part 3 (`ram-16gb-part3.md` L3–L11). The task lines themselves are otherwise unchanged.
