# Measuring memory

How to measure what a run holds in memory, and how to compare two runs. Every
change that aims to lower the RAM a run needs is measured this way, on a real
run: unit tests pin the logic, not the bytes saved.

## Build and switches

The memory lines exist only in a diagnostics build:

```powershell
cargo build --locked --profile diag -p victory --features diagnostics
```

| Switch | What it does |
| --- | --- |
| `VICTORY_MEMORY_MAP=<n>` | Walks the address space every `n` memory lines (one line each 5 s). Unset: 60, about every 5 minutes. `0` leaves the walk out. |
| `VICTORY_MEMORY_CATEGORIES=1` | Adds the one-line summary by category. Off by default. |
| `VICTORY_PRESSURE_TRACE=<ms>` | The pressure trace: one `memory, pressure:` line every `<ms>` milliseconds, on a thread of its own started at the first submission. Unset or not a number: 250. `0` turns it off (no thread). It reads atomics and Windows' instant queries only, takes no lock of ours, and changes nothing else, on any PC. |
| `VICTORY_GPU_HEARTBEAT=0` | No GPU heartbeat: no copy queue, fence or thread for it. On by default, on every PC. It costs one copy queue at normal priority that nothing else uses, two buffers of 64 KiB in the card's memory, and ten times a second a 4-byte copy, a signal and a wait. |

The walk takes about a second and holds the process's memory calls meanwhile,
so it costs frame time. Use two kinds of run:

- **Attribution run:** `VICTORY_MEMORY_MAP=12` (a walk a minute) and
  `VICTORY_MEMORY_CATEGORIES=1`. Read where the memory is; ignore frame time.
- **Frame-time run:** both switches unset. Read frame time and the memory line.

### Budgets of a smaller PC

With 20 GiB of RAM or less, a run uses the budgets of a smaller PC on its own
(`crates/victory-gpu/src/residency.rs`, `limited_host_ram`): textures are
staged and sent ahead in smaller amounts, system-RAM caches are not kept for
five minutes when 12 GiB or more is free (rare on such a PC), and less memory
is kept for the bytes submissions send: 256 MiB instead of 768 MiB, in buffers
of at least 2 MiB instead of 8 MiB (`crates/victory-gpu/src/host/send.rs`;
with `VICTORY_SEND_BAR=1` that memory is the card's, and stays 256 MiB in
buffers of at least 8 MiB). Of the 64 MiB blocks textures are staged in, at
most 2 empty ones are kept instead of up to 8, and those past that go at the
next once-a-second check (not with `VICTORY_SWEEP=0`), not at the next texture
staged (`crates/victory-gpu/src/pool.rs`). Idle buffers that snapshot what
shaders will write are kept for reuse up to 256 MiB in all instead of 512 MiB;
the largest always stays (`crates/victory-gpu/src/shadow.rs`, `give_back`).
Windows of title memory outside buffers are cut on a 1 MiB grid instead of
4 MiB where the ask gives a length, and begin near the ask instead of at the
4 MiB line below it where it does not (`crates/victory-gpu/src/shadow.rs`,
`grid`, `tails_for`). `VICTORY_WINDOW_KB=4096` keeps the 4 MiB grid and
`VICTORY_WINDOW_TAILS=0` the windows of asks without a length; both together
keep the old windows. Idle windows are let go with a budget of 256 MiB
(`VICTORY_WINDOW_BUDGET_MB`, `0`: none): with a working set of half the RAM
or more they go after 2 s instead of 5 to 10 s (with 2 GiB or more free), the
newest 128 MiB kept; with a quarter, up to 256 MiB of them stay that would
have gone. A pass over the buffer views of the title's heap makes about
256 MiB of new host copies (windows and title buffers' copies), 128 MiB in the
sweep's Watch band and 32 MiB in its High band
(`crates/victory-gpu/src/draw.rs`, `pass_budget_for`; it can go over by
one copy per thread that looks at slots, and a title buffer's copy is made
whole): its first pass made 1.8 GB of copies in under 5 s on a 16 GB PC. Past that, a slot whose copy
would be new stays null and the next pass looks at it again; nothing is let
go to keep the budget. While a place loads, a shader that picks such a slot
reads zeros for a frame or a few: wrong geometry or pixels for a moment, and
in rare cases a hang where the data steers the shader.
`VICTORY_HEAP_PASS_MB` sets the budget (below).
The heap pass and the sweep of idle windows read one RAM band for the
process (`crates/victory-gpu/src/pace.rs`): a thread of ours samples free
RAM, commit headroom, the working set and private bytes every 50 ms. Before,
each sampled on its own: the heap pass once a pass, up to some 2 s apart
while a place loads, and the sweep at most once a second, before a
submission; a loading burst takes some 0.75 GB a second. The band keeps the
levels and exit marks of the sweep's band (`crates/victory-gpu/src/host.rs`,
`ram_band`, chained on its own output as the sweep chains it) and adds:

