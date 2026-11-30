# History rewrite map (2026-11-30)

Old commit hashes (before the rewrite) and their new ones. Everything up to `9576c45` became the import commit `f8e76a7`.

| Old | New | Subject |
|---|---|---|
| 9576c45 and earlier | f8e76a7 | chore: import VIctory and the forks this one builds on |
| 02876fb | a61fe23 | feat(gpu): cap the new copies each heap buffer pass makes where little RAM limits the budgets |
| 0553e75 | 19def68 | test(gpu): wait for a sampled band before checking the texture brake's switch |
| 05a3651 | 6257241 | fix(gpu): cap the texture pass budget by the band at each 32 MiB re-ask |
| 0c476df | 513eb5d | fix(gpu): keep the old cap on lists in the air when a paced wait gives up |
| 0f2b97c | 08006a8 | feat(hle): start at most 4 DirectStorage workers where little RAM limits the budgets |
| 112141d | 4aad448 | feat(gpu): let go of the relay and card read-back fetch buffers after 2 s unused where little RAM limits the budgets |
| 14e8d3b | 629cd4b | docs: center the status GIF and simplify the RAM band diagram |
| 18d29a1 | 115c294 | feat(gpu): put windows of title memory in card memory the CPU maps where little RAM limits the budgets |
| 196795a | 00ed650 | feat(gpu): let shaders' host code go when the workers drain where little RAM limits the budgets |
| 1b8efb5 | d9ec7bd | fix(gpu): read only the band on each draw outside Floor and pin the floor stall's wiring |
| 1be3528 | a67e75e | feat(gpu): let host lists drop their refreshes of windows when they land |
| 20b2826 | 27e9625 | feat(gpu): save the pipeline library when the workers drain and at exit where little RAM limits the budgets |
| 212387b | 0860906 | feat(gpu): trace RAM, video memory and each producer's bytes every 250 ms in diagnostics builds |
| 23e02b6 | 295c5ac | test(gpu): pace menus from the mode's whole hertz as the vblank thread runs |
| 2774d3d | d4e4574 | feat(gpu): give zero fills over 16 MiB a buffer of their own and pin the shared one's lifetime |
| 2e7c3a2 | 94e4fc4 | feat(gpu): give zero fills over 16 MiB a buffer of their own and pin the shared one's lifetime |
| 35e683a | 3571bbe | feat(gpu): save the pipeline library when the workers drain and at exit where little RAM limits the budgets |
| 3a32cea | c048334 | feat(gpu): let shaders' host code go when the workers drain where little RAM limits the budgets |
| 3adc43a | e0ead53 | fix(gpu): classify write-combined regions before sizes in the memory map |
| 3f9f7e2 | 84e364b | feat(gpu): keep card copies of title buffers no shader writes on the card alone where little RAM limits the budgets |
| 422116c | 61a8f7d | feat(gpu): keep less send memory where little RAM limits the budgets |
| 4ad87ac | a6e6305 | fix(gpu): make the views of the ambient pass's depth table volatile |
| 4f178c5 | d4fbc53 | feat(gpu): make no new heap buffer pass copies in the Floor band |
| 5351295 | 01127e3 | feat(gpu): sample one RAM band for the process every 50 ms where little RAM limits the budgets |
| 56a82f6 | 400d822 | docs: add the memory measurement protocol |
| 5a5e24e | de210fb | feat(gpu): log what keeps windows of title memory from the sweep |
| 6550b6b | cddfe25 | feat(gpu): keep fewer idle staging blocks where little RAM limits the budgets |
| 69b3d7a | 15eab01 | fix(gpu): copy a texture its list left out when the submission finds it changed |
| 6ee3405 | 811bd7e | feat(gpu): time a 4-byte copy and a fence on a copy queue of our own every 100 ms in diagnostics builds |
| 7225e77 | 2793e0d | feat(gpu): smaller windows of title memory where little RAM limits the budgets |
| 72aa6a7 | 51e01e7 | feat(gpu): time a 4-byte copy and a fence on a copy queue of our own every 100 ms in diagnostics builds |
| 7607bb1 | 1a638bb | fix(gpu): pace a heavy scene that keeps to its interval on average |
| 82aee66 | 6f65504 | feat(gpu): destroy host lists idle in the pool where little RAM limits the budgets |
| 847c06b | ece12bd | chore(gpu): merge vblank pacing and the stale video frames fix |
| 889f126 | fa2dfe0 | feat(gpu): stall a recording thread that makes new copies in the Floor band |
| 8bf58dd | a03c22a | feat(warm): start at most 4 processes where little RAM limits the budgets |
| 8cce4d1 | 6c72ffb | feat(gpu): trace RAM, video memory and each producer's bytes every 250 ms in diagnostics builds |
| 8e7a6c7 | 6fb1f0d | feat(gpu): hold fewer lists in the air in the High and Floor bands |
| 9040aad | 24c3caf | feat(gpu): stall a recording thread that makes new copies in the Floor band |
| 9203c96 | f746141 | fix(hle): let a set DirectStorage staging size turn the admission brake off |
| 92a9587 | b57a2f7 | feat(gpu): log host lists by where they are and what they record |
| 93ba92b | dc412c9 | fix(hle): let a set DirectStorage staging size turn the admission brake off |
| 93f9675 | 1045c00 | fix(gpu): cap the texture pass budget by the band at each 32 MiB re-ask |
| 9518837 | 413cea8 | feat(gpu): cut upload buffers of copies from pooled 4 MiB chunks where little RAM limits the budgets |
| 978bf56 | 4fe684d | feat(gpu): apply the smaller-PC budgets on their own with 20 GiB of RAM or less |
| 9863d5f | c11035c | fix(gpu): give card-only copies their RAM side where the structure builder keeps its stores |
| 9b2afe9 | 5451ab5 | feat(scripts): add play.ps1 -LowRam for a PC with 16 GB of RAM |
| 9deee34 | d46539f | feat(gpu): hold High by the trend until 2.5 GiB of free RAM is projected |
| a218960 | ab0544c | test(gpu): pin the trend's exit mark and the heap pass Floor switch |
| a55c466 | 8bd1326 | feat(gpu): sample one RAM band for the process every 50 ms where little RAM limits the budgets |
| a98c97e | 471bc52 | fix(gpu): pace presents on vblanks seen afresh and only for a title ahead of its clock |
| a9ae593 | 979c98c | feat(gpu): present frames that keep to the interval on the display's refresh |
| b490edb | 161d9d4 | feat(gpu): pace textures picked by index by the process RAM band |
| b4ad274 | 9cf1fde | fix(gpu): keep the old cap on lists in the air when a paced wait gives up |
| b5b79a9 | 362d3ac | fix(gpu): read only the band on each draw outside Floor and pin the floor stall's wiring |
| bb2fbc9 | ee4871d | feat(gpu): keep card copies of title buffers no shader writes on the card alone where little RAM limits the budgets |
| be83369 | 4ddf335 | feat(gpu): hold fewer lists in the air in the High and Floor bands |
| c0b6b80 | 764f784 | feat(gpu): keep fewer idle snapshot buffers where little RAM limits the budgets |
| c43552d | 9debc35 | fix(gpu): give a prelude copy only to textures detiled in its submission |
| c5330b2 | 132a8cd | feat(gpu): fill textures with zeros from one shared buffer where little RAM limits the budgets |
| c810935 | 9ec0b95 | test(gpu): pin the floor band's pacing gate and the per-thread floor budget |
| c8c0c18 | 94f4341 | feat(gpu): let go of the relay and card read-back fetch buffers after 2 s unused where little RAM limits the budgets |
| d67d5c4 | d5a574d | feat(gpu): pace textures picked by index by the process RAM band |
| d863b8d | 6cd432a | feat(gpu): make pipelines on at most 4 workers where little RAM limits the budgets |
| da82bd2 | f3801fd | feat(gpu): add VICTORY_EARLY_PIPELINES=0 to turn the early pipeline start off |
| dab512f | 661b89e | feat(gpu): keep windows of title memory on the card alone where little RAM limits the budgets |
| e029b17 | 5e105ef | feat(gpu): let the detile read buffer go back to 64 MiB where little RAM limits the budgets |
| e06775d | daf715a | fix(gpu): give card-only copies their RAM side where the structure builder keeps its stores |
| e158162 | 6f8b847 | feat(hle): admit DirectStorage requests by the process RAM band |
| e776763 | 2bd91f6 | feat(gpu): put the process RAM band and the GPU heartbeat on the pressure trace |
| e849ddc | 2d7aae4 | feat(gpu): fill textures with zeros from one shared buffer where little RAM limits the budgets |
| ea5d294 | 6046fd7 | feat(gpu): log at the start whether the CPU can map the card's memory |
| f3e18d0 | a1b67c5 | docs: rewrite the README for VIctory16r16vr and its 16 GB target |
| f45c67e | 5293df5 | feat(hle): admit DirectStorage requests by the process RAM band |
| f6a6cb3 | 0dfe50f | feat(gpu): let sent lists hold no host list until their reset where little RAM limits the budgets |
| f7b451b | da11e2c | fix(gpu): put the destination of a copy placed in a list back in the common state |
| fbbc69b | 9049134 | feat(gpu): let the detile read buffer go back to 64 MiB where little RAM limits the budgets |
