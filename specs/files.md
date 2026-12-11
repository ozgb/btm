# files

This spec is not a module's. The files service is a library the engine and its modules use, so the sections of
`specs/TEMPLATE.md` say what the crate `btm-files` is judged by, and the verdict is the files gate's vectors
(`docs/files-gate.md`), not a replay. The spec states no behaviour that the vectors and `docs/files-gate.md` carry: it
says which slots of `interfaces/files.h` the crate backs, which it leaves to others, and how each backed slot is judged.

## 1. Role

The files service reads the game's data: the archives of a game directory and the loose files beside them, behind one
namespace, with 3.1c's mount order, listing order and case-insensitive names. The crate `btm-files` is that service for
btm, with the parsers a module uses to read what the files hold: the TDF and FBI text files, COB scripts, GAF images and
3DO models, which the files gate judges (section 2).

The crate reads and never writes game data. The account files of saved games, the packer, writing a loose file and the
current directory and drive of the process are not its business (section 2, "What the crate leaves out").

## 2. Interface

### The slots the crate backs (`interfaces/files.h`, version 3.0)

The files gate names each call after a slot (`docs/files-gate.md`, "Running a loader"). A loader may map a call onto an
interface of its own, since only values are judged. The slots the crate backs, and the call that judges each:

| Slot | Judged by the call |
| --- | --- |
| `OpenRead` | `open` |
| `Close` | `close` |
| `IsInArchive` | `inarchive` |
| `Seek`, `Tell` | `seek`, `tell` |
| `Read` | `read` |
| `Length` | `length` |
| `LengthByName` | `lengthbyname` |
| `ReadAt` | `readat` |
| `Load` | `load` |
| `FindFirst`, `FindNext`, `FindClose` | `find` |
| `CountDirectoryEntries` | `count` |
| `ListDirectory` | `list` |
| `FindFilesRecursive` | `tree` |
| `MatchWildcard` | `match` |

`AddArchive`, `DropMissingArchives` and `ResolveShadowedFiles` are judged together, as the mount sequence of `mount`
(`docs/files-gate.md`, "Running a loader", "The mount sequence"): the crate offers the sequence, and the slots each step
of it stands for are not called one by one. The record that `FindFirst` and `FindNext` fill is the find record of
`docs/module-abi.md`, section 17; the `find` call compares its name, its attributes (only the read-only and directory
bits) and its size.

No vector calls `LoadOpenFile` or `CloseArchive`: they are backed and not judged, and a difference there is not a verdict.
The four classes of this section are, then, backed and judged by a call (the table), judged together (the mount sequence),
backed and not judged (those two), and left out (the next subsection). `IsInArchive`, `Load`, `ListDirectory` and
`FindFilesRecursive` are not among the calls a module may import (`docs/module-abi.md`, section 17), and the crate backs them
all the same, for the engine and the gate.

### What the crate leaves out

- **Writing and the disk:** `OpenAppend`, `Create`, `Write`, `WriteBuffer`, `Remove`, `Rename` and `MakeDirectoryPath`
  belong to the host. That includes the read of an archived file that `OpenAppend` falls back to: no vector calls it.
- **The current directory and drive:** `GetCurrentDriveLetter`, `ChangeDrive`, `GetDriveDirectory`, `ChangeDirectory`,
  `SaveStartDirectory` and `GetStartDirectory` belong to the host. The gate's loader treats the game directory it is
  given as the directory every relative name is read against and the directory it mounts from.
- **The account files of saved games:** every `Bank` slot, from `BankInit` to `BankWriteBox`.
- **The packer:** `LzssCompress`, `LzssExpand`, `LzssDisablePreset` and `LzssEnablePreset`. The decompression of the
  chunks of an archived file is the crate's, and is judged by `reading` and `malformed`, though the packer's expander does
  the same work on its own data.
- **Writing archives and the other formats' writers.** The crate has none as a feature.

### The parsers

The crate has four readings that the files gate judges, of five formats (TDF and FBI are one). Each is made from a byte
buffer, with no operating-system call, so that a module (which is WebAssembly, `docs/module-abi.md`) can link them:

| Format | The reading the gate compares | Group |
| --- | --- | --- |
| TDF, and FBI (a TDF file) | the `tdf` call: sections, and each field's stored value, looked-up value, integer, fixed point number and double | `formats` |
| COB (the file, not the script machine) | the `cob` call | `cob` |
| GAF | the `gaf` call | `gaf` |
| 3DO | the `3do` call | `3do` |