- a trend: free RAM projected 1 s ahead from its fall over the last 200 ms;
  under 2 GiB, High. A rise is not projected. Once in High or Floor, the
  trend holds High until the projection reaches 2.5 GiB, so a projection
  that hovers around 2 GiB does not flap between High and Watch. The trend
  enters High only, never Floor, so one large allocation never does;
- a fourth band above High, Floor: free RAM or commit headroom under 1 GiB.
  It goes back to High only after 500 ms with 1.5 GiB or more free and
  2 GiB or more of headroom.

Moves up are immediate; any move down waits 200 ms in the band. The heap
pass and the sweep count Floor as High, their own rules stay, and a set
`VICTORY_HEAP_PASS_MB` still wins; the heap pass's line names Floor
`high`, with High's budget. With `VICTORY_PACE_HEAP_PASS=1` (T17.6), in Floor
the heap pass makes no new copies (a budget of 0, `budget_mb=0` on its line):
slots whose copy is not there stay null and the next pass looks at them first.
It is off by default, since on a 16 GB PC the band stays in Floor all through
play, so those slots stayed null all through play: with it and the brake on
textures picked by index (below), the room around the player was drawn black
for the whole of a 45-minute run (part 2 of the 16 GB plan, run 33), and with
both off it was drawn, at 104 ms a frame against 111, for 0.9 GB more of the
PC's memory shared with the card (runs 35 and 36). Until the thread's first
sample, the heap pass and the sweep sample on their own. Each change logs a `memory, pace:` line (below), in
every build. `VICTORY_PACE=0` starts no thread: each samples on its own, as
on a larger PC, and every brake that reads this band is off.

With `VICTORY_PACE_SUBMIT=1`, fewer lists fly in the band's High and Floor
(`crates/victory-gpu/src/host.rs`, `late_most_for`, `late_wait_for`); off
by default, since on a 16 GB PC the band stays in Floor all through play, and
the wait held the title there as in loading (below). With it on, a
submission sent ahead waits, once lists in the air reach the most, until
fewer are, because each holds its memory until it lands. The most is 64 in
High and 16 in Floor instead of 256. Below 256 such a wait gives up after
250 ms and lets the next submission go, with more lists in the air (a
`memory, pace: a submission stopped waiting` line, below); at 256 it waits
with no limit until fewer than 256 fly, as before, so no more lists fly than
before and their descriptor slots do not run out sooner. In Calm and Watch
the most is 256 and the wait lasts until fewer fly, as before. Until the
band's first sample, it is as before. The `submissions sent ahead per frame`
line gives the most at that moment (`… lists in the air`), and the line
after it the time spent waiting for it per frame. A set
`VICTORY_LATE_WAIT_LISTS=<n>` wins over the band: `n` is then both the most
and the cap, so the wait is the one of before, with no limit, in every band.
The 250 ms limit is for the relay's second stage (the default) only: with
`VICTORY_RELAY=1`, or without the relay, the most follows the band too, but
a submission at the most still waits for everything in the air, with no
limit. Unset (or `0`), 256 and the wait with no limit, as on a larger PC.

With `VICTORY_PACE_TEXTURES=1` (T17.5), a brake on textures picked by index
reads the band (`crates/victory-gpu/src/residency.rs`, `prefetch_limit_for`;
`crates/victory-gpu/src/resource.rs`, `picked_room`). The pass that stages
them stages at most 32 MiB a frame in High and none in Floor; in Calm and
Watch its budget is as before. In Floor it also makes no new host copy of
one, as on a card with no room: the slots wait and show their texture later,
grey or black meanwhile. Textures a draw binds are never held, nor those a
draw of the title's bake picks. A set `VICTORY_TEXTURE_STAGE_MB` skips the
band's budget, but the Floor refusal still applies. The band is read at the
pass's start and again at each 32 MiB the pass stages, for both the refusal
and the budget: a pass that began in Calm or Watch takes the High or Floor
budget as soon as the band rises, and a budget is never raised within a pass.
The `textures picked by index: none new in the Floor RAM band` line says,
once, that it held some. Unset (or `0`) it is off, as the heap pass's above
and for the same reason: the pass stages textures picked by index as before
T17.5, in every band.

DirectStorage starts requests by this band
(`crates/victory-hle/src/modules/dstorage.rs`, `admits`). In Calm and Watch,
as before: compressed source in flight up to the title's staging buffer
(32 MiB unless the title sets another). In High the requests running hold
at most 8 MiB, never more than the title's buffer, and a request with no
staging (a raw read, or one from memory) counts by its length, the larger
of what it reads and what it writes, since it fills title memory at disk
speed too. In Floor one request runs at a time.
In every band a request starts when nothing else runs, so a large one still
runs alone. A request held back is tried again at the next finish and, in
High and Floor, every 20 ms, so it starts once the band eases. Each look
that holds it back again adds one to `staging_waits` on the debug line
`dstorage: last … s`, so in High and Floor that figure also grows with how
long a request waits. A request that has started is never held: closing a
queue waits for those running, as before. Loads take longer, and a queue
that fills up holds the title's next enqueue until a request finishes.
`VICTORY_PACE_DSTORAGE=0` turns this brake off, as `VICTORY_PACE=0` does,
and so does a set `VICTORY_DSTORAGE_STAGING_MB` (any whole number, `0`
included): a set staging value wins, and requests start as on a larger PC.

