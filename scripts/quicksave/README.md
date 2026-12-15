# QuickSave sources

The assembly code behind the tables in `src-tauri/src/quicksave/patches.rs`.
What the patch does in each game and why it sits where it does is in
[docs/patching.md](../../docs/patching.md#quicksave-and-quickload).

| Files                                      | For                                                                     |
| ------------------------------------------ | ----------------------------------------------------------------------- |
| `keen123.asm`                              | Keen 1-3                                                                |
| `k456us.asm`, `k456in.asm`, `k456hook.asm` | Keen 4-6 and the mods with their code; addresses in `keen456.inc`       |
| `kdrus.asm`, `kdrvw.asm`, `kdrhook.asm`    | Keen Dreams and The Grand Intelligence Gold; addresses in `kdreams.inc` |
| `fitf.asm`                                 | Foray in the Forest, which only gets F6 as another key                  |

The "Source" line above each table names the files and switches it was built
with. The names are short enough for DOS.

## Building a table

1. Assemble each file in DOSBox with Turbo Assembler 2.0 (it comes with
   Borland C++ 2.0), with the table's switches and a listing. For Keen 4 v1.4
   EGA:

   ```
   TASM /m3 /l /dEP=4 K456US.ASM
   TASM /m3 /l /dEP=4 K456IN.ASM
   TASM /m3 /l /dEP=4 K456HOOK.ASM
   ```

2. Get the game's load image: unpack its executable (UNLZEXE, or `PKLITE -x`)
   and cut off the header, whose length in 16-byte paragraphs is the word at
   offset 8.

3. Print the table, each listing with the segment its code is in:

   ```
   python scripts/quicksave/lst2rs.py KEEN4E.IMG K456US.LST:1D06 K456IN.LST:1460 K456HOOK.LST:06BD
   ```

   The segments are in the include file: `S_QCOND` (else `S_US1`) for
   `k456us.asm`, `S_QPANEL` (else `S_IN`) for `k456in.asm`, `S_PLAY` for
   `k456hook.asm`; `S_US`, `S_VW` and `S_PLAY` for Keen Dreams; 1C55 (with
   `/dVW=1`) and 1734 for `fitf.asm`. `keen123.asm` needs none.

Another version of a game needs a block of addresses of its own in the include
file (in `keen123.asm` itself for Keen 1-3), taken from a rebuild of its source
or from debug information in its executable. Then add the table and its entry
in `PATCHES`, run `cargo test --lib quicksave`, and play it: save and load with
F6 and F9 in a level and on the world map.
