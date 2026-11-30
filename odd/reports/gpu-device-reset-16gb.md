# Crash report: host GPU device reset on the 16 GB PC

Date: 2026-11-27 · Branch: `feat/ram-16gb` at `9b2afe9` · Related feature: [`odd/tasks/ram-16gb.md`](../tasks/ram-16gb.md)
Status: investigated, not fixed. Run 3 (debug layer and an external sampler, see [Run 3](#run-3-debug-layer-and-sampler-e1-e4))
supports the memory-exhaustion hypothesis. Run 4 (other applications closed, see [Run 4](#run-4-other-applications-closed-e2))
crashed the same way: our growth has no bound, so it eats any margin. Run 5 (fewer workers and the window-holder counters,
see [Run 5](#run-5-fewer-workers-and-window-holders-t41-t42-t65)) crashed the same way with 2.1 GB of commit left, so what runs
out is physical RAM, not commit; and it names the heap buffer pass as what keeps 99 % of the window copies alive. The debug
layer also found two validation errors of ours (a missing barrier, an uninitialized descriptor) that do not explain the reset.
Run 15 (a fixed 40,960 MB pagefile, see [Run 15](#run-15-a-fixed-larger-pagefile-d6-e776763-2026-11-28)) reset at the same point with
14.5 GB of commit left, so commit is not the trigger; free physical RAM near zero is what every reset shares.
Run 17 (the Series S profile with the brakes, see [Run 17](#run-17-the-series-s-profile-with-the-brakes-d1-c810935-2026-11-28)) reset at
the same time as run 16 (1 min 38.0 s) with more free RAM left, and the card stayed hung while free RAM recovered.
Run 18 (`TdrDelay` 10 s, see [Run 18](#run-18-a-higher-tdrdelay-d5-c810935-2026-11-28)) reset 3.0 s after the card stopped, as with the
2 s default: the reset does not wait for `TdrDelay`, so it is not a stall on paging that more time would let finish.

## Summary

Both runs lost the D3D12 device while the title was loading and creating many pipelines (1 min 44 s and 3 min 44 s after start).
The removal reason is `DXGI_ERROR_DEVICE_RESET` (0x887A0007), whose system text says the GPU was reset because of
commands from **another application**. At the moment of the reset none of our work was on the card: DRED breadcrumbs were
empty and no page fault was reported. In the run that logs memory, the system had **727 MB of commit left** 2 seconds
before the reset. Our private bytes had grown by 7.7 GB in 26 seconds, and the shared GPU memory stood at 7,358 of 7,480 MB.
Leading hypothesis: **system commit exhaustion during a loading burst makes Windows reset the GPU**. Our command
stream does not look at fault.

## Setup

| Item | Value |
|---|---|
| PC | i9-9900K, AMD Radeon RX 6800 (16 GB VRAM, device 0x73bf), 16 GB RAM (`physical_total_mib=16287`), pagefile system-managed (`C:\pagefile.sys` 24,576 MB allocated, peak use 5,460 MB), commit limit 40,863 MB, Windows 11 10.0.26300 |
| Commit split at the reset | 727 MB left of 40,863 MB: VIctory 23,854 MB private, so about 16 GB were committed by the rest of the system (other applications included) |
| Limited-RAM mode | on (`residency: limited=true residency=false`) |
| Title | `game_scarlett_master.exe`, title id `7952987A`, dump at `E:\My cd-games\GTA.6.Recomp-InsaneRamZes\Game` (checked for malware: clean, see Engram) |
| Console profile | Xbox Series X (`play.ps1` passes no `--console`) |
| Presentation | 3840x2160 swap chain, title window fitted to 2474x1392 |
| Workers | pipeline workers 10, DirectStorage workers 16 |
| Caches | `%LOCALAPPDATA%\victory\cache` (pipeline library was empty at the first run) |

## Runs

| Run | Command | Start (UTC) | Lost device | After |
|---|---|---|---|---|
| 1 | `scripts\play.ps1 -Exe <exe> -LowRam` (release) | 08:29:44 | 08:33:28 | 3 min 44 s |
| 2 | `scripts\play.ps1 -Exe <exe> -LowRam -Build diag -More @{VICTORY_D3D12_DEBUG='1'; VICTORY_D3D12_DRED='1'}` | 08:37:30 | 08:39:15 | 1 min 44 s |
| 3 | as run 2, with Graphics Tools installed (debug layer loaded) and typeperf at 1 s | 08:53:56 | 08:55:54 | 1 min 58 s |
| 4 | as run 3, with the other applications closed | 09:01:10 | 09:02:50 | 1 min 40 s |
| 5 | as run 4, built with T4.1, T4.2 and T6.5 (`d863b8d`, `0f2b97c`, `5a5e24e`) | 11:28:42 | 11:30:27 | 1 min 45 s |
| 6 | as run 5, plus T6.6 and T6.7 (`02876fb`, `1be3528`) | 12:28:45 | 12:30:31 | 1 min 46 s |
| 7 | as run 6, plus T5.1 and T5.2 (`82aee66`, `f6a6cb3`) and the merged stale video frames fix (`847c06b`) | 16:00:37 | 16:01:43 | 1 min 06 s |
| 7b | as run 7, built at `f6a6cb3` (T5 without the merge) | 16:08:37 | 16:09:58 | 1 min 21 s |
| 9 | as run 7 (`847c06b`), plus `VICTORY_INPLACE='1'` | 16:45:16 | 16:46:57 | 1 min 41 s |
| 10 | as run 7, built at `dab512f` (T7.2: card-only windows) | 19:30:40 | 19:31:54 | 1 min 14 s |
| 11 | as run 10, with ReBAR on in the BIOS, plus `VICTORY_WINDOWS_BAR_MB='2048'` | 19:41:10 | 19:42:38 | 1 min 28 s |
| 12 | as run 10, built at `c8c0c18` (wave 1: T6.2 mapped windows by default, T9, T11.1, T12.1, T13.2–T13.4, T16.1, T16.2), ReBAR on | 22:10:42 | 22:11:54 | 1 min 12 s |
| 13 | as run 12, plus `--console series-s` and `VICTORY_WINDOWS_BAR_MB='0'`, ray tracing off | 22:24:18 | 22:25:29 | 1 min 11 s |
| 14 | as run 12, built at `e776763` (T17 wave A: pressure trace, GPU heartbeat, process RAM band) | 14:23:42 (2026-11-28) | 14:24:56 | 1 min 15 s |
| 15 | as run 14, with the pagefile fixed at 40,960 MB (D6, report E2) | 14:38:23 (2026-11-28) | 14:39:34 | 1 min 12 s |
| 16 | as run 15, built at `c810935` (T17 wave B: brakes T17.5, T17.6, T17.8, T17.9, T17.10, trend exit margin T17.11) | 16:47:15 (2026-11-28) | 16:48:53 | 1 min 38 s |
| 17 | as run 16, plus `--console series-s` (D1) | 19:21:54 (2026-11-28) | 19:23:32 | 1 min 38 s |
| 18 | as run 16, with `TdrDelay` 10 s (D5) | 20:08:56 (2026-11-28) | 20:10:28 | 1 min 32 s |

Both with `VICTORY_GAME_DIR` set to the dump folder. In run 2 the D3D12 debug layer did **not** load:
`no D3D12 debug layer error=... (0x887A002D)`. The Windows optional feature "Graphics Tools" is not installed.
DRED was on (`crash tracing on (device-removed data) breadcrumbs=true markers=true`).

### Failure text

Run 1 (release, no DRED):

    host GPU device removed after 4 submissions sent ahead (VICTORY_RELAY=1) of 40 lists; no breadcrumbs
    (... 0x887A0004); device removed: La GPU non risponde a più comandi. ... (0x887A0007)

Run 2 (diag, DRED on):

    ERROR victory_gpu::host: no host list for a state prelude; device removed: La GPU non risponde a più comandi.
          È probabile che siano stati inviati comandi non validi da un'altra applicazione.
    ERROR victory_gpu::host: when the host device went: the submitting thread was between submissions
          (nothing of ours was running on the card), of 0 lists, for 1.1 ms; pipeline library: make of ...
          [compute 39f0e9aeb156a61c] running for 39815.1 ms on thread 20292, make of ... [compute 6d7fe7745ab9c6d8]
          running for 6382.0 ms, ... (10 makes in progress)
    ERROR victory_gpu::host: device-removed data; breadcrumbs (done/count, list) []
    ERROR victory_gpu::host: host GPU device removed after 1 submissions sent ahead (VICTORY_RELAY=1) of 2 lists;
          breadcrumbs (done/count, list) []; list 0 of 2, of its 1: dispatch 160x90x1 [compute 2f03a2df10503cef] ...

The second line in each pair is the same DXGI message. `DXGI_ERROR_DEVICE_RESET` means the device was reset because of
another context, not because our commands hung (`DXGI_ERROR_DEVICE_HUNG`, 0x887A0006).

## Evidence

1. **Our queue was idle at the reset.** Run 2: "nothing of ours was running on the card", DRED breadcrumbs `[]`, no DRED
   page-fault allocation printed. The dispatch named last (`2f03a2df10503cef`, 160x90x1) is the last list of the flight being
   landed. It is not proven to be the cause.
2. **Commit was nearly exhausted.** `victory_gpu::copystat: memory:` lines of run 2 (time after start):

   | t | private MB | in RAM MB | PC free MB | commit left MB | window copies MB (count) | shared GPU MB / 7,480 | VRAM MB / 15,570 |
   |---|---|---|---|---|---|---|---|
   | +58 s | 13,403 | 8,649 | 2,149 | 8,344 | 18 (12) | 1,793 | 3,563 |
   | +76 s | 16,118 | 2,945 | 1,484 | 5,579 | 22 (16) | 2,126 | 5,291 |
   | +95 s | 21,678 | 3,359 | 732 | 1,846 | 2,346 (1,888) | 5,614 | 7,573 |
   | +102 s | 23,854 | 6,003 | 988 | **727** | 3,467 (2,286) | **7,358** | 8,181 |
   | +104 s | device reset | | | | | | |

   The last line before the reset also has: host copies of title memory 5,744 alive 4,528 MB; host textures 28,698 alive
   5,346 MB; made so far 308 upload buffers 2,533 MB, 6,050 shared buffers 4,763 MB, 713 card buffers 1,228 MB.
3. **The window sweep freed nothing.** `memory let go since the start: 0 windows outside buffers 0 MB` at +95 s and
   +102 s, while 2,286 windows (3,467 MB) were alive and the limited-RAM window budget is 256 MiB (`shadow.rs:3021`).
   "of the windows alive, 1639 MB lie between the lowest and highest address asked for in each": almost half of the
   window bytes were never asked for.
4. **Host lists grew.** At +102 s: `host lists: 1558 alive: 1 idle in the pool, 217 parked on title lists, 0 in flight,
   657 buried, 683 elsewhere`; `private bytes grew 8515 MB while lists were made`.
5. **Pipeline compiles slowed down sharply.** A compute pipeline make had been running for 39.8 s at the reset, with
   9 more in progress. Only 3 to 6 GB of 24 GB private was resident, which is consistent with heavy paging.
6. **Windows itself flagged a leak in run 1.** WER event 1001 at 09:30:14 local (30 s into run 1): `RADAR_PRE_LEAK_64`,
   P1 `victory.exe`. The resource-exhaustion detector started at 09:30:11 (`Microsoft-Windows-Resource-Exhaustion-Detector/Operational` 1001).
7. **Same phase both times.** Run 1's last 96 trail entries are almost all `pipeline library: made ...`. The library
   saved `early=1361 made=192` 2 s before the reset, a burst of pipeline creation like run 2's. Run 1 is a release
   build and logs no memory lines.

## Hypothesis

While the title streams in a new area, our private bytes rise by about 300 MB/s (+7.7 GB in 26 s), mostly from window
copies, host lists and shared/upload buffers. The system commit runs out (727 MB left) and the shared GPU segment
fills (7,358 of 7,480 MB). Windows then resets the GPU (TDR, reported to us as `DEVICE_RESET`, "another application"),
probably because a paging or allocation operation in the video memory manager stalls or fails.

What supports it: points 1, 2, 5, 6, 7. What would refute it: the reset still happens at the same moment with plenty
of commit left (experiment E2 below), or a debug layer error names our command (E4).

## Run 3: debug layer and sampler (E1, E4)

Same command as run 2; the debug layer loaded this time (system `d3d12SDKLayers.dll`, VIctory uses no Agility SDK).
The pipeline cache was warm from runs 1 and 2. The reset came in the same phase, 1 min 58 s after start.

**Debug layer.** Over the whole run it raised 7 errors (severity 1) and no corruption:

- 2 × id 538, at 08:55:46.6 and 08:55:48.3, the same list: `SetComputeRootShaderResourceView` on
  `title buffer 0xd5cec0000+0x4b0000 on the card` while it is in `COPY_DEST` (promoted from `COMMON`); missing
  `NON_PIXEL_SHADER_RESOURCE`. This is a missing barrier of ours (a copy into the buffer, then a compute read of it in the
  same submission). It can give a shader stale data. It does not explain the reset: the card ran our lists for 6 s after
  it, our queue was idle at the reset, and the reason is `DEVICE_RESET`, not `DEVICE_HUNG`.
- 4 × id 834 `Kernel memory failure. There might be a memory leak.`, stored in the 3.7 s before the reset and ahead of
  the removal message in the queue.
- 1 × id 547 `This API cannot be called on a closed command list`, after the removal.

The removal message (id 234) reads: "The current Device Context was NOT executing commands when the hang occurred."
Our own failure text says "a command recorded into it was invalid" for the `Close` that failed with `E_FAIL`. Here the
`Close` failed because the device was already gone, so that wording is misleading.

**System, from typeperf** (local time = UTC + 1; the reset is at 09:55:54):

| local | committed MB | limit MB | left MB | free RAM MB | pages/s | shared GPU MB / 7,480 | VRAM MB |
|---|---|---|---|---|---|---|---|
| 09:55:29 | 34,291 | 40,863 | 6,572 | 1,371 | 566 | 1,808 | 4,932 |
| 09:55:41 | 39,541 | 40,863 | 1,322 | 58 | 25,046 | 5,036 | 7,188 |
| 09:55:46 | 41,299 | 41,898 | 599 | 252 | 27,021 | 5,678 | 7,851 |
| 09:55:49 | 42,492 | 42,938 | **446** | 396 | 56,856 | 6,300 | 8,153 |
| 09:55:53 | 42,683 | 43,973 | 1,290 | 2,055 | 151,628 | 6,424 | 8,220 |
| 09:55:54 | 42,568 | 43,973 | 1,405 | 2,555 | 28,276 | 6,367 | 8,172 |
| 09:56:02 | 11,155 | 40,863 | 29,708 | 12,699 | 4,521 | 35 | 610 |

The commit stayed within 1.4 GB of the limit for the last 13 s. Windows grew the system-managed pagefile three times in
11 s (40,863 → 43,973 MB), free RAM fell to 50–400 MB, and hard paging peaked at about 150,000 pages/s (about 590 MB/s).
After the exit the PC sat at 11.2 GB committed, so the rest of the system held about 11 GB. That is less than the 16 GB
estimated above: the rest of the gap is our GPU memory in system RAM, which is charged to commit but not to our private
bytes.

**VIctory's own lines** repeat run 2: between 08:55:33 and 08:55:45 private bytes went from 15,190 to 21,535 MB, windows
outside buffers from 17 MB to 1,978 MB (1,594 alive), shared buffers from 14 (197 MB) to 5,062 (3,270 MB) and upload
buffers from 571 to 1,905 MB. The window sweep let go of 0 windows again.

**Reading.** Both questions of step 1 have an answer:

1. The debug layer names one command of ours as wrong (id 538). It is a real bug to fix, but it is not what reset the GPU.
2. The commit sat at its limit while the kernel reported failed allocations, right before the reset. This supports the
   hypothesis, refined: the commit never reached zero at the sample of the reset, because the pagefile kept growing.
   What fails is the kernel's memory, under heavy paging.

This is a strong correlation, not yet causality. E2 (the same run with more commit room) is the control.

## Run 4: other applications closed (E2)

Same command as run 3. Before the start the PC had 10,582 MB committed, against 11,155 MB after run 3: closing the
other applications gave only about 0.6 GB more room. The reset came 1 min 40 s after start, in the same phase. The time
alone says little, since it depends on how fast the player reaches the loading point.

**System, from typeperf** (local; the device went at 10:02:50):

| local | committed MB | limit MB | left MB | free RAM MB | pages/s | our private MB | shared GPU MB / 7,480 | VRAM MB |
|---|---|---|---|---|---|---|---|---|
| 10:02:28 | 35,600 | 40,863 | 5,263 | 782 | 5,590 | 17,224 | 1,986 | 6,014 |
| 10:02:35 | 40,387 | 40,863 | 476 | 422 | 36,525 | 21,925 | 4,827 | 8,254 |
| 10:02:38 | 41,571 | 41,893 | **321** | 7 | 24,475 | 23,091 | 5,772 | 8,258 |
| 10:02:42 | 43,139 | 43,956 | 817 | 11 | 144,811 | 24,620 | 7,057 | 8,761 |
| 10:02:44 | 44,225 | 44,986 | 762 | 223 | 211,784 | 25,683 | 7,374 | 9,287 |
| 10:02:46 | 44,736 | 46,024 | 1,288 | 552 | 84,714 | 26,174 | **7,506** | 9,490 |
| 10:02:50 | 44,831 | 46,024 | 1,193 | 2,585 | 116,522 | 26,250 | 7,506 | 9,490 |
| 10:03:03 | 10,790 | 40,863 | 30,073 | 13,121 | 395 | 0 | 35 | 596 |

With the extra room our private bytes simply grew further, to 26.3 GB (run 3: about 21.5 GB 9 s before its reset).
The commit stayed within 1.3 GB of the limit for the last 15 s, and Windows grew the pagefile five times (40,863 →
46,024 MB). Free RAM touched 7 MB, hard paging peaked at about 210,000 pages/s (about 830 MB/s), and the shared GPU
memory stood at 7,506 MB, over its 7,480 MB budget, for the last 5 s.

**Debug layer.** 74 errors: 70 × id 834 `Kernel memory failure`, all stored ahead of the removal message (id 234,
`DXGI_ERROR_DEVICE_RESET`, "NOT executing commands"); 4 × id 646, a new one, at 09:02:42.5 to 09:02:45.8:

    SetComputeRootDescriptorTable: Specified GPU Descriptor Handle (... at 1082918 offsetInDescriptorsFromDescriptorHeapStart)
    of type UAV, for Root Signature (...)'s Descriptor Table (at Parameter Index [1])'s Descriptor Range (at Range Index [0]
    of type D3D12_DESCRIPTOR_RANGE_TYPE_SRV) have mismatching types. All descriptors of descriptor ranges declared STATIC
    (not-DESCRIPTORS_VOLATILE) in a root signature must be initialized prior to being set on the command list.

Each time it is a different slot (547,198; 788,825; 1,082,918; 1,206,525) still holding a UAV from an earlier use when
the table is set. Either the SRV is written after the table is set, or it is not written at all. Like id 538 in run 3,
it is a bug of ours in a compute pass under load, and not what reset the device: our side was "preparing a submission
(nothing of ours was running on the card)" and the breadcrumbs were empty. Id 538 did not show up in run 4.

VIctory's own lines repeat runs 2 and 3: windows outside buffers went from 12 MB at 09:02:27 UTC to 3,188 MB
(2,216 alive) at 09:02:46; the sweep let go of 0 windows.

**Reading.** As a control, E2 was weak: 0.6 GB of room against a burst that grows by about 6 GB in 12 s. The result still
answers it. Given room, we use it and fail at the limit anyway. A larger fixed pagefile would test the same thing
again: the system-managed one already reached 46 GB in this run. What would prove causality is the opposite test, bounding
our growth (E3, or the fixes) and seeing the reset go away.

## Run 5: fewer workers and window holders (T4.1, T4.2, T6.5)

Same command and conditions as run 4 (other applications closed; 9,062 MB committed before the start). The build adds
pipeline workers capped at 4 (`pipeline workers workers=4 limited=true`), DirectStorage workers capped at 4
(`dstorage: workers workers=4 limited=true`) and the `memory, window holders:` line. The device went 1 min 45 s after start,
in the same phase, with `DXGI_ERROR_DEVICE_RESET` and the submitting thread "preparing a submission (nothing of ours was
running on the card)". Fewer workers did not move it.

**System, from typeperf** (local; the device went at 12:30:27):

| local | committed MB | limit MB | left MB | free RAM MB | pages/s | our private MB | shared GPU MB / 7,480 | VRAM MB |
|---|---|---|---|---|---|---|---|---|
| 12:30:14 | 31,730 | 41,887 | 10,158 | 1,629 | 477 | 15,022 | 1,761 | 4,813 |
| 12:30:18 | 36,357 | 41,887 | 5,530 | 66 | 859 | 19,539 | 3,647 | 6,929 |
| 12:30:20 | 37,523 | 41,887 | 4,364 | 332 | 159,156 | 20,646 | 4,937 | 6,934 |
| 12:30:24 | 39,300 | 41,887 | 2,587 | 46 | 127,529 | 22,358 | 5,964 | 7,553 |
| 12:30:25 | 39,663 | 41,887 | 2,224 | 427 | 250,347 | 22,694 | 6,099 | 7,607 |
| 12:30:27 | 39,757 | 41,887 | **2,130** | 162 | 6,521 | 22,783 | 6,002 | 7,615 |

This time the commit never reached its limit: 2.1 GB were left at the reset and the pagefile did not grow. Free RAM was
46–430 MB for the last 10 s and hard paging peaked at about 250,000 pages/s (about 1 GB/s). The debug layer again stored
32 × id 834 `Kernel memory failure` ahead of the removal. So the hypothesis is refined once more: what runs out is
**physical RAM**. GPU-visible system memory must be resident to be used, and with almost no free pages the kernel's
allocations for it fail. Commit at its limit (runs 3 and 4) was a symptom of the same burst, not the trigger.

The burst is the same: private bytes 15.0 → 22.8 GB in 13 s; host copies of title memory 13 (198 MB) → 4,763 (2,692 MB);
windows outside buffers 12 (24 MB) → 1,345 (1,632 MB) in under 10 s; host textures 3,936 MB; made so far 141 upload
buffers (1,691 MB), 4,856 shared buffers (2,924 MB), 296 card buffers (1,191 MB); host lists 1,165 alive, 306 buried;
"private bytes grew 9954 MB while lists were made". The sweep let go of 0 windows.

**Window holders**, the last line before the reset (11:30:21.9 UTC):

    of 1345 (1632 MB) windows outside buffers, clones are held by the heap buffer pass: 1340 (1615 MB), buried lists:
    1341 (1617 MB), lists of flights in the line: 0 (0 MB), the card's plans and steps: 0 (0 MB), elsewhere (lists being
    recorded or queued, their root views): 43 (60 MB); their buffers are kept by slots of the title's heap: 1340 (1615 MB),
    our dynamic slots: 68 (112 MB), lists in the line: 0 (0 MB), other references (retired, per-thread views): 42 (68 MB);
    asked for within 2000 ms or 4 frames: 1340 (1615 MB); free to go: 0 (0 MB); held by the heap pass and the title's
    slots alone: 0 (0 MB)

The same 1,340 windows (99 % of the bytes) fail all four tests at once: clones in the heap pass, clones in buried lists,
title slots keeping their buffers, and a recent ask. All four come from the heap buffer pass (`draw.rs` `heap_buffer_pass`):
for every buffer view in the title's heap it keeps a clone per slot (`BufferSweep.ranges`), queues a refresh that the
list holds until it is recycled after the bury lag (the "buried" clones), makes the host slot that keeps the buffer, and
asks for the window again on each pass. During loading the title writes many new buffer views, and the pass makes a
window copy for each one: 1.6 GB of GPU-visible system memory in under 10 s, none of which can go while the title's
slot still shows it. "Held by the heap pass alone" reads 0 only because the buried lists hold the same windows too.

Debug layer in run 5: 39 errors, 32 × id 834 and 7 × id 538 (T16.1); id 646 did not show up.

## Run 6: heap pass capped (T6.6, T6.7)

Same command and conditions as run 5 (10,394 MB committed before the start). The cap worked where it acts: the band was
High for the whole burst, so each pass made 32 MiB of new copies (`heap pass: slots deferred over the copy budget
deferred=62079 … made_mb=32 budget_mb=32 band="high"`); 47,908 slots were still waiting at the reset. The device still went
1 min 46 s after start, in the same phase (`DXGI_ERROR_DEVICE_RESET`, nothing of ours on the card, 9 × `Kernel memory
failure`).

| last memory line before the reset | run 5 | run 6 |
|---|---|---|
| windows outside buffers | 1,345 (1,632 MB) | 425 (736 MB) |
| host copies of title memory | 4,763 (2,692 MB) | 3,069 (1,714 MB) |
| shared buffers made so far | 4,856 (2,924 MB) | 3,351 (1,901 MB) |
| host textures | 3,936 MB | 4,399 MB |
| upload buffers made so far | 1,691 MB | 1,794 MB |
| shared GPU memory at the reset (typeperf) | 6,002 MB | about 4,900 MB |
| private bytes at the reset (typeperf) | 22.8 GB | 21.9 GB |
| host lists alive (buried, parked) | 1,165 (306, 137) | 1,528 (508, 305) |
| "private bytes grew … while lists were made" | 9,954 MB | 13,225 MB |

Free RAM was still 136–1,190 MB in the last 10 s, hard paging peaked at about 290,000 pages/s, and the commit came within
952 MB of its limit. Of the windows left, the heap pass holds 285 (332 MB); most are now made by draws and kept by our
dynamic slots (398, 700 MB) and "elsewhere" (287, 478 MB). So T6.6 took about 1 GB off the burst and about 1.1 GB off the
GPU-visible system memory, but the burst as a whole still fills physical RAM. The next consumers by size are the host
lists' allocators (more lists alive than in run 5, and the largest recordings doubled: 79,535 calls against 34,274 in
run 3), host textures and upload buffers. Debug layer: 8 × id 646 (T16.2) and 3 × id 538 (T16.1).

## Run 7: host lists let go (T5.1, T5.2)

Same command and conditions as run 6 (about 11.0 GB committed outside VIctory, read after the exit). The build is
`847c06b`: T5.1 and T5.2, plus the stale video frames fix (`69b3d7a`, `c43552d`) and vblank pacing the user merged before
the run. The device went 1 min 06 s after start (16:01:43.6 UTC), in the same way: `DXGI_ERROR_DEVICE_RESET`, "the current
Device Context was NOT executing commands", empty DRED breadcrumbs, 11 × id 834 `Kernel memory failure` ahead of the removal.

The reset came 40 s earlier because the burst did. Private bytes held at about 12.1 GB from 0:17 to 0:43 after start, then
went 12.1 → 24.7 GB (peak) in 23 s. In run 5 they were still 15.0 GB at 1:32 after start. The run does not show why the
phase before the burst is shorter, nor whether the video fix shortened it.

**System, from typeperf** (local; the device went at 17:01:43):

| local | committed MB | limit MB | left MB | free RAM MB | pages/s | our private MB | shared GPU MB | VRAM MB |
|---|---|---|---|---|---|---|---|---|
| 17:01:20 | 30,554 | 41,887 | 11,333 | 4,506 | 5 | 12,119 | 1,744 | 3,343 |
| 17:01:26 | 32,100 | 41,887 | 9,787 | 1,662 | 115,243 | 13,595 | 1,915 | 4,432 |
| 17:01:31 | 34,678 | 41,887 | 7,209 | 374 | 20,926 | 16,144 | 2,527 | 6,170 |
| 17:01:33 | 39,138 | 41,887 | 2,749 | 15 | 65,648 | 20,511 | 4,511 | 8,296 |
| 17:01:38 | 41,430 | 41,887 | 457 | 878 | 172,352 | 22,723 | 5,174 | 9,245 |
| 17:01:40 | 42,587 | 42,918 | **331** | 262 | 19,628 | 23,873 | 5,670 | 9,690 |
| 17:01:43 | 43,203 | 43,949 | 746 | 1,916 | 272,564 | 24,463 | 6,059 | 9,812 |

This time the commit reached its limit, and the system-managed pagefile grew twice (41,887 → 43,949 MB of limit). Free
RAM was 5–880 MB for the 12 s before the reset, and hard paging peaked at about 270,000 pages/s.

| last memory line before the reset | run 6 | run 7 |
|---|---|---|
| host lists alive (buried, parked, idle in the pool) | 1,528 (508, 305, not counted) | 1,437 (459, **0**, 315) |
| host lists destroyed by the sweep since the start | (no sweep) | 123 (19,298 calls the sum of their most) |
| "private bytes grew … while lists were made" | 13,225 MB | 18,543 MB |
| windows outside buffers | 425 (736 MB) | 989 (1,676 MB) |
| host copies of title memory | 3,069 (1,714 MB) | 4,344 (2,665 MB) |
| shared buffers made so far | 3,351 (1,901 MB) | 4,941 (2,937 MB) |
| host textures | 4,399 MB | 5,878 MB |
| upload buffers made so far | 1,794 MB | 1,937 MB |
| shared GPU memory at the reset (typeperf) | about 4,900 MB | 6,059 MB |
| private bytes at the reset (typeperf) | 21.9 GB | 24.5 GB |

- **T5.2 works as built.** No list is parked on a title list, against 305 in run 6.
- **T5.1 freed little.** The sweep destroyed 113 lists before the burst and only 10 more during it (113 at 16:01:30
  and 16:01:36, 123 at 16:01:41), while 315 sat idle in the pool at the last line. During the burst it either found
  flights in the air (32 at 16:01:36) or lists younger than 2 s; the log does not say which.
- **The host lists' own memory is not measured.** Their tracked scratch is 265 MB in 416 chunks, and calls stand in for
  the allocators' size. So the run cannot say how much RAM T5 saved.
- **The burst grew on every other front:**

  | | change against run 6 |
  |---|---|
  | windows outside buffers | +940 MB |
  | host copies of title memory | +950 MB |
  | shared buffers | +1,036 MB |
  | host textures | +1,479 MB |

  The windows are now held by our dynamic slots (891, 1,554 MB) and "elsewhere" (661, 826 MB). The heap buffer pass holds
  none.
- **The two changes cannot be told apart in this run.** T5 and the video fix landed in the same build, and the video fix
  changes texture copies. Run 7b separates them. (The 15 × "a texture picked by index changed after its upload with nothing
  to tell of it: uploaded again" warnings are not the fix's: run 7b, without it, has 19.)

**So T5 did not move the reset.** Physical RAM still runs out in the loading burst, and this run's burst was 2.6 GB larger
than run 6's.

Debug layer in run 7:
- known bugs: 12 × id 538 (T16.1) and 11 × id 646 (T16.2), plus the 11 × id 834 above;
- harmless new ids: 20 × id 971, the pipeline library miss (the same path as the `E_INVALIDARG` miss below), and ids 255
  and 274, the live-object report at teardown.

## Run 7b: T5 without the merge (`f6a6cb3`)

Same launcher and conditions as run 7 (about 11.0 GB committed outside VIctory), 8 min later, built at `f6a6cb3`: T5.1 and
T5.2 without the stale video frames fix and vblank pacing. The device went 1 min 21 s after start (16:09:58.2 UTC), in the
same way (`DXGI_ERROR_DEVICE_RESET`, empty DRED breadcrumbs, 8 × id 834).

| local | committed MB | left MB | free RAM MB | pages/s | our private MB | shared GPU MB | VRAM MB |
|---|---|---|---|---|---|---|---|
| 17:09:20 | 30,655 | 11,232 | 4,406 | 25,123 | 12,202 | 1,726 | 3,445 |
| 17:09:47 | 32,583 | 9,304 | 1,827 | 11,621 | 14,133 | 1,807 | 4,955 |
| 17:09:50 | 37,257 | 4,631 | 194 | 16,445 | 18,760 | 4,056 | 7,170 |
| 17:09:53 | 39,698 | 2,189 | 407 | 854 | 21,114 | 5,041 | 7,992 |
| 17:09:55 | 40,555 | 1,332 | 701 | 251,074 | 21,930 | 5,456 | 8,293 |
| 17:09:57 | 41,588 | **299** | 510 | 9,368 | 22,930 | 6,050 | 8,532 |

Private bytes went up slowly from 12.2 GB at 0:43 after start to 14.1 GB at 1:10, then the burst: 14.1 → 22.9 GB (peak) in
10 s. The commit came within 299 MB of its limit, the limit did not grow, and free RAM was 57–1,180 MB in the last 10 s.

**The memory lines at about the same private bytes** (the last line of run 7b came 4 s before its reset):

| | run 7 at 16:01:36 | run 7b at 16:09:54 |
|---|---|---|
| private bytes | 22,370 MB | 21,121 MB |
| host textures | 28,451 alive, **5,440 MB** | 19,063 alive, **4,216 MB** |
| host copies of title memory | 2,110 (2,240 MB) | 2,412 (2,441 MB) |
| of them windows outside buffers | 759 (1,306 MB) | 823 (1,472 MB) |
| upload buffers made so far | 366 (1,910 MB) | 358 (1,847 MB) |
| shared buffers made so far | 2,401 (2,393 MB) | 2,650 (2,655 MB) |

Host lists in run 7b (last line, 16:09:54): 1,342 alive, 0 parked, 89 idle in the pool, 519 buried. The sweep destroyed
161 lists (43,197 calls the sum of their most). "Private bytes grew 13,017 MB while lists were made" (run 6: 13,225 MB).

- **The merge adds host textures, and earlier.** At about the same private bytes, run 7 had 1.2 GB more host textures
  (5,440 against 4,216 MB) and about 9,400 more alive. In run 7 they were already 3,797 MB at 16:01:30, before the windows
  and copies grew. In run 7b they reached 2,630 MB at the same point (16:09:47). The other consumers are within ±0.3 GB.
  So most of run 7's larger peak (24.7 against 22.9 GB) comes from the merge, through host textures. The run does not show
  whether those textures are the fix's added copies or the same textures made sooner.
- **T5 alone did not move the reset.** Run 7b reset at 1:21, earlier than runs 2–6 (1:40–1:58). Its peak private bytes
  (22.9 GB) are 1 GB above run 6's (21.9 GB). In both runs 7 and 7b the growth starts at about 0:43. In run 7 it turns
  into the burst at once; in run 7b it stays a slow climb until 1:10. Why run 7b still reset before runs 2–6 is not in the
  log. A warm file cache may play a part, since run 7b started right after run 7.
- **T5 behaves as built in both runs.** No parked lists, and the sweep destroys some lists.
- **Debug layer:** 8 × id 538 (T16.1), 10 × id 646 (T16.2), 8 × id 834, the teardown ids 255 and 274, 4 × id 971.
  1 × id 547 ("This API cannot be called on a closed command list") came after `RemoveDevice`, next to "a host command
  list did not close … device removed". It is a consequence of the removal, not a cause.

## Run 9: windows of private title memory in place (`VICTORY_INPLACE=1`)

This run checks whether the windows of the last step can stay in place, with no copy and no code change.
- **Setup:** same launcher and build as run 7 (`847c06b`), plus `VICTORY_INPLACE='1'`, output in `run9-inplace\`.
- **Failure:** the device went 1 min 41 s after start (16:46:57.2 UTC), in the same way: `DXGI_ERROR_DEVICE_RESET`, then "no host list for a state prelude; device removed".
- **Timing:** private bytes climbed slowly, 12.3 → 13.9 GB between 0:45 and 1:22 after start. Then came the burst: 13.9 → 22.9 GB in 11 s.

**In place: few.** The last line (16:46:50) reads `title memory in place: 124 windows 180 MB, 0 title buffers 0 MB`. On the same line, 949 windows were turned down as "view memory or not private memory committed whole". The host refused none, and no error 87 appeared. So the windows the burst asks for lie mostly in view memory (the page pool), which stage 1 turns down by design (`inplace.rs:65-75`).

| last memory line before the reset | run 7 | run 9 |
|---|---|---|
| host copies of title memory | 4,344 (2,665 MB) | 4,358 (2,750 MB) |
| of them windows outside buffers | 989 (1,676 MB) | 1,073 (1,870 MB) |
| host textures (VRAM) | 5,878 MB | 4,406 MB |
| shared buffers made so far | 4,941 (2,937 MB) | 4,863 (3,041 MB) |
| free RAM / left to commit (memory line) | — | 138 MB / 317 MB |

**System, from typeperf at 17:46:50 local:**
- commit: 41,746 MB of a limit that grew from 41,887 to 42,917 MB;
- available RAM: 297 MB;
- paging: up to ~217,000 pages/s;
- shared GPU memory: 6,342 MB;
- dedicated: 8,473 MB.

**Reading:**
- `VICTORY_INPLACE=1` does not reach the burst's windows, so no default switch removes them.
- The later reset (1:41, within the 1:40–1:58 of runs 2–6) comes with a later start of the burst. It cannot come from the 180 MB kept in place.
- T7.2's card-only variant (L48 of the task document) remains the lever for windows. Unlike stage 1, it would cover view memory too, since it reads title memory at the upload.

## Run 10: card-only windows (T7.2, `dab512f`)

- **Setup:** same launcher and conditions as run 7, built at `dab512f`, output in `run10-t72\`. The start log confirms the new default: `card_windows_mb=2048 card_only=true limited=true`.
- **Failure:** the device went 1 min 14 s after start (19:31:54.6 UTC), with `DXGI_ERROR_DEVICE_RESET` ("the hardware took an unreasonable amount of time"). Then came "a host command list did not close … device removed", the consequence already seen in run 7b.
- **Timing:** the burst started at about 0:58. Private bytes went 13.7 → 21.9 GB in 10 s, then stayed flat for ~6 s before the reset.

**T7.2 acts as built:**
- No window outside buffers has a RAM side on any memory line (run 7: 989, 1,676 MB at the reset).
- Card-only windows were 93 (148 MB) at the last memory line.
- The heap pass deferred slots over its 32 MiB budget in the High band (5 lines, up to 47,120 slots), so card-only windows now count in it.
- The last memory line came at 19:31:42, 12.5 s before the reset. No later line was written during the burst, so the card-only and upload figures at the peak are not in the log.

**System, from typeperf** (local; the device went at 20:31:54):

| local | committed MB | limit MB | free RAM MB | pages/s | our private MB | working set MB | shared GPU MB | VRAM MB |
|---|---|---|---|---|---|---|---|---|
| 20:31:38 | 33,136 | 41,887 | 2,153 | 0 | 13,668 | 9,417 | 1,739 | 4,769 |
| 20:31:42 | 37,257 | 41,887 | 419 | 4,543 | 17,741 | 10,436 | 2,710 | 7,416 |
| 20:31:44 | 38,996 | 41,887 | 347 | 42,092 | 19,412 | 7,311 | 3,605 | 7,952 |
| 20:31:48 | 41,617 | 41,887 | 1,051 | 188,577 | 21,936 | 5,319 | 4,621 | 9,113 |
| 20:31:54 | 41,630 | 42,917 | 2,806 | 0 | 21,936 | 5,330 | 4,623 | 9,113 |

| at the peak | run 7 | run 7b | run 10 |
|---|---|---|---|
| private bytes | 24.5 GB | 22.9 GB | 21.9 GB |
| shared GPU memory | 6,059 MB | 6,050 MB | 4,623 MB |
| VRAM | 9,812 MB | 8,532 MB | 9,113 MB |

**Reading:**
- T7.2 removed the RAM side of windows. At the peak, shared GPU memory is 1.4 GB lower than in run 7 and private bytes 2.6 GB lower. The burst still filled physical RAM: free RAM fell to 347 MB, paging peaked at ~226,000 pages/s, the commit reached its limit and the pagefile grew.
- The reset came 6 s after the burst ended, with private bytes flat and 2.8 GB of RAM free again, after Windows had trimmed the working set from 10.4 to 5.3 GB. Run 8S showed the same pattern. The removal text names a GPU timeout: plausibly GPU work stalled on paging, but this run cannot tell.
- What is left in physical RAM at the peak: private bytes minus VRAM minus shared GPU memory is ~8.2 GB (run 7: ~8.6 GB), plus shared GPU memory at 4.6 GB. The remaining shared GPU memory holds:
  - the RAM sides of card copies of whole buffers (T9);
  - upload buffers (1,342 MB made by the last line; T13.1);
  - shared buffers and staging.

## Run 11: ReBAR on, windows in card memory the CPU maps

- **Setup:** ReBAR turned on in the BIOS. Same build (`dab512f`) and launcher as run 10, plus `VICTORY_WINDOWS_BAR_MB='2048'`; output in `run11-rebar\`. The start log now reads `card memory the CPU maps supported=true` (run 10: `false`).
- **Failure:** the device went 1 min 28.9 s after start (19:42:38.9 UTC), with the same `DXGI_ERROR_DEVICE_RESET` and "host command list did not close". That is 15 s later than run 10; run 7 and 7b differed by 15 s too.
- **Windows:** the last memory line (6.9 s before the reset) counts 1,015 windows (1,782 MB) among host copies of title memory and no card-only window. No counter of its own shows windows in mapped card memory; that they lie there is inferred from the VRAM and shared memory below.

**System, from typeperf.** The game started 5 s later in the samples than in run 10, so the rows are aligned on game time:

| game time | run 10 free RAM MB | run 11 free RAM MB | run 10 shared GPU MB | run 11 shared GPU MB | run 10 VRAM MB | run 11 VRAM MB |
|---|---|---|---|---|---|---|
| run 10 burst start (run 10 t=58, run 11 t=63) | 1,818 | 1,928 | 1,919 | 1,567 | 5,832 | 4,595 |
| run 10 peak (t=66 / 71) | 1,051 | 85 | 4,621 | 3,051 | 9,113 | 9,835 |
| run 10 reset (t=72 / 77) | 2,806 | 1,043 | 4,623 | 3,934 | 9,113 | 11,115 |
| run 11 peak (— / 83) | — | 403 | — | 4,628 | — | 12,751 |

| at the peak | run 10 | run 11 |
|---|---|---|
| private bytes | 21.9 GB | 26.4 GB |
| working set | 10.7 GB | 11.6 GB |
| shared GPU memory | 4,623 MB | 4,628 MB |
| VRAM | 9,113 MB | 12,751 MB (82 % of 15,569) |
| least free RAM | 9 MB | 28 MB |
| most pages/s | 226,346 | 245,893 |

**Reading:**
- At the game time of run 10's peak, shared GPU memory is 1.6 GB lower (3,051 against 4,621 MB) and VRAM 0.7 GB higher. Free RAM, though, is lower (85 against 1,051 MB). The title got further into loading: the burst lasted ~20 s instead of ~8, with free RAM under ~600 MB for ~18 s.
- Physical RAM still ran out, the commit reached its limit, the pagefile grew, and the reset came as before. ReBAR is a lever (T6.2), not a fix.

## Run 12: wave 1 (`c8c0c18`)

- **Setup:** same launcher and conditions as run 10, built at `c8c0c18`; output in `run12-wave1\`. The start lines confirm the new defaults: `windows_bar_mb=2048 supported=true limited=true` and, for title buffers, `card_only=true`.
- **Failure:** the device went 1 min 12.6 s after start (22:11:54.6 UTC), with `DXGI_ERROR_DEVICE_RESET`, then "no host list for a state prelude; device removed".
- **Debug layer:**
  - id 538: 0 (run 11: 16); id 646: 0 (16); no id 527. T16.1 and T16.2 hold on a real run.
  - id 971 ("the library does not have a pipeline stored"): 58 warnings, all in the last 10 s. Run 11 ended in a device reset with no exit save, so its burst's pipelines were not in the library (T12.1's advisory A4); they are made again.
  - "Kernel memory failure" appears 13 times, as in runs 10 (16) and 11 (7).
- **Last memory line** (22:11:51.7, 3 s before the reset):
  - host copies of title memory: 4,614 alive, 2,984 MB, of them 1,203 windows (2,004 MB) in card memory the CPU maps;
  - card-only windows: 0;
  - title buffers on the card alone (T9): 8, 82 MB.

**System, from typeperf**, aligned on the first sample with private bytes over 1 GB:

| t (s) | run 10 free RAM MB | run 11 | run 12 | run 10 private MB | run 11 | run 12 |
|---|---|---|---|---|---|---|
| 40 | 4,091 | 3,776 | 4,545 | 12,060 | 12,166 | 11,843 |
| 50 | 1,663 | 3,793 | 182 | 13,215 | 12,127 | 15,447 |
| 56 | 2,151 | 1,364 | 617 | 13,668 | 13,324 | 21,809 |
| 62 | 378 | 344 | 460 | 19,933 | 15,691 | 25,745 |
| 66 | 1,478 | 28 | 3,255 (reset) | 21,936 | 21,831 | 20,373 |

| at the peak | run 10 | run 11 | run 12 |
|---|---|---|---|
| least free RAM | 9 MB | 28 MB | 182 MB |
| private bytes | 21.9 GB | 26.4 GB | 26.0 GB |
| working set | 10.7 GB | 11.6 GB | 11.3 GB |
| shared GPU memory | 4,623 MB | 4,628 MB | 4,549 MB |
| VRAM | 9,113 MB | 12,751 MB | 12,808 MB |
| most pages/s | 226,346 | 245,893 | 309,165 |

**Reading:**
- The burst came about 5 s earlier than in run 10 and 13 s earlier than in run 11, and rose faster: private bytes went from 12.8 to 25.7 GB in about 17 s.
- Free RAM never quite reached zero (least 182 MB), but paging peaked higher, and the reset came at the same point.
- T9 covered only 8 title buffers (82 MB) at the end: most of the burst's large buffers are written by shaders and keep their RAM side.
- What fills physical RAM at the peak: a working set of about 11 GB plus about 4.5 GB of shared GPU memory. The wave's levers take off hundreds of MB; the burst asks for several GB within seconds.

## Run 13: Series S, no mapped windows, ray tracing off (`c8c0c18`)

- **Setup:** run 12's launcher and build, with a copy of `scripts\play.ps1` that adds `--console series-s`, plus `VICTORY_WINDOWS_BAR_MB='0'` and no `-RayTracing`. Output in `run13-series-s-nobar\`. The start lines show `console Xbox Series S` and `windows_bar_mb=0 supported=true limited=true`. ReBAR stays on in the firmware.
- **Failure:** the device went 1 min 11.1 s after start (22:25:29.1 UTC), with `DXGI_ERROR_DEVICE_RESET`, then "a host command list did not close". Run 8S (Series S at `847c06b`) went at 1 min 15 s, run 12 at 1 min 12.6 s.
- **Debug layer:** id 538, 527 and 646: 0. id 971: 87 (run 12 also ended in a reset with no exit save). id 547 once, after the removal. "Kernel memory failure" 7 times.
- **Last memory line** (22:25:24.0, 5 s before the reset): 21,438 MB private, 358 MB of the PC free; host copies of title memory 3,407 alive (761 MB), no mapped windows; windows on the card alone (T7.2) 1,127 alive (1,915 MB). With the mapped windows off, the windows went to the card alone instead.

**System, from typeperf**, all three runs from the same script, aligned on the first sample with private bytes over 1 GB (these differ slightly from run 12's table above, which used other samples):

| t (s) | run 8S free RAM MB | run 12 | run 13 | run 8S private MB | run 12 | run 13 |
|---|---|---|---|---|---|---|
| 40 | 4,365 | 4,548 | 4,477 | 9,461 | 11,840 | 9,163 |
| 50 | 177 | 422 | 1,858 | 12,834 | 14,447 | 10,656 |
| 56 | 252 | 517 | 989 | 18,934 | 21,269 | 15,122 |
| 60 | 55 | 596 | 44 | 20,364 | 23,253 | 18,814 |
| 66 | 2,094 | 2,088 | 749 | 21,909 | 24,117 | 22,069 |

| at the peak | run 8S | run 12 | run 13 |
|---|---|---|---|
| least free RAM | 9 MB | 182 MB | 3 MB |
| private bytes | 21.6 GB | 25.4 GB | 21.6 GB |
| working set | 10.7 GB | 11.1 GB | 10.3 GB |
| shared GPU memory | 6,724 MB | 4,549 MB | 4,286 MB |
| VRAM | 7,548 MB | 12,808 MB | 10,195 MB |
| most pages/s | 146,451 | 309,165 | 206,915 |

**Reading:**
- The Series S profile lowers what the title holds before the burst (9.2 GB private against 11.8 GB at 40 s) and the peak (21.6 GB against 25.4 GB). The burst starts a few seconds later and rises more slowly.
- It still fills RAM: free RAM falls to 3 MB, and the reset comes at the same point as runs 8S and 12. Neither the profile nor the mapped windows decide the reset. The burst does.
- Ray tracing was off in every run since run 1, so it was never part of the cause. None of the three settings is a way around the reset. That leaves pacing the burst (the safety valve, L74).

## Run 14: the pressure trace, the GPU heartbeat and the process band (`e776763`, 2026-11-28)

- **Setup:** run 12's script and conditions (Series X, `-LowRam`, debug layer, DRED, typeperf), built at `e776763`. Output in `run14-wave-a\`. 11.1 GB of RAM free at the start, no game running. The trace, the heartbeat and the band are on by default; none of them brakes anything.
- **Failure:** `RemoveDevice` read at 14:24:56.58 UTC, 1 min 14.6 s after start (run 12: 1 min 12.6 s), `DXGI_ERROR_DEVICE_RESET`, "on a different Device Context". The loss line: the submitting thread had been between submissions for 2,347 ms, with nothing of ours on the card; three compute pipeline makes had been running for 3.5–7.2 s. "Kernel memory failure" 7 times.
- **The trace:** 268 lines, the largest gap 253 ms, so no gap through the burst.
- **The GPU heartbeat never stalled.** Its largest beat was 23.3 ms (at 63 s); at 74.5 s, a tenth of a second before the removal was read, a beat took 0.3 ms. No slow line, no "device is gone" line. Our copy queue ran normally up to the loss. So the card's copy engine was not held up by paging before the loss. That does not rule out a hang on another engine or in another process's context.
- **The process band:**
  - Calm at 7.6 s; Watch at 9.7 s.
  - High at 48.9 s, through the projection (3.2 GB free, 1.9 GB projected), then nine changes between High and Watch in 1.4 s while the projection hovered around 2 GiB (the trend has no exit margin).
  - Floor at 55.3 s (1,021 MB free), to the end: 19 s.
- **Commit, from typeperf** (local times are UTC + 1 h):

| UTC | committed MB | limit MB | headroom MB | free MB | pages/s |
|---|---|---|---|---|---|
| 14:24:30 (burst start) | 30,907 | 41,887 | 10,981 | 3,637 | 14,944 |
| 14:24:41 | 36,727 | 41,887 | 5,160 | 49 | 32,481 |
| 14:24:44 | 40,327 | 41,887 | 1,560 | 180 | 133,338 |
| 14:24:46 | 41,602 | 41,887 | **285** | 275 | 33,375 |
| 14:24:47 | 42,009 | 42,918 | 909 | 160 | 43,959 |
| 14:24:51 | 44,672 | 44,990 | 318 | 399 | 13,586 |
| 14:24:54 | 46,094 | 47,053 | 958 | 63 | 184,674 |
| 14:24:56 (loss) | 45,553 | 47,053 | 1,500 | 1,628 | 96,898 |

  From 14:24:46 to the loss (10 s), the pagefile grows in steps of about 1 GB (limit 41,887 → 47,053 MB) just behind the commit, and headroom stays between 285 and 1,529 MB. The trace's own low point: 121 MB left to commit.
- **What the burst made** (trace totals, 49–74 s unless noted):
  - DirectStorage 5,688 MB in the run, 746 MB in the burst's first second and 300–470 MB/s through 58 s, then less. It streams during the burst.
  - Host textures 6,302 MB made; alive 1,101 → 6,136 MB; up to 858 MB in one second (61 s).
  - Textures picked by index: 2,291 MB staged, up to 405 MB/s.
  - Window and buffer copies: 2,417 MB made; alive 2 → 3,335 MB, mostly from 59 s.
  - Upload buffers: 3,020 MB made, but only 237 MB of list scratch and 16 MB of other uploads alive at the end.
  - Pipelines: 1,158 early and 560 slow, all made between 35 and 45 s, before the burst; in the burst only 61 requested ones.
  - Host lists alive 754 → 1,347.
  - Private bytes 11.8 → 26.6 GB; the working set peaks at 12.5 GB at 62 s, then the system trims it to 2.9–4.7 GB; page faults up to 418,000 a second.

**Reading:**
- The burst is the same as in runs 10–13, and wave A changed nothing, as expected: it measures, it does not brake.
- The heartbeat says the card was not stalled on paging up to the loss, at least on the copy engine. What the run does show at the loss is commit at its limit: headroom under 1.6 GB for 12 s and down to 285 MB, the pagefile growing 5.2 GB in 1 GB steps behind it, and 7 kernel memory failures in the debug layer. Commit exhaustion, rather than a paging stall, becomes the leading hypothesis (not proven).
- Producers to brake, by the data: host textures and picked textures (T17.5), DirectStorage (T17.8), copies (T17.6, T17.10), lists in the air (T17.9). Early and slow pipelines are idle in the burst (T17.4 has nothing to hold), and upload buffers alive are small (T17.7 has little to free).

## Run 15: a fixed, larger pagefile (D6, `e776763`, 2026-11-28)

- **Setup:** run 14's script, build and conditions. Output in `run15-pagefile\`. The user set `C:\pagefile.sys` to a fixed 40,960 MB (initial = maximum, `AutomaticManagedPagefile` False) and rebooted. 11.2 GB of RAM free at the start, no game running. Commit limit 57,247 MB (run 14: 41,887 MB at the start).
- **Failure:** `RemoveDevice` read at 14:39:34.71 UTC, 1 min 11.7 s after start (run 14: 1 min 14.6 s), `DXGI_ERROR_DEVICE_RESET`, "on a different Device Context". The loss line: the submitting thread had been preparing a submission of 40 lists for 4,577 ms, with nothing of ours on the card; four compute pipeline makes had been running for 5.1–5.5 s. "Kernel memory failure" 3 times. The System event log has no TDR event for the window.
- **Commit never ran short.** The limit stayed at 57,247 MB for the whole run, so the pagefile never grew. Least headroom 14,560 MB (typeperf), 14,505 MB (trace); at most 42,687 MB committed.
- **Physical RAM ran out as before:** least free 10 MB (typeperf), 14 MB (trace); under 600 MB free for 11 s; paging peak 249,382 pages/s (typeperf).
- **The trace:** 269 lines, the largest gap 256 ms.
- **The GPU heartbeat stalled.** Beats stayed at or under 2.8 ms through the burst (the largest at 63.3 s). The last one completed at about 67.2 s. The next never completed: "GPU heartbeat off: the device is gone; the last heartbeat waited 4505 ms". From 67.3 s the trace shows no new bytes from any producer, video memory frozen at 12,181 MB and 1,375 host lists. So our copy queue stopped completing about 4.5 s before the removal was read. In run 14 it ran up to the loss.
- **The process band:** Calm at 4.2 s; Watch at 6.2 s; High at 45.3 s, then four changes between High and Watch to 47.2 s; Floor at 53.0 s to 69.6 s (16.6 s); then High, Watch and High during the stall, while the system trimmed the working set (8.7 → 6.4 GB) and free RAM rose (235 → 2,849 MB).
- **Commit, from typeperf** (local times are UTC + 1 h):

| UTC | committed MB | limit MB | headroom MB | free MB | pages/s |
|---|---|---|---|---|---|
| 14:39:07 (burst start) | 27,462 | 57,247 | 29,785 | 3,957 | 3,088 |
| 14:39:16 | 30,145 | 57,247 | 27,103 | 816 | 27,282 |
| 14:39:25 | 38,696 | 57,247 | 18,551 | **10** | 75,710 |
| 14:39:28 | 40,840 | 57,247 | 16,407 | 1,056 | **249,382** |
| 14:39:30 | 42,687 | 57,247 | **14,560** | 272 | 37,126 |
| 14:39:34 (loss) | 42,358 | 57,247 | 14,889 | 2,719 | 197,502 |

- **What the burst made** (trace totals): the same as run 14. DirectStorage 5,697 MB in the run; host textures 6,221 MB made, alive 1,101 → 6,076 MB; picked textures 2,150 MB; copies 2,346 MB, alive to 3,124 MB; upload buffers 3,147 MB made, 257 MB alive; early (1,156) and slow (560) pipelines all made at 31–41 s, before the burst; private bytes 11.7 → 26.7 GB.

**Reading:**
- The extra commit did not move the reset: 14.5 GB of commit were left at the loss and the reset came at the same point. Commit exhaustion is not the trigger, and the kernel memory failures do not come from commit.
- What every reset shares is physical RAM at its end: free RAM between 10 and about 400 MB for 11–15 s before the loss, with paging near 250,000 pages a second. Physical RAM exhaustion during the burst is the leading hypothesis again, as run 5 read it (not proven).
- The heartbeat stall fits a hang that TDR detects after its 2 s default timeout, then recovers. Where the hang is stays unknown.
- For T17, the brakes act on free RAM and the working set (the High and Floor bands), which is what runs out. D6 is done; the pagefile setting is the user's to restore.

## Run 16: the brakes of T17 wave B (`c810935`, 2026-11-28)

- **Setup:** run 15's script and conditions (the pagefile still fixed at 40,960 MB, so only the brakes change), built at `c810935`. Output in `run16-wave-b\`. 11.3 GB free at the start, no game running.
- **Failure:** `RemoveDevice` read at 16:48:53.27 UTC, 1 min 38.0 s after start, `DXGI_ERROR_DEVICE_RESET`, "on a different Device Context". The submitting thread had been preparing a submission of 23 lists for 2,433 ms; no pipeline make was running. The heartbeat's last beat waited 2,362 ms, so the stall began at about 95.7 s.
- **Later, but at the same point of the burst:** the burst started at about 72 s (run 15: about 44 s). From the band's first High to the loss: 25.4 s (run 15: 26.4 s).
- **Physical RAM:** least free 3 MB (trace), 133 MB (typeperf); under 600 MB for 7 s (run 15: 11 s); paging peak 209,317 pages/s (run 15: 249,382). Commit headroom never under 21.4 GB.
- **The brakes acted:**
  - the band: Floor from 82.6 s to the end (15.4 s); one change from High to Watch at a projected 2,580 MB, then High (run 14: nine changes in 1.4 s);
  - T17.10: the floor stall line at Floor's start; T17.5: the Floor line of textures picked by index; T17.6: four deferred lines, all `budget_mb=0`;
  - T17.9: 16 lists in the air, 43–48 ms a frame waiting for them, no give-up line;
  - T17.8: DirectStorage 48–101 MB/s in Floor (300–600 MB/s in run 15's burst).
  - The three bakes ran at 74.4–77.3 s, in High, not in Floor.
- **What the burst made, against run 15:**

| | run 15 | run 16 |
|---|---|---|
| textures picked by index | 2,150 MB | 997 MB |
| host textures made | 6,221 MB | 4,226 MB |
| window and buffer copies | 2,346 MB | 1,180 MB |
| upload buffers | 3,147 MB | 1,800 MB |
| DirectStorage | 5,697 MB | 4,523 MB |
| peak private bytes | 26.7 GB | 19.9 GB |
| peak video memory | 12.2 GB | 7.4 GB |
| peak shared GPU memory | 4.5 GB | 3.5 GB |

- **The last wave, in Floor:** at 89.6–91.6 s host textures +443 and +873 MB, copies +424 and +460 MB and uploads +513 MB in two seconds, page faults up to 330,000 in 250 ms, private bytes +5.6 GB in 6 s, free RAM 148–492 MB, host lists 766 → 1,569. These are host textures the title's draws bind (never held by T17.5) and draw-time copies, which T17.10 slows by at most 500 ms a second per thread. The heartbeat stalled about 6 s into that wave.
- **Frame time while loading:** 33 ms until the burst, 229 ms/frame at about 79 s, 782 ms/frame at about 92 s.

**Reading:**
- The brakes work as built: the burst makes 20–55 % less, comes later, and spends less time under 600 MB, and the band no longer flaps. They do not prevent the loss, which still comes a few seconds after free RAM nears zero.
- What is left is the draw-time path: textures and copies the title's draws need at once, which no brake refuses.
- Physical RAM exhaustion stays the leading hypothesis. The heartbeat stall (2.4 s here, 4.5 s in run 15) fits a GPU waiting on paging that TDR ends after its 2 s default; a higher TdrDelay (D5) tests that directly.

## Run 17: the Series S profile with the brakes (D1, `c810935`, 2026-11-28)

- **Setup:** run 16's script and conditions, plus `--console series-s` (run 13's copy of `scripts\play.ps1`, which has not changed since `c8c0c18`). `VICTORY_WINDOWS_BAR_MB` is not set, as in run 16. Output in `run17-series-s-brakes\`. The log confirms `Console Xbox Series S`.
- **Failure:** `RemoveDevice` read at 19:23:32.07 UTC, 1 min 38.0 s after start, as in run 16; `DXGI_ERROR_DEVICE_RESET`, "on a different Device Context". The heartbeat's last beat waited 3,087 ms, so the card stopped completing work at about 95.0 s. Unlike runs 15 and 16, the submitting thread was not stuck: it had been preparing a submission of 30 lists for 0.5 ms, with one submission in the air (its first list: dispatch 8x8x4, compute `0fc1b11eb36efdb2`). A pipeline make (`cf9885034b6cec5d…`, compute) had been running for 84 s, since the library miss at 13.8 s; other runs also show a make running at the loss, each with a different hash.
- **The band:** first High at 69.3 s (run 16: 72.6 s), one change down to Watch for 150 ms, Floor from 78.9 s to the end (19.1 s). From the first High to the loss: 28.7 s (run 16: 25.4 s).
- **Physical RAM:** least free 109 MB (trace), 314 MB (typeperf; run 16: 133); under 600 MB for 5 s (run 16: 7 s); paging peak 161,956 pages/s (run 16: 209,317). Commit headroom never under 25.0 GB.
- **What the burst made, against run 16:**

| | run 16 | run 17 |
|---|---|---|
| textures picked by index | 997 MB | 1,214 MB |
| host textures made | 4,226 MB | 3,570 MB |
| window and buffer copies | 1,180 MB | 1,151 MB |
| upload buffers | 1,800 MB | 1,734 MB |
| DirectStorage | 4,523 MB | 4,846 MB |
| peak private bytes (trace) | 19.9 GB | 19.4 GB |
| peak video memory | 7.4 GB | 7.7 GB |
| peak shared GPU memory | 3.5 GB | 3.7 GB |

- **The last wave, in Floor:** at 82–86 s host textures +422, +263 and +280 MB, copies +339 and +269 MB, uploads up to +317 MB a second; at 88–94 s private bytes +2.6 GB, page faults up to 225,000 in 250 ms, free RAM 109–1,022 MB; host lists 774 → 1,482.
- **The last three seconds:** after 95 s nothing was made (no textures, copies, uploads or DirectStorage reads). Free RAM climbed from 268 to 1,335 MB and page faults fell to about 700 in 250 ms. The card did not come back.

**Reading:**
- With the brakes on, the Series S profile changes almost nothing: peak private bytes 0.5 GB lower, the same draw-time wave, and the loss at the same time to the tenth of a second.
- The loss lines up with how far loading has got more than with how low free RAM goes. Run 17 never went as low as run 16 (314 against 133 MB on typeperf), and the card stayed hung for about 2.5 s while free RAM grew and paging calmed.
- That weakens a plain CPU paging stall as the whole story. It fits two readings that this run cannot tell apart: a stall in the card's own memory work (the video memory manager making heaps resident, which the process page-fault count does not show), or a real GPU hang at a certain point of loading. A higher TdrDelay (D5) tells them apart: a stall survives it, a hang does not.

## Run 18: a higher TdrDelay (D5, `c810935`, 2026-11-28)

- **Setup:** run 16's script and conditions; only `TdrDelay` changes, set to 10 s (`0xa`) by the user under `HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers`, then a reboot. The log reads it: `victory_gpu::tdr: ... delay=10`. Output in `run18-tdr10\`. 10.9 GB free at the start, no game running.
- **Failure:** `RemoveDevice` read at 20:10:28.23 UTC, 1 min 32.2 s after start (run 16: 1 min 38.0 s), `DXGI_ERROR_DEVICE_RESET`, "on a different Device Context".
- **The gap did not grow:** the heartbeat's last beat waited 2,986 ms, so the card stopped at about 89.2 s. With the 2 s default, runs 15–17 waited 4.5, 2.4 and 3.1 s.
- **No engine was stuck for 10 s:** our main queue was finishing work until about 89 s. The frame account at 88.4 s reset its lists, and the sweep let go of staging buffers no list held 3.2 s before the loss.
- **At the loss:** the submitting thread was not stuck (2 lists for 0.8 ms, one submission in the air). The same pipeline make as in run 17 was running: `cf9885034b6cec5d…` (compute `39f0e9aeb156a61c`), for 85.9 s since its library miss at 6.4 s (run 17: 84.3 s). Run 16 had no make running at the loss.
- **The band:** a first High at 55.7 s for 200 ms, High again from 67.1 s, then Floor at 70.8 s and from 74.7 s to 90.9 s. From the second High to the loss: 25.1 s (run 16: 25.4 s).
- **Physical RAM:** least free 10 MB (trace), 15 MB (typeperf; run 16: 133); under 600 MB for 11 s (run 16: 7 s); paging peak 214,623 pages/s (run 16: 209,317). Commit headroom never under 16.1 GB.
- **What the burst made, against run 16:**

| | run 16 | run 18 |
|---|---|---|
| textures picked by index | 997 MB | 1,668 MB |
| host textures made | 4,226 MB | 5,596 MB |
| window and buffer copies | 1,180 MB | 1,585 MB |
| upload buffers | 1,800 MB | 2,528 MB |
| DirectStorage | 4,523 MB | 5,135 MB |
| peak private bytes (trace) | 19.9 GB | 24.7 GB |
| peak video memory | 7.4 GB | 10.2 GB |
| peak shared GPU memory | 3.5 GB | 3.9 GB |

- Same build and settings as run 16, yet this burst started about 7 s earlier (about 65 s against 72 s) and made more; the logs do not say why.
- **The last three seconds:** after about 89.4 s nothing was made; free RAM climbed from 408 to 2,094 MB (trace). The card did not come back.
- **Gaps, as before:** the System event log has no display event for the window (no 4101), and `C:\Windows\LiveKernelReports` needs admin.

**Reading:**
- The reset does not wait for `TdrDelay`. The card stopped about 3 s before the loss, the same gap as with the 2 s default, and no engine had been stuck for 10 s.
- So this is not a stall on paging that more time would let finish (D5: "if it comes at the same time, the cause is something else").
- It points to a reset the driver makes on its own, for a hang or a fault it detects at a point of loading. That fits the "different Device Context" text in every run and the missing 4101 event, but it is not proven. The kernel's own report in `LiveKernelReports` (admin) would say.
- The loss still lines up with how far loading has got: 25.1 s after the sustained High, against 25.4 s in run 16.
- The user restores `TdrDelay` (D5: data, not a fix).

**Kernel reports (read after run 18, with admin):**
- **No run left a kernel dump.** `C:\Windows\LiveKernelReports` and the kernel WER reports since 2026-11-27 hold 0x141 (`VIDEO_ENGINE_TIMEOUT_DETECTED`, a real TDR) at 2026-11-27 10:36:01 UTC and 2026-11-28 12:51:48 UTC, 0x1B0 at 10:46:00, and 0x1A8 with 0x1B8 at 10:55:55 (2026-11-27). None falls in a run.
- Throttling does not explain it: runs 1–4 came more than three weeks after the previous 0x141 dump (2026-11-01), and run 18 came on a fresh boot. A TDR on this PC writes a 0x141 dump; our resets do not.
- **"Kernel memory failure" is a failed `Map`.** Debug-layer id 834 is `D3D12_MESSAGE_ID_MAP_OUTOFMEMORY_RETURN` (`d3d12sdklayers.h`, SDK 10.0.26100): an `ID3D12Resource::Map` returned `E_OUTOFMEMORY`. Runs 16–18 queue three right before the removal message; run 3 stored four in the 3.7 s before the reset.
- **Reading:** the reset is not a TDR timeout (no dump, and run 18's gap does not follow `TdrDelay`). What precedes it every time is the kernel failing to map memory for the CPU. That points to a reset after the graphics kernel runs out of memory to page with: physical RAM, not commit (run 15) and not GPU time (run 18). Not proven: our log does not say which `Map` fails or when.
- The copies and the listing are in `kernel-reports\` in the runs folder (`copy-kernel-reports.ps1`).

## Not the cause (ruled out from the logs and code)

- `pipeline library: made ... (the library did not load it: Parametro non corretto. (0x80070057))`: the miss path of
  `ID3D12PipelineLibrary::Load*Pipeline`, which returns `E_INVALIDARG` when the name is not in the library
  (`pipeline/library.rs:564`). The library was empty on the first run.
- `VICTORY_RELAY=1` in the failure text is a fixed label for the relay's first stage (`host.rs:2765`, `host.rs:5275`),
  not the active setting. `play.ps1` sets `VICTORY_RELAY=2`.
- Malware: the dump and our run were checked (no child processes, no network, no persistence changes).

## Next steps for the clean session

Confirm first (no code changes):

- **E1** Re-run run 2 with an external 1 s sampler and line up the reset with system commit:
  `typeperf "\Memory\Committed Bytes" "\Memory\Commit Limit" "\Memory\Available MBytes" "\GPU Adapter Memory(*)\Shared Usage" -si 1 -o <file>.csv`.
- **E2** Give commit room and see whether the reset moves or disappears: a larger fixed pagefile (admin and reboot,
  the user's decision), or close other applications. If the reset disappears with more commit, the hypothesis holds.
- **E3** Lower the burst: `-More @{VICTORY_PIPELINE_WORKERS='4'}` (`pipeline/make.rs:402`), and separately
  `--console series-s` (less title memory; the bundled launcher used it). Each one alone, same scene.
- **E4** Install "Graphics Tools" (Settings → Optional features, admin) and re-run with `VICTORY_D3D12_DEBUG=1`, so the
  debug layer names a bad command if there is one.

Then fix, mapped to the feature's open tasks:

- Why `let_go_idle` (`shadow.rs:3066`) let go of 0 windows while 3.4 GB were alive. Its doc lists what keeps a copy:
  lists not yet reset, heap passes, comparisons, descriptor slots (`HostHeap::kept`). With 657 buried lists, the holders
  are the first thing to measure. Related: T5.1, T5.2 (release host lists), T6.4.
- Window copies twice the size of what was asked (1,639 MB between bounds): check `VICTORY_WINDOW_KB=1024` /
  `VICTORY_WINDOW_TAILS=1` defaults from T6.3 under this load.
- Allocator growth (`private bytes grew 8515 MB while lists were made`): T5.1–T5.4.
- Upload and shared buffers (2.5 GB + 4.8 GB made): T13.1, T5.4.
- Workers during cold-cache bursts: T4.1 (pipeline workers 10 → 4–6), T4.2 (DirectStorage 16).
- A safety valve: when commit headroom falls below a floor, slow the title's streaming or the pipeline workers instead of
  allocating into the reset. `ram_band` already reads commit headroom (`host.rs:442`); check what acts on it during a burst.

## Files

Logs are copied outside the repository (the session scratchpad is temporary):

- `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\run1-release-lowram.log`
- `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\run2-diag-lowram-dred.log` (memory lines: `victory_gpu::copystat`)
- `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\crashes.log` (copy of the title's `crashes.log`)
- `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\run1-process-watch.txt` (process, network and persistence watch of run 1)
- `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\run3-diag-lowram-debuglayer-dred.log` (debug layer messages: `D3D12:`)
- `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\run3-typeperf-system.csv`, `run3-typeperf-counters.txt` and
  `run3.sh` (the sampler and launcher). On this Italian Windows, typeperf drops English `\Memory\...` names without
  saying so. The localized names are in the counters file. The process counters it took read 0, so use VIctory's own lines.
- `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\run4-diag-lowram-debuglayer-dred-appsclosed.log` and
  `run4-typeperf-system.csv` (here the process columns are filled).
- `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\run5-diag-t41-t42-t65-appsclosed.log` (window holders:
  `memory, window holders:`) and `run5-typeperf-system.csv`.
- `%LOCALAPPDATA%\victory\crash-reports\2026-11-27-device-reset\run6-diag-t66-t67-appsclosed.log` and `run6-typeperf-system.csv`.

Gaps: the System event log returned no events for the window (no TDR 4101 entry was seen). `C:\Windows\LiveKernelReports`
was read after run 18 with admin: no run left a dump (see [Run 18](#run-18-a-higher-tdrdelay-d5-c810935-2026-11-28)).