With `VICTORY_PACE_FLOOR=1`, in the Floor band, the title's recording
threads wait a little before their draws (`crates/victory-gpu/src/pace.rs`,
`floor_stall`). It is off by default, with the brake on lists in the air
above: with both on, a 16 GB PC drew play at a median of 303 ms a frame
(run 26 of the 16 GB plan, part 2), with both off at 114 ms (run 28), and
the loading burst went through either way. At the start
of each draw and dispatch the title records (`crates/victory-gpu/src/draw.rs`),
a thread that made new copies of title memory or new host textures since
its last draw in Floor sleeps in steps of 5 ms until the band leaves Floor:
at most 20 ms for the draw and 500 ms in a second for the thread. Then the
draw goes on as before: nothing is refused or skipped. The stall sits there
because no lock of ours is held at a draw's start but the title list's own,
which no other thread waits for while the list records; where copies and
host textures are made, our locks are held. A lock the title holds while it
records is held that much longer. While a place loads in Floor, a recording
thread can run at half speed. The seconds are the clock's own, so across a
second's boundary a thread can be held up to about 1 s: 500 ms at the end of
one second and 500 ms at the start of the next. With `VICTORY_THIN=1` the
title's list calls only write down their arguments and threads of ours run
the draws, so the stall holds those threads instead of the title's, and a
submission waits in its line until they have run its lists. Outside Floor,
a draw only looks at the band; the switch is read in Floor only.
Unset (or `0`) it is off; `VICTORY_PACE=0` turns it off too. The first
stall logs a `memory, pace: the floor band stalls` line (below).

