<p align="center">
  <img src="https://capsule-render.vercel.app/api?type=waving&height=220&color=0:1a0505,55:b3001b,100:ff6a00&text=VIctory16r16vr&fontColor=ffffff&fontSize=64&fontAlignY=36&desc=16%20GB%20of%20RAM%20%C2%B7%2016%20GB%20of%20VRAM%20%C2%B7%20porting%2C%20not%20emulating&descAlignY=58&descSize=18&animation=fadeIn" alt="VIctory16r16vr: 16 GB of RAM, 16 GB of VRAM, porting, not emulating" width="100%">
</p>

<p align="center">
  <img src="https://readme-typing-svg.demolab.com?font=JetBrains+Mono&weight=600&size=20&duration=2800&pause=900&color=FF6A00&center=true&vCenter=true&width=640&lines=Porting%2C+not+emulating.;Fit+a+Series+X+run+in+16+GB+of+RAM.;Next+stop%3A+33+ms+a+frame.;Shaders+translated+ahead+of+time." alt="Porting, not emulating. Fit a Series X run in 16 GB of RAM. Next stop: 33 ms a frame. Shaders translated ahead of time.">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/RAM-16%20GB-B3001B?style=for-the-badge&labelColor=1a1a1a" alt="RAM: 16 GB">
  <img src="https://img.shields.io/badge/VRAM-16%20GB-D7261E?style=for-the-badge&labelColor=1a1a1a" alt="VRAM: 16 GB">
  <img src="https://img.shields.io/badge/target-30%20fps%2B-FF6A00?style=for-the-badge&labelColor=1a1a1a" alt="Target: 30 fps or more">
  <img src="https://img.shields.io/badge/ray%20tracing-off%20by%20default-FFB000?style=for-the-badge&labelColor=1a1a1a" alt="Ray tracing: off by default">
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-pinned%20toolchain-3a3a3a?style=flat-square&logo=rust&logoColor=white&labelColor=1a1a1a" alt="Rust, pinned toolchain">
  <img src="https://img.shields.io/badge/Direct3D%2012-SM%206.6%20%2B%20mesh%20shaders-3a3a3a?style=flat-square&labelColor=1a1a1a" alt="Direct3D 12, shader model 6.6 and mesh shaders">
  <img src="https://img.shields.io/badge/Windows%2010%20%2F%2011-x64%20%2B%20AVX2-3a3a3a?style=flat-square&labelColor=1a1a1a" alt="Windows 10 or 11, x64 with AVX2">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-GPL--3.0--or--later-3a3a3a?style=flat-square&labelColor=1a1a1a" alt="License: GPL-3.0-or-later"></a>
  <img src="https://img.shields.io/badge/game%20files-none%20in%20here-3a3a3a?style=flat-square&labelColor=1a1a1a" alt="Game files: none in here">
</p>

<p align="center">
  <img src="https://img.shields.io/github/last-commit/iFrosty-tech/VIctory16r16vr?style=flat-square&color=FF6A00&labelColor=1a1a1a" alt="Last commit">
  <img src="https://img.shields.io/github/repo-size/iFrosty-tech/VIctory16r16vr?style=flat-square&color=FF6A00&labelColor=1a1a1a" alt="Repository size">
  <img src="https://img.shields.io/github/stars/iFrosty-tech/VIctory16r16vr?style=flat-square&color=FF6A00&labelColor=1a1a1a" alt="Stars">
  <a href="docs/memory.md"><img src="https://img.shields.io/badge/download%20more-RAM-B3001B?style=flat-square&labelColor=1a1a1a" alt="Download more RAM (we can't, so we measure it)"></a>
  <img src="https://img.shields.io/badge/works-on%20my%20machine%E2%84%A2-FFB000?style=flat-square&labelColor=1a1a1a" alt="Works on my machine">
</p>

---