The gate fixes the TDF grammar (comments, braces, separators, trimming, what can't be parsed) only through its files
`tdf`, `fbi` and `tdf_broken`, and the COB, GAF and 3DO layouts only as `docs/files-gate.md` states them.

The gate's calls reach a parser through `Load`: the file's bytes are what the parser reads, and a missing or empty file is
`null` (`docs/files-gate.md`, "Running a loader"). Where the game stops with an error on a file it can't parse, the
loader writes the `fatal` line the gate describes.

The files gate judges these readings and no other: a format it doesn't name has no vector here.

### The manifest entry

None. The crate is not a module, has no entry in the kit's `wasm/modules.json` and no slot in the tick.

### Events

None.

### Fuel

None: the crate is not metered.

### Arguments that aren't in the block

A call's arguments are the strings and integers of the gate's table, in `docs/files-gate.md`, "Running a loader". A name is
a sequence of bytes, and the gate's JSON writes a byte outside 0x20 to 0x7e as `\u00XX`, so a name or a value is compared
byte for byte.

## 3. State

The crate keeps its own mounted archives, search order and open handles for as long as it is used. It owns no field of the
state block and reads none. The gate's loader starts each run with nothing mounted and no file open.

## 4. Behaviour

Within one call, only the values it returns are observable. This spec restates no slot's behaviour: each slot of section 2 is
what the vectors of `reference/files/` and `docs/files-gate.md` say, group by group:

| Group | What it fixes |
| --- | --- |
| `mounting` | which archives are mounted, in what order, which are skipped, the limit on the `.hpi` archives, and a second `mount` |
| `lookup` | the file a name resolves to: the disk before the archives and an earlier archive before a later one, case, both separators, names stored twice, missing names and directories |
| `listing` | `find`, `count`, `list`, `tree` and `match` on the disk, in archives and across both, with the hidden entries left out |
| `reading` | `read`, `seek`, `tell`, `length`, `readat` and `load` on a loose file and on each way an archive stores a file, across block boundaries and at the end |
| `malformed` | the archives that are refused, those read anyway, and broken chunks |
| `formats`, `cob`, `gaf`, `3do` | the readings of section 2, "The parsers" |

The gate runner, `tools/filesgate.py`, belongs to the repository and is not in the kit (`docs/core-gate.md` says the same of the
core gate's programs): a loader is judged by the verdict it returns.

When the crate and a vector disagree the vector is right. When the spec or the kit leaves a vector unclear, that is a
`spec-question` (`CONTRIBUTING.md`, "Spec questions").

## 5. Exactness

- **The order of a disk listing, and of the mount sequence's groups:** names sorted with the ASCII letters `a` to `z`
  folded to upper case and the bytes compared as unsigned values (`docs/files-gate.md`, "The order of a disk listing").
- **The mount sequence:** `rev31.gp3`, then every `*.ccx`, then every `*.ufo`, then the `*.hpi` archives, each group in the
  order of a listing of the game directory. A mount adds at most ten `.hpi` archives: an archive that is refused, or is
  already mounted, does not count toward the ten, and a later `mount` goes on with those that are left (the `mounting`
  vectors `budget` and `budget_twice`).
- **Names:** an archive path is split at `\` only, and its components match without regard to case. A name on the disk
  also accepts `/` (the `lookup` vector `separators`: `units/arm.fbi` loads the loose file, while `units/core.fbi`, which only
  an archive holds, finds nothing; and `a/b.txt` loads the archive entry whose own name holds a `/`, while `a\b.txt` finds
  nothing).
- **A refused archive:** an archive is refused, and is not mounted, when it can't be opened, when its first four bytes are not
  `HAPI` or the four after them are not `00 00 01 00`, or when its last 36 bytes are not `Copyright `, four characters of any
  kind, and ` Cavedog Entertainment`, in that case. An archive is already mounted when its full path equals one mounted, without
  regard to case. The names the sequence looks for (`rev31.gp3`, `*.ccx`, `*.ufo`, `*.hpi`) match without regard to case.
- **`count` and `list`:** they search the path as `find` does with the disk first and then the archives (state -1,
  recursive 1), leave out `.` and `..`, and `list` keeps only the directories when its flag is set. `count` counts what
  `list` would list.
- **`tree`:** it searches `path\*` with the call's state and recursive arguments and takes the entries in the order `find` gives
  them: a file whose name matches the pattern (as `match` defines it) is added as `path\name`, and a directory is not added but
  searched at once, in the same way and only where it was found (a directory of the disk on the disk alone, one of an archive in
  that archive alone), with the same pattern and its own path in front. So the result is depth first, in find order.
- **`match`:** a pattern's `?` matches one character, its `*` any run, and letters match without regard to case (A to Z). The
  matcher keeps a list of positions in the pattern, in order, at most 100 long, starting with position 0, where one position can
  appear more than once. For each character of the string, each entry of the list is taken in turn, including those added
  while the character is being handled: an entry whose pattern character is `?` or equals the character advances by one
  (so a `*` of the pattern that meets a `*` of the string advances like any equal character); an entry at a `*` stays and
  adds the next position at the end of the list when the list holds fewer than 100 entries; any other entry is removed,
  the last entry takes its place and is taken next, and the match is 0 as soon as the list is empty. After the last
  character the match is 1 when some entry is at the end of the pattern or at a `*` that ends it, else 0. The `wildcards`
  calls 21 and 22 (a 150-character string against 60 `*a` pairs, and 151 characters against 120 stars and a `b`) give 0
  because the list is full and drops positions, where an unbounded matcher gives 1.
- **The numbers of a TDF field** (`docs/files-gate.md`, "The TDF reading"): the integer is C's `atoi` of the looked-up
  value (`runtime/vectors/atoi.bin`), the fixed point number is the double's value times 65536 converted as MSVC 5's
  `_ftol` does (`runtime/vectors/ftol.bin`, with the cases of a NaN, an infinity and a magnitude of 2^63 or more), and the
  double is the one MSVC 5's `atof` gives (`runtime/vectors/double_text.bin`), reported as its 64 bits, 16 lower-case hex digits, most significant first.
  `runtime/vectors/README.md` describes the vectors.
- **Hashes:** a `read`, `readat` and `load` value is the lower-case hex SHA-256 of the bytes, as the gate defines it.

## 6. Quirks

Each of these is stated by `docs/files-gate.md` and judged by the vectors the page names.

- **Q1.** A disk listing sorts with letters folded to upper case, so `_` and `[\]^` come after the letters: `armx.fbi`
  before `arm_x.fbi`.
- **Q2.** The fields of a TDF section keep a placement rule that depends on case: a name that differs only in case from
  earlier ones goes before all of them, a name equal, case included, to the first kept field whose name matches without regard to
  case replaces that field's value, and a lookup returns the first (`docs/files-gate.md`, "The TDF reading").
- **Q3.** A GAF file's entry count is its low 16 bits as a signed number.
- **Q4.** A compressed GAF row whose commands fall short of the width reads on into the bytes that follow it, and a row
  with a byte count of 0 stays transparent (`docs/files-gate.md`, "COB, GAF and 3DO").
- **Q5.** A 3DO piece's primitives are reordered as the page says before the reading is made.

## 7. Examples

The vectors are `reference/files/<group>.json`; each example below is one of them. Each recomputes from section 5.

- `mounting`, vector `base`, `mount`: the fixture holds `rev31.gp3`, `a.ccx`, `b.ccx`, `z.ufo`, and the archives `c.hpi`,
  `D.HPI`, `ex.hpi` and `e_x.hpi`. The `.hpi` group sorts as `C.HPI`, `D.HPI`, `EX.HPI`, `E_X.HPI` (Q1), and the value is
  `["rev31.gp3", "a.ccx", "b.ccx", "z.ufo", "c.hpi", "D.HPI", "ex.hpi", "e_x.hpi"]`. The fixture's `rev32.gp3`, a valid archive
  that the game does not mount, and `x.hpi`, which is not an archive, are not in it (vector `not_mounted`).
- `mounting`, vector `budget_twice`: the fixture holds twelve valid archives `h01.hpi` to `h12.hpi`, and `h05bad.hpi`,
  which is not an archive and sorts between `h05.hpi` and `h06.hpi`. The first `mount` adds ten archives, skipping
  `h05bad.hpi` without counting it, and gives `h01.hpi` to `h10.hpi`. The second skips the ten already mounted without
  counting them, adds `h11.hpi` and `h12.hpi`, and gives all twelve.
- `lookup`, vector `case`: `load` of `UNITS\CORE.FBI` and of `Units\Core.Fbi` both give `[32, "69d15473441d15724a6a737bf31ce4e3b3cc155d77f08a1c7524707433ae6f44"]`.
- `reading`, vector `exact`: after `seek` to 131067 on `data\exact.bin` (131072 bytes), `read` of 100 gives 5 bytes and `tell`
  gives 131072; after `seek` to -1, `tell` gives 131072.
- `reading`, vector `empty`: for a stored file of 0 bytes, `length` is 0, `read` of 10 gives `[0, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"]`, `lengthbyname` is 0, and `load` gives `[-1, null]` and `readat` gives `null`.
- `listing`, vector `wildcards`: `match` of `abc` against `*?` gives 1, of `a` against `*a*a` gives 0, and of `aaaa` against `*a*a` gives 1.

No vector covers `LoadOpenFile` and `CloseArchive`, the reads of the `malformed` COB, GAF and 3DO files, or the reads that
`docs/files-gate.md`, "Known limits", lists as not called (a read that merely asks for more bytes than an archived file
holds is called, and gives the bytes that remain, as the `reading` vector `exact` shows). The vectors also leave open how an
archive's chunk is checked beyond the six `malformed` fixtures (`load` or `readat` of a broken chunk, a later block failing in
the middle of a `read`, a chunk running into the footer), the case of a directory name on the disk, a `seek` to a position
below -1 or past the end of an archived file, a negative `read` size, a handle that isn't open, an `open` of a directory, a
search path longer than 255 bytes, a `find` state below -1, the `mode` of `AddArchive` and how `DropMissingArchives` and
`ResolveShadowedFiles` act apart from the mount sequence. The port follows its source for these, and the gate doesn't judge them.

## 8. Kit version

`interfaces-v193` and `reference-traces-v100`, the pair the files gate judges against, and the files interface at 3.0.
The files gate is complete from `reference-traces-v36`, with its nine groups `mounting`, `lookup`, `listing`, `reading`,
`malformed`, `formats`, `cob`, `gaf` and `3do`.