Windows of title memory outside buffers go to the card's memory with no RAM
side, up to 2048 MiB of them, while a fifth of the card's budget is free
(`crates/victory-gpu/src/shadow.rs`, `window_card_only`). A refresh only notes
the pages the title changed; before the submission they are read from title
memory into the memory the submission sends from and copied to the card
(`crates/victory-gpu/src/host/send.rs`), so such a window holds no RAM. That
memory is made for what each submission sends and given back when it has run
(at most 256 MiB of it is kept), so while a place loads it briefly holds the
new windows' bytes. Where the card has no room, a window is made in RAM as on
a larger PC. A window that shaders are declared to write gets its RAM side
then, filled from title memory (none was in the runs measured). These windows
count against the heap pass's budget above with their whole length, as a
copy in RAM does: a new window goes up whole the first time, through the
memory the submission sends from, which is RAM and has no cap (a burst of
about 1.1 GB of new windows could make it a buffer of 2 GiB). So while a
place loads they are held back with the copies in RAM, and slots that show
them read zeros meanwhile. They are not counted with the host copies of
title memory on the `memory: ` line. The sweep lets idle ones go as any
other window. `VICTORY_CARD_WINDOWS_MB=<n>`
keeps the meaning it had on any PC: up to `n` MiB of windows on the card, each
with its RAM side too, and `0` none. With `VICTORY_SEND_OWN=0` windows stay in
RAM as on a larger PC.
Where the CPU can map the card's memory (a resizable BAR: the
`card memory the CPU maps` line says `supported=true`), windows go first to
card memory the CPU maps, up to 2048 MiB of them, while a fifth of the card's
budget is free (`crates/victory-gpu/src/shadow.rs`, `window_mapped_most`).
The CPU fills them through the bus: there is no RAM side and nothing to send,
so they do not count against the heap pass's budget and are not held back
while a place loads. A window these refuse goes to the card alone, as above. The
`windows of title memory in card memory the CPU maps` line gives the MiB,
`supported` and `limited` when the first window is made.
Not with `VICTORY_CARD_WINDOWS_MB` set or `VICTORY_SEND_OWN=0`, whose windows
stay as said above. `VICTORY_WINDOWS_BAR_MB=<n>` sets `n` MiB on any PC, and
`0` none.
Copies of title buffers that go to the card's memory (the big ones, see
`VICTORY_CARD_BUFFERS`) get no RAM side either
(`crates/victory-gpu/src/shadow.rs`, `buffer_card_only`): their changed pages
go up from title memory the same way. A copy that shaders are declared to
write gets its RAM side then, filled whole from title memory, and keeps both
sides from there on, as on a larger PC. So does a copy the structure builder
stores in by address (ray tracing): beside its stores, only the words the
title changed may go up. Title buffers often are written, so the saving is
the copies shaders only read. Where the card has no room, the
copy is made in RAM as on a larger PC. Each counts its size against the heap
pass's budget above, as a copy in RAM does. They are not counted with the host
copies of title memory on the `memory: ` line, but in a clause of their own.
With `VICTORY_SEND_OWN=0` they keep both sides, as on a larger PC.
Pipelines are made by at most 4 workers instead of two thirds of
the logical cores (10 on 16 threads), besides the 2 that make passes over the
screen; a quarter of them (so 1) may make the slow ones no draw has asked
for yet. `VICTORY_PIPELINE_WORKERS` still sets any number, and with it the
slow ones keep a larger PC's quarter
(`crates/victory-gpu/src/pipeline/make.rs`, `worker_count`). The pipeline
library (1.3 to 1.5 GB, written whole) is saved when the workers run out of
work, at most once every 20 s, and at the end of the run, not also after each
pipeline while others wait: a loading burst wrote it every 20 s
(`crates/victory-gpu/src/pipeline/library.rs`, `saves`; the
`host pipeline library saved` lines say when). Pipelines made since the last
save are lost if the run ends without another, as at a device loss, which
does not save; the driver's own cache still holds them. When the workers run
out of work, the host code (DXIL) of every translated shader is let go if a
shader cache folder holds the translations; a new pipeline of such a shader
(a new graphics state) reads it back from there, or translates it again if
its entry does not read back (`crates/victory-gpu/src/pipeline.rs`,
`lets_dxil_go`). With no shader cache folder it is kept, as on a larger PC.
The MB of translations on the `memory kept beside the lines below` line is the
host code held at that moment. DirectStorage
starts at most 4 workers instead of one per logical core (16 on a 16-thread
PC) (`crates/victory-hle/src/modules/dstorage.rs`, `workers_for`). On every PC,
each of its workers keeps the buffers it reads, inflates and unpacks a request
into for its next request instead of making new ones; a buffer over 8 MiB is
let go after its request, so a worker keeps at most 24 MiB (`Scratch`). The
`dstorage: workers` line at start gives the count and `limited`; the debug
line `dstorage: last … s` gives `busy_workers` and `bcpack_workers`: values
near 4 mean streaming waits on the workers.
Host lists that wait in the pool for more than 2 s are destroyed by the sweep
(not with `VICTORY_SWEEP=0`), at most 64 at a time and the oldest first,
instead of kept until a list is wanted again: a command allocator keeps the
memory of its largest recording through its resets
(`crates/victory-gpu/src/list.rs`, `stale_idle`). The sweep runs at most once
a second, before a submission, and only while nothing is in the air; with the
relay, a submission waits for the card every second and a half to make such
a moment. Each list was reset when it entered the pool, after it had run or,
for a THIN back list's, without ever being sent. The `memory, host lists:`
line counts them (below).
A title list or THIN back list that is sent holds no host list until the
title resets it, and the reset takes one from the pool
(`crates/victory-gpu/src/list.rs`, `taking_for`); before, each held a new
one, closed, from its submission to its reset (305 at the device loss of
run 6). A list sent again without a reset still runs an empty host list, as
before: a submission that takes the list's host list (`detach`) takes a new,
empty one and leaves the list holding none, and one that runs the list in
place (without `late`, `run_in_place`) parks the empty one on the list until
its reset. A THIN back list whose recording was never sent gives its host
list to the pool when the recording goes. If no host list can be made at a
reset (the PC out of memory), the log says
`no host list for a list at its reset` once, and what the list records until
its next reset is left out. On the `memory, host lists:` line, *parked on
title lists* then stays near 0.
Texture fills with zeros (what the title's first copy into its texture does
not write, and the new levels of a texture given memory level by level) copy
from one shared upload buffer of zeros, filled once and made bigger when a
level needs more: at least 1 MiB, and as large as the largest level filled so
far, up to 16 MiB (`crates/victory-gpu/src/texture.rs`, `Zeros`,
`ZEROS_MOST`). A fill whose largest level needs more than 16 MiB (a level of
2048x2048 RGBA8 texels is 16 MiB) makes a buffer of zeros of its own, as large
as that level, let go when its list is reset. Before, each fill made a buffer
of zeros as large as the whole texture, alive until its list was reset after
the bury lag. A bigger buffer replaces the shared one; the old one goes when
the lists that read it are reset.
The buffer each submitting thread reads a texture's memory into, before it is
detiled, goes back to 64 MiB after a texture that needed more
(`crates/victory-gpu/src/texture.rs`, `with_read`). Before, each such thread
kept the size of the largest texture it had read, for the run.
What shaders wrote to copies in the card's memory is fetched into a buffer
in RAM: the relay's (`VICTORY_RELAY`), or the one used after a waited
submission. Each grows in steps of 16 MiB to the largest fetch so far. The
sweep lets each go once it has been unused for 2 s, and the next fetch makes
it again (`crates/victory-gpu/src/host.rs`, `fetch_buffer_stale`). A fetch
runs under a lock that the sweep only tries, so a buffer is never let go
during a fetch.
A host list that has run, and what a submission let go, wait 16 submissions
instead of 64 before they are reset or dropped (the bury lag,
`crates/victory-gpu/src/host.rs`, `bury_lag_default`): with 64, some 540
lists, each with its allocator and its upload memory, were buried at the
loading burst's draw-time wave, and every run on a 16 GB PC lost the device
about 10 s later; with 16, some 90–210, and the runs went on.
`VICTORY_BURY_LAG=64` keeps the larger PC's lag. The lag guards against
device losses (reads of memory given back while work in flight still names
it), so a device loss on such a PC is worth a run with it. The spare scratch
stays 1 GiB, as it guards against them too.
The preludes of one submission (the lists that move textures to the states
a host list starts with, and upload what it samples) are recorded on one
command allocator, not each on its host list's own
(`crates/victory-gpu/src/host.rs`, `shared_preludes`, `PreludeAllocator`).
An allocator keeps the first block of commands it was given, about 1 MiB of
the PC's memory shared with the card, for as long as it lives; a prelude on
an allocator that has one takes 64 KB (part 2 of the plan, L22 and L24).
94 % of the host lists made had a prelude (run 31: 8,610 for 9,200), and
1,050–1,130 host lists were alive in play, so up to about 1 GB of that
memory's budget of 7.5 GB went to the preludes' allocators. With
`VICTORY_SHARED_PRELUDES` on, `VICTORY_LAZY_PRELUDE=0` does not make preludes
with their lists: they are made at the first submission that needs one. The submission's
allocator is taken from those whose submission has finished (at most 64 are
kept), or made, and goes back to them once this submission has finished too,
after the bury lag, as anything a submission lets go.
`VICTORY_SHARED_PRELUDES=0` gives each prelude its own allocator again;
`VICTORY_SHARED_PRELUDES=1` shares them on a larger PC too. The host lists
themselves share command allocators in turn as well
(`VICTORY_SHARED_ALLOCATORS`, below).
Outside a run, `victory warm` starts at most 4 processes at once
instead of two thirds of the logical cores; `--jobs` still sets any number
(`apps/victory/src/warm.rs`).
`VICTORY_RESIDENCY_LIMITED=0` keeps the budgets of a larger PC: use it for the
other run of an A/B. With `VICTORY_RESIDENCY=1` the rule is the one it had:
32 GiB or less, or `VICTORY_RESIDENCY_LIMITED=1`, with a bury lag of 16 and
128 MiB of spare scratch; `VICTORY_RESIDENCY_LIMITED=0` has no effect with
`VICTORY_RESIDENCY=1`.