**VIctory16r16vr** is a fork of [VIctory](https://github.com/Marvisak/VIctory), a
compatibility layer that runs an Xbox Series title natively on Windows from files
the user supplies. It builds on
[VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX), which ported the
title's renderer on an RX 7900 XTX. This fork has one job: make that title
playable on a PC with **16 GB of RAM and a 16 GB card**.

> [!IMPORTANT]
> **This repository contains no game files, code or assets.** You need your own
> copy of the game. It is not affiliated with or endorsed by the game's developer
> or publisher.

## The goal

**A stable 30 fps or more without ray tracing on a 16 GB PC, then as high a frame
rate and as low frame times as the PC allows.**

The way there is **porting, not emulating**: patching the title's renderer so it
behaves the way a PC renderer does, rather than having the layer watch and copy
the console's shared memory every frame. Shaders are translated ahead of time
into a versioned store that is kept between builds. Ray tracing stays optional
and off by default. The picture comes after the frame rate: texture pop-in and
lighting that is too bright or too dark when walking indoors are next in line.

## Where it stands (2026-12-01)

Two PCs, both on Windows 11, the Series X profile and ray tracing off. The RX
7900 XTX numbers are VIctory-7900XTX's, measured on its PC.

| | VIctory-7900XTX's PC | Target PC (the point of this repo) |
|---|---|---|
| CPU | Intel i9-12900K | Intel i9-9900K |
| RAM | 64 GB | **16 GB** |
| GPU | Radeon RX 7900 XTX | Radeon **RX 6800 16 GB** |
| State | Runs: city street at about 53 ms a frame (about 19 fps), about 35 GB of private memory | **Loads and plays**: about 9.4 fps in the world (106 ms a frame, median), up to 45 minutes held with no device loss; about 26 GB of private memory, 3.3 to 4.6 GB of the 7.5 GB the PC shares with the card (6.2 GB at most through the intro's next scene's load) |

Until 2026-11-30 every run on the target PC lost the GPU (a device reset) about
10 s after the loading burst's first world draws, about a minute after the
start screen. What changed it: host command lists that have run, with the
memory each holds, now wait 16 submissions before they are reused instead of
64, where little RAM limits the budgets. Some 540 of them were held at that
moment before, 90 to 210 now. Six runs in a row then loaded and played, against
ten resets in a row before. Two brakes that made the title's own threads wait
whenever free RAM was short are now off by default: on a 16 GB PC free RAM stays
short all through play, and play went from 303 to about 115 ms a frame.

On 2026-12-01: each command allocator keeps about 1 MiB of the PC's memory
shared with the card for as long as it lives, and every host list's prelude
had one of its own; a submission's preludes now share one, which gave back
0.8 GB of that memory and 1.1 GB of private bytes. With that room, two more
brakes are off by default, those that held textures and copies of title
memory back in the Floor band: with them, the room around the player was never
drawn on the 16 GB PC, only the player and the yard through the window. Now the
scene is drawn whole, at about 106 ms a frame.

The host lists themselves now share command allocators on such a PC, about 150
instead of one each for some 1,100 lists. Five runs on it (20 to 35 minutes, 2 h 15
min in all) had no device loss, at 106 to 112 ms a frame, and the memory shared
with the card stayed at 3.3 to 4.6 GB, about 1 GB lower; through the load of the
intro's next scene, where it once went over its budget, it peaked at 6.2 GB.
When memory is so short that no allocator can be made,
a list goes without one, as when a new host list cannot be made, instead of
ending the process. `VICTORY_SHARED_ALLOCATORS=0` gives each list its own
allocator again.

Measured with the diagnostics build (`-LowRam -Build diag`) and with the
release build a player runs (`-LowRam`), which draws the scene whole at about
104 ms a frame (9.6 fps) on the new defaults. Every change aimed at the 16 GB PC is
measured on a real run, the way [docs/memory.md](docs/memory.md) describes; the
logbooks are [odd/tasks/ram-16gb.md](odd/tasks/ram-16gb.md) and
[odd/tasks/ram-16gb-part2.md](odd/tasks/ram-16gb-part2.md).

<p align="center">
  <img width="320" src="https://media.giphy.com/media/QMHoU66sBXqqLqYvGO/giphy.gif" alt="A cartoon dog sits in a burning room, sips coffee and says: this is fine">
  <br>
  <sub>The 16 GB PC, a minute into every run until 2026-11-30.</sub>
</p>

**Frame time on the 16 GB PC**, in the world, 7 ms per block:

```text
reset in loading, runs 1-23         -   (never got there)
plays, brakes on in play       303 ms  ███████████████████████████████████████████▎
plays, waiting brakes off     ~115 ms  ████████████████▍
plays, content brakes off     ~106 ms  ███████████████▏    ← now
the goal: 30 fps              33.3 ms  ████▊
```

**Frame time on VIctory-7900XTX's PC**, same city street, 7 ms per block:

```text
where it started, day 0        280 ms  ████████████████████████████████████████
before the renderer patches  57-75 ms  ████████░░░
renderer patches 1 + 2 on      ~53 ms  ███████▋   ← where this fork starts
the goal: 30 fps              33.3 ms  ████▊
```

Shaders the title uses that translate: **all of them** (25,790 of 25,985; the
rest are unused geometry shaders).

### Renderer patches (from VIctory-7900XTX, off by default while they are tested)

| Switch | What it does |
|---|---|
| `VICTORY_PORT_CONSTANTS=1` | The title's 174 MB constants heap is read by the card where the title writes it: no uploads, no fills |
| `VICTORY_PORT_DESCRIPTORS=1` | The title's descriptor-table stores are patched (byte-checked) to report the slots they write, instead of a scan of ~600,000 slots a frame |

## Quick start

You need Windows 10/11 x64, a CPU with AVX2, a Direct3D 12 GPU with shader
model 6.6 and mesh shaders, Rust (the toolchain is pinned), the MSVC build
tools, and your own dump of the title.

**1. Get the code and point it at your files**

```powershell
git clone https://github.com/iFrosty-tech/VIctory16r16vr
cd VIctory16r16vr
copy victory.example.toml victory.toml      # then set your paths, outside this folder
```

**2. Build and play**

On a PC with 16 GB of RAM, use the release build and `-LowRam` (no
device-removed data):

```powershell
cargo build --locked --release -p victory
scripts\play.ps1 -Exe <path of your copy's executable> -LowRam
```

On a larger PC, the diagnostics build:

```powershell
cargo build --locked --profile diag -p victory --features diagnostics
scripts\play.ps1 -Exe <path of your copy's executable>
```

**3. Before the first run**, ahead of time (both can be stopped and go on later):

```powershell
target\diag\victory.exe shaders <the shader archives>   # translate every shader (minutes)
target\diag\victory.exe warm --used                     # make the pipelines earlier runs drew with
```

Run `warm --used` again after a new driver or build.

| Launcher flag | What it does |
|---|---|
| `-Safe` | Leaves out the newest, faster ways. Try it first when something is wrong |
| `-RayTracing` | Turns the title's ray-traced indirect light on: lit interiors, about a third slower |
| `-LowRam` | For a PC with 16 GB of RAM: the release build, without device-removed data |
| `-Build diag` | With `-LowRam`, keeps the memory lines to measure a run ([docs/memory.md](docs/memory.md)) |

<details>
<summary><b>Hybrid graphics: picking the adapter</b></summary>

<br>

On a hybrid-graphics PC, the runtime and offline pipeline checks prefer a
high-performance adapter with Shader Model 6.6. The runtime logs its adapter
name, PCI vendor and device IDs, and dedicated VRAM. Set
`VICTORY_D3D12_ADAPTER` to a zero-based DXGI index or part of the adapter's
name to select it explicitly. With the launcher, pass
`-More @{VICTORY_D3D12_ADAPTER='NVIDIA'}`.

</details>

Commands, debugging switches and upstream's own description:
[docs/README-fxceless.md](docs/README-fxceless.md). Every `VICTORY_...` switch is
described in a comment where it is read.

## The 16 GB diet

With 20 GiB of RAM or less, a run switches to the budgets of a smaller PC on its
own. On top of that, the process samples a **RAM band** every 50 ms, and the
parts that make memory fastest brake by it.

```mermaid
flowchart TB
    B{{"RAM band, sampled every 50 ms<br/>Calm → Watch → High → Floor"}}
    B -.-> X["Textures picked by index<br/>paced, none new in Floor<br/>(only with VICTORY_PACE_TEXTURES=1)"]
    B -.-> H["Heap buffer pass copies<br/>capped by band<br/>(none new in Floor only with VICTORY_PACE_HEAP_PASS=1)"]
    B -.-> D["DirectStorage requests<br/>admitted by band"]
    B -.-> L["Lists in the air<br/>fewer in High and Floor<br/>(only with VICTORY_PACE_SUBMIT=1)"]
    B -.-> R["Threads recording new copies<br/>wait in Floor<br/>(only with VICTORY_PACE_FLOOR=1)"]
    classDef band fill:#B3001B,stroke:#B3001B,color:#ffffff
    class B band
```

| Lever | What it does where little RAM limits the budgets |
|---|---|
| Smaller budgets | Less send memory (256 MiB instead of 768 MiB), fewer idle staging blocks and snapshot buffers, smaller windows of title memory; a submission's preludes share one command allocator instead of one each, and host lists take about 150 allocators in turn instead of one each (about 1 MiB of shared memory per allocator) |
| Fewer workers | At most 4 for pipelines, DirectStorage and `victory warm` |
| Card-side copies | Windows of title memory, and copies of title buffers no shader writes, stay on the card alone or in card memory the CPU maps |
| Let go early | Host lists idle in the pool, relay and read-back buffers unused for 2 s, shaders' host code once the workers drain; lists that have run, and what submissions let go, wait 16 submissions instead of 64 |
| The RAM band | Heap buffer pass copies capped by band, DirectStorage requests admitted by band. Four brakes are off unless set to `1`, since the band stays in Floor through play on a 16 GB PC: the two that make the title's threads wait, fewer lists in the air in High and Floor (`VICTORY_PACE_SUBMIT=1`) and a thread that records new copies waits in Floor (`VICTORY_PACE_FLOOR=1`); and the two that hold content back in Floor, no new heap pass copies (`VICTORY_PACE_HEAP_PASS=1`) and textures picked by index paced, none new in Floor (`VICTORY_PACE_TEXTURES=1`), which left the room around the player black all through play |
| Measure it | A pressure trace every 250 ms and a GPU heartbeat on a copy queue of its own, in diagnostics builds |

Frames that keep to the interval are also presented on the display's refresh.
The switches, the budgets and how to compare two runs:
[docs/memory.md](docs/memory.md).

<details>
<summary><b>Inherited from VIctory-7900XTX</b></summary>

<br>

What VIctory-7900XTX changed from upstream, in short; the reasons and the
measurements are in [docs/findings.md](docs/findings.md).

- **List calls are written down, not carried out, on the title's threads**
  (`VICTORY_THIN`): eight threads of ours translate them.
- **Submissions are prepared by a thread of ours and joined**
  (`VICTORY_ASYNC_SUBMIT`, `VICTORY_JOIN_PARTS`), with what can be spread over
  threads spread: refreshes, compares (AVX2), descriptor records, landings.
- **What shaders wrote comes back beside the write guards**, by the dwords that
  changed, on a thread of its own (`VICTORY_RELAY`, `VICTORY_LAND`).
- **Buffer fills that need bytes still on the card are done on the card**
  (`VICTORY_CARD_STEPS`) instead of waiting for it.
- **The title's writes are caught more cheaply**: one view opened at a fault,
  blocks that rest, places in the title's code that look before they write.
- **Textures go up on a copy queue of their own** and a slot shows one only after
  its upload ran, which also ended a device loss that came every 15 minutes or so.
- **Boats float**: textures that shaders write and the title's CPU reads go back
  to title memory (from fxceless and Geckomacabre, on by default here).
- **Frame record and replay** with per-pass times and shader variants compared
  turn by turn ([docs/replay.md](docs/replay.md)).

</details>

## Known issues

<img align="right" width="200" src="https://media.giphy.com/media/13HgwGsXF0aiGY/giphy.gif" alt="Moss from The IT Crowd types calmly while the computer next to him is on fire">

- **On the 16 GB PC, the intro's next scene is the tightest point for memory**:
  through its load the PC's memory shared with the card peaks at about 6.2 GB of
  its 7.5 GB budget (it went over by about 100 MB before the shared preludes and
  the shared host allocators gave back about 1.8 GB), and the working set peaks
  at about 12 GB in the first two minutes. The character stays put until the
  controller moves the view, so unattended runs stay on the first scene (held up
  to 45 minutes); the next scene itself has been held for minutes, not for the
  30 the 16 GB goal asks for; see [Where it stands](#where-it-stands-2026-12-01).
- Trees, signs and far objects flicker in the distance in some places.
- Lighting is too bright or too dark after walking indoors, until the title has
  run for a while; rooms with little direct light are too dark without `-RayTracing`.
- Textures of what just came into view appear late while the title streams.
- The first run of a new build stutters while the driver makes pipelines
  (`victory warm` makes them ahead).
- Recording a frame in the world makes the title's own watchdog end it.

## Docs

| Read | When you want |
|---|---|
| [docs/memory.md](docs/memory.md) | To measure what a run holds in memory and compare two runs |
| [odd/tasks/ram-16gb-part2.md](odd/tasks/ram-16gb-part2.md) | The 16 GB work run by run, from the first run that played (part 1: [odd/tasks/ram-16gb.md](odd/tasks/ram-16gb.md)) |
| [docs/findings.md](docs/findings.md) | The reasons and measurements behind every change |
| [docs/architecture.md](docs/architecture.md) | How the layer is put together |
| [docs/replay.md](docs/replay.md) | Frame record and replay, per-pass times |
| [docs/fork-ray-tracing.md](docs/fork-ray-tracing.md) | The ray tracing path |
| [docs/README-fxceless.md](docs/README-fxceless.md) | Commands, debugging switches, upstream's description |
| [docs/asset-policy.md](docs/asset-policy.md) | What may and may not be committed |

## Credits

<img align="right" width="200" src="https://media.giphy.com/media/LmNwrBhejkK9EFP504/giphy.gif" alt="A cat types furiously on a laptop">

This is a tree of other people's work with more on top. This repository's history
starts with one commit that imports it, as of 2026-11-26; the history of that work
stays in the repositories below.

- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and its
  contributors: the loader, the runtime services, the Direct3D 12 back end and
  the shader recompiler.
- **[avatarmanz/VIctory-7900XTX](https://github.com/avatarmanz/VIctory-7900XTX)**:
  the fork this one started from: the renderer patches, the changes listed under
  "Inherited from VIctory-7900XTX", and the RX 7900 XTX measurements.
- **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)**: the fork
  VIctory-7900XTX started from, and the people whose pull requests it carries.
- **[DexNom/VIctory](https://github.com/DexNom/VIctory)**: ray tracing fixes,
  cube gradients, sparse textures.
- **[Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD)**:
  the ambient light idea, pipeline workers, and work by romainhedouin.
- **[FQY55kai/ZJOU-VICTORY](https://github.com/FQY55kai/ZJOU-VICTORY)**.
- **[myokex/victory-amd](https://github.com/myokex/victory-amd)**: the guard over
  every view of a page (with Spexivus, joroyt and tightfall), and Joshua Odom's
  reads into title memory.
- **Geckomacabre** and **cxy0072019-sketch**: the texture read-back.
- **[XCL](https://github.com/ivall/xcl)** (GPL-2.0-only) was read for how the same
  title behaves under another layer; no code of it is here.
- This fork's changes were made with [Claude Code](https://claude.com/claude-code).

## License

GPL-3.0-or-later, as VIctory. See [LICENSE](LICENSE); the one file that is not
covered is named in [docs/asset-policy.md](docs/asset-policy.md).

<p align="center">
  <img src="https://capsule-render.vercel.app/api?type=waving&height=120&section=footer&color=0:ff6a00,45:b3001b,100:1a0505" alt="" width="100%">
</p>