### Switches to try on a smaller PC

None of these is set by default, on any PC: measure each with an A/B before
relying on it.

- `VICTORY_EARLY_PIPELINES=0`: no title pipeline is started when the title
  creates it (`crates/victory-gpu/src/pipeline/library.rs`, `early_start`).
  Those earlier runs drew with (`early-pipelines.txt`, which only grows, up
  to 100,000) are then made when a draw first asks for them, not while the
  title loads, so those this run never draws take no memory; the first
  frames in a place wait for theirs or leave a draw out. The list is still
  kept, for `victory warm --used`. It wins over `VICTORY_EARLY_ALL=1`, which
  the log then says is ignored. The log's `title pipelines listed for an
  early start, which is off` line says it is set.
- `VICTORY_HEAP_PASS_MB=<n>`: a pass over the buffer views of the title's
  heap makes about `n` MiB of new host copies, in every RAM band and on any
  PC; `0`: no cap, as on a larger PC (`crates/victory-gpu/src/draw.rs`,
  `pass_budget_for`). Lower, a loading burst's copies are spread over more
  frames and more slots read as zeros meanwhile; `0` on a smaller PC makes
  them all at once, as before. The `heap pass: slots deferred over the copy
  budget` line says when slots wait.
- `VICTORY_SHARED_ALLOCATORS`: where little RAM limits the budgets, host
  lists record on command allocators they share in turn, not each on its
  own (`crates/victory-gpu/src/host.rs`, `shared_allocators`,
  `SharedAllocators`); `0` gives each its own again, `1` shares them on a
  larger PC too. Each host list's own allocator keeps
  its first block of commands, about 1 MiB of the PC's memory shared with
  the card, and some 1,100 host lists are alive in play, while only the
  80–170 idle in the pool and 0–8 recording are open (part 2 of the plan,
  L22 and L36). Shared, a list takes an allocator when it opens (made, or
  reset to record again) and gives it back to the next list when it
  closes; at most one list is open on an allocator, and one takes at most
  16 lists before it is reset. An allocator is reset only once every list
  recorded on it was reset or dropped, each after its last submission
  finished; at most 16 are kept free. Idle lists in the pool wait closed,
  holding none, and open when taken. 512 lists of 1,600 calls each, closed
  and alive, took 512 MB of that memory on their own allocators and 63 MB
  on shared ones (`host_lists_on_shared_allocators_take_less_shared_memory`,
  an ignored test); in runs 41 and 42 about 150 were alive for some 1,100
  host lists, and the memory shared with the card was about 1 GB lower. A
  list that finds no allocator to open on (none filling or free, and making
  one fails when the PC is out of memory) does not end the run: one taken
  from the pool goes; a title list reset then has no host list and records
  nothing, as when a new host list cannot be made (where little RAM limits
  the budgets it takes one again at its next reset); the card's steps are
  done without the card's list; and the present skips that frame. The pool
  and the present log it once each (`no shared allocator …`), the title
  list's reset once with its error (`no shared allocator for a list at its
  reset`), and the card's steps count it among those refused (part 3 of the plan,
  T20.3c). The `memory, host lists:` line then ends with the shared
  allocators (see below).

## Running

The log goes to standard error (`crates/victory-core/src/logging.rs`). Keep it
in a file named after the build and the switches:

```powershell
scripts\play.ps1 -Exe <exe> -More @{VICTORY_MEMORY_MAP='12'; VICTORY_MEMORY_CATEGORIES='1'} 2> <run>.log
```

On a PC with 16 GB of RAM, play with `-LowRam`: the release build, without
device-removed data (`VICTORY_D3D12_DRED`). To measure there, add
`-Build diag`: the memory lines stay, and device-removed data stays off, so
the book of what owns the card's memory and the breadcrumbs it keeps in a
diagnostics build are not counted in. `-More` can still set it.

Keep the scene the same from run to run:

1. Load the same save.
2. Stand still in the same place for 2 minutes.
3. Walk the same route, then stay in gameplay until 30 minutes have passed.

Scenes still differ a little from run to run: read differences under about 5 %
as nothing (`docs/findings.md`).

Keep the PC the same too: same pagefile, other programs closed.

## What to read

Search the log for these lines. Take the last of each before the run ends, and
the highest value seen for the process figures.

| Line starts with | What it tells |
| --- | --- |
| `host RAM budgets: ` | Once, at first use, early in the run: whether the budgets of a smaller PC apply (`limited`), and the PC's RAM. |
| `card memory the CPU maps` | Once, when the device is made, right before the `video memory as the system counts it, when the device is made` line (the PC's memory shared with the card: its budget): whether the CPU can map the card's memory (a resizable BAR, with a system and driver that offer it), which `VICTORY_WINDOWS_BAR_MB` and `VICTORY_SEND_BAR=1` need. |
| `windows of title memory in the card's memory` | Once, at the first window: the most MiB of windows on the card (`card_windows_mb`), whether they have no RAM side (`card_only`), and `limited`. |
| `windows of title memory in card memory the CPU maps` | Once, at the first window: the most MiB of windows in card memory the CPU maps (`windows_bar_mb`), whether the card's memory can be mapped (`supported`), and `limited`. |
| `copies of title buffers in the card's memory` | Once, at the first title buffer's copy: whether copies of title buffers in the card's memory have no RAM side (`card_only`), `limited` and `send_own`. |
| `memory: ` | Private bytes, how much of it is in physical memory (the working set), and what the PC has free and left to commit. Then the host copies of title memory alive and, of them, the windows outside buffers; then the *windows outside buffers on the card alone, with no RAM side*, and the *title buffers on the card alone, with no RAM side*, which are counted in neither of those. |
| `memory, pressure: ` | Every 250 ms (`VICTORY_PRESSURE_TRACE`), where the `memory: ` line comes every ~5 s and went missing in each loading burst. First the milliseconds since the last look: a gap shows as a larger number. Then the PC's free RAM and what is left to commit; private bytes, the working set and our page faults in the interval; the card's memory and the PC's shared with it, each in use against its budget; the RAM bands: the process band (`memory, pace:`; *unsampled* where it is not kept or before its first sample), then the heap buffer pass's and the window sweep's own (*unsampled* until that reader samples one, which it does only where little RAM limits the budgets and the process band is not read); the GPU heartbeat's last latency and the largest since the last look (`GPU heartbeat: none` when none runs). Then what each producer made in the interval: bytes DirectStorage filled, with its requests running now; host pipelines made and queued, by kind (requested, early, slow, screen), with those waiting now; bytes of textures picked by index staged; host texture bytes; bytes of the PC's memory taken for new window and buffer copies; upload buffer bytes; and in parentheses what is alive now (host textures, copies, upload buffers of list scratch and of other list uploads), then the host lists alive. A `pressure trace: ` line says the period once, at the start. |
| `video memory as the system counts it, with the memory line` | The card's own memory and *the PC's shared with the card*: its budget and how much is in use. On a 16 GB PC this budget is about half the RAM. |
| `memory map (` | Committed bytes by kind and how much of each is in physical memory. |
| `memory map, other private allocations by size` | The rest, grouped by allocation size: the sizes name their owners. |
| `memory, what holds it: ` | Host lists, their scratch chunks and upload buffers, windows of title memory, our own allocations. |
| `memory, host lists: ` | Host lists by where they are, the calls they record, those the sweep destroyed, and those open now with, of them, those with nothing recorded since they were opened: they size what host lists sharing allocators would give back (see below). Where host lists share allocators (`VICTORY_SHARED_ALLOCATORS`, above), then the allocators they share: alive, open, filling, full and free. |
| `memory, window holders: ` | What keeps windows of title memory from the sweep that lets idle ones go. Clones of a window: the heap buffer pass, buried lists (settled flights not given back yet), lists of flights still in the line, the card's plans and steps, and elsewhere (lists being recorded or queued). References to its buffer: slots of the title's heap, our dynamic slots, lists in the line, other references (retired, per-thread views). Then a recent ask. A window may have several holders. "Free to go" is what the next sweep may let go (none with `VICTORY_SWEEP=0`); "held by the heap pass and the title's slots alone" is what nothing else holds. "Left out" names what was busy and not counted. A list lets its refreshes of windows go when it lands, so buried lists hold windows only through what their shaders write, their root views and their copies done on the card. |
| `memory by category` | The summary by category (approximate and overlapping, not a sum). |
| `heap pass: slots deferred over the copy budget` | At most once a second, while a pass over the heap's buffer views holds slots back over its copy budget: the slots held back (`deferred`; null until a later pass makes them), those the pass before held back (`before`), the new copies it made (`made_mb`), its budget (`budget_mb`) and the RAM band that chose it (`band`; `set` when `VICTORY_HEAP_PASS_MB` did; the process band's Floor shows as `high`, with High's budget; with `VICTORY_PACE_HEAP_PASS=1`, with `budget_mb=0`: no new copies in Floor). Such lines for many seconds in a row mean slots read as zeros that long. |
| `memory, pace: the process RAM band changed` | In every build, where little RAM limits the budgets and not with `VICTORY_PACE=0`: once at the first sample (`from=unsampled`), then at each change of the process RAM band. The bands (`from`, `to`: `calm`, `watch`, `high` or `floor`), then free RAM (`free_mb`), commit headroom (`headroom_mb`), the working set (`working_mb`), private bytes (`private_mb`), the free RAM the trend projects 1 s ahead (`projected_mb`; free RAM when it does not fall) and, once the device is made, the PC's memory shared with the card in use (`shared_mb`: the in-use figure of the non-local group, as the `video memory as the system counts it` lines give it, asked at the change only). |
| `memory, pace: a submission stopped waiting for fewer lists in the air after 250 ms` | In every build, where little RAM limits the budgets, in the process band's High or Floor, with the relay's second stage (only with `VICTORY_PACE_SUBMIT=1`; not with `VICTORY_PACE=0` or a set `VICTORY_LATE_WAIT_LISTS`): at most once a second, when a submission sent ahead stopped waiting for fewer lists in the air after 250 ms and went on (`crates/victory-gpu/src/host.rs`, `late_wait_for`). The lists in the air then (`lists`), the count it waited to go under (`most`: 64 in High, 16 in Floor) and the band (`band`). Lines every second mean the title's submissions wait up to 250 ms each, and lists pile up toward 256, where the wait has no limit again. |
| `textures picked by index: none new in the Floor RAM band` | Once, the first time the brake on textures picked by index (only with `VICTORY_PACE_TEXTURES=1`) holds their new host copies back in the Floor band of the process RAM band, while the card has room. They wait and show their texture later. |
| `memory, pace: the floor band stalls` | Once, in every build, the first time a recording thread waits before a draw in the Floor band (only with `VICTORY_PACE_FLOOR=1`, above), with how long it waited (`slept_ms`). No line: no draw waited. |
| `GPU heartbeat on` | Once, when the device is made: every 100 ms a thread of ours sends a 4-byte copy and then a fence signal on a copy queue of its own, and times how long the fence takes to complete (`crates/victory-gpu/src/host/heartbeat.rs`). A heartbeat that waits is waited for, never skipped, so a stall is one long heartbeat. If its copy could not be made, the line is a warning and each heartbeat is an empty signal, which does not show a busy copy engine. |
| `GPU heartbeat slow: ` | A heartbeat that waited 500 ms or more: one line as it passes 500 ms (`had not completed`), and one when it completes (`completed`, its full length). Each has the working set, private bytes, free RAM and commit headroom, and the card's and the shared memory in use against their budgets, at that moment. On this PC the copy takes 0.2 to 0.5 ms while the card has other work, 1.3 to 1.7 ms when it has none, and 8 to 15 ms with two other copy queues keeping the copy engine busy. So the line says the copy engine, or the system's memory manager feeding it, made a 4-byte copy wait that long: the first line's time minus the wait it gives is when the stall began, and the second says how long it lasted. |
| `GPU heartbeat off` | The heartbeat ended: the device is gone (with how long the last heartbeat waited), or its signal could not be sent. |
| `… fps, … ms/frame` | Frame time over the last interval. |
| `Map failed: ` | In a diagnostics build, at the moment it happens: mapping one of our buffers for the CPU failed (`crates/victory-gpu/src/cpumap.rs`). `site=` is the calling file and line, `hresult=` the error (`0x8007000e` is `E_OUTOFMEMORY`), `thread=` and `tid=` the calling thread's name (`"unnamed"` without one) and system id, then the error's text. The line's own time is when it failed. In the device-reset runs the debug layer reported such failures (id 834) right before the removal. |
| `D3D12 now: ` | In a diagnostics build with `VICTORY_D3D12_DEBUG=1`: a debug layer message (`id`, `severity`), logged when the layer produces it (`crates/victory-gpu/src/host/arrival.rs`), with the thread the layer called us on (`thread`, `tid`): for a check of a call, the thread that made it; `"unnamed"` for a thread of the runtime or the driver. The same message comes again later as `D3D12: `, when the queue is read out after a submission or when the run fails. The warning `debug layer messages logged at the read-out only` means the system cannot call us back, so only the `D3D12: ` lines come. |
| `device-removed data` | A lost device. |

A commit-limit failure is Windows error 1455 in `crashes.log` (under the data
folder, `%LOCALAPPDATA%\victory\data` by default).

### Memory map kinds

The map tells the title's memory from ours by address: the title's heaps and
page views lie below 1 TiB, everything we allocate lies above. Write-combined
regions are classified before any size test, so list scratch chunks and other
upload buffers (4 MiB, write-combined) are not counted as windows of title
memory (4 MiB, write-back).

### Host lists

Each host list is a D3D12 command list with its own allocator (where little
RAM limits the budgets, allocators the host lists share in turn,
`VICTORY_SHARED_ALLOCATORS`). An
allocator keeps the memory of its largest recording through its resets, and
D3D12 does not say how big an allocator is. The `memory, host lists:` line
shows:

- **Where the lists are**, and the counts add up to the lists alive:
  - *idle in the pool*: kept for reuse, at most 512 lists or 256 MiB of
    scratch (`crates/victory-gpu/src/list.rs`, `IDLE_MOST`); with the budgets
    of a smaller PC, those idle for more than 2 s go at the sweep;
  - *parked on title lists*: a title or THIN back list sent the list it
    recorded and holds this one, closed and empty, until the title resets it;
    with the budgets of a smaller PC a sent list holds none (but one run again
    in place without a reset), and its reset takes one;
  - *in flight*: sent, waiting for the card;
  - *buried*: run, waiting out the bury lag before it is reset and reused;
  - *elsewhere*: being recorded, queued, made and not used yet, or one of the
    host's own lists.
- **Calls recorded between two resets**, which stand in for allocator size:
  - the sum of each alive list's largest recording (a level);
  - since the last line: the recordings, their calls, and the largest one.

  Every call on the list counts, `Close` among them, so read the figures as
  approximate. A parked list's empty recording is not counted.
- **Destroyed by the sweep** since the start, with the budgets of a smaller
  PC: the lists, the sum of their largest recordings (what their allocators
  kept), and the scratch they kept. All zero on a larger PC and with
  `VICTORY_SWEEP=0`.
- **Open now**: the lists made or reset and not closed since (idle lists in
  the pool are kept open, except where host lists share allocators), and of
  them those with nothing recorded since
  they were opened (no call on the list yet; `crates/victory-gpu/src/host/rec.rs`,
  `OPEN`). Without shared allocators each host list has an allocator of its own, which keeps its
  first block of commands, about 1 MiB of the PC's memory shared with the
  card, for as long as it lives. An allocator takes one open list at a
  time, so lists that shared allocators would need one for each list open
  at once, and none for those with nothing recorded if lists were opened at
  their first call: the two figures size what sharing them would give back
  (part 2 of the plan, L22 and L34).
- **Allocators the host lists share**, only where they share them
  (`VICTORY_SHARED_ALLOCATORS`, above): those alive, and of them those
  with a list open, those filling (no list open, fewer than 16 lists since
  their reset: they take the next list), those full (16 lists since their
  reset: they wait for every list recorded on them to be reset or dropped)
  and those free (reset when taken). Many full ones mean lists kept long
  pin the allocators they were recorded on.

## Comparing two runs

1. Change one thing: one switch, or one commit on top of the same base.
2. Make the same kind of run with the same scene for both.
3. Write down, for each run:
   - build commit and switches;
   - private bytes and working set (last and highest);
   - shared-with-the-card budget and in use;
   - the memory map kinds and the category line (attribution runs);
   - median `ms/frame` over the gameplay part (frame-time runs);
   - device losses and 1455 failures.
4. Add both rows to the feature document's log. A change counts only when the
   difference is larger than the noise above.
