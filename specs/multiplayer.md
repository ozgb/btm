# multiplayer

This is the contract of btm's multiplayer: one match played by people on different machines, kept in step by
lockstep. It states what a peer, a player and a file can observe: the programs' arguments, the datagrams between
peers, the lobby, the turns of a match, the sync hash, the viewer, the record of a match and the screens. How a peer
reads and writes its socket, its threads and its buffers are free. The behaviour is btm's own; nothing here reproduces
the original game's network play.

## 1. Role

Multiplayer lets up to ten players, people and computer players, play one match from several machines. One machine is
the host: it makes the match, admits guests that hold its invite's secret, and puts every player's commands in one
order. Every peer runs the whole match itself (`specs/engine-play.md`), applies the same commands before the same tick
and so computes the same match. Peers compare a hash of the state at fixed ticks, and a match whose peers stop agreeing
is stopped. Each peer writes a record of the match, from which it replays with no network.

## 2. Interface

Multiplayer adds four surfaces to the engine of `specs/engine-play.md`: the arguments of the two programs that play
it, the datagrams between peers, the `netlobby` group between the multiplayer build of the presentation module and the
core, and the files a peer writes.

### 2.1 The programs and their arguments

Two programs take part in a match between people: **btm-netplay**, a peer with no window, and **btm-playtest**, the windowed game. Both speak the same protocol and print the same session lines. Every line this section and section 4.1 quote is written to standard error, one line each, unless it says otherwise. In the quoted lines, QUOTED(s) is the text s between double quotes, with every `"` and `\` in it preceded by `\`.

#### btm-netplay

`btm-netplay --digest FILE`, with exactly these two arguments, prints the BLAKE3 hash of the file's bytes as 64 lower-case hex digits on standard output and exits 0; when the file cannot be read it prints `netplay: cannot read FILE: ERROR` and exits 2.

Otherwise the arguments are read left to right. An argument that does not start with `--` is the scenario file (the last one given counts). `--join` takes the next argument as its value unless that argument starts with `--` or ends with `.txt`; otherwise it stands alone. Every other option that takes a value takes the next argument.

| Argument | Values | Default | Effect |
| --- | --- | --- | --- |
| `--game DIR` | directory | (required) | the game data directory; its archives make the data digest (5.2) |
| `--out DIR` | directory | (required) | where `invite.txt`, `port.txt`, `lockstep.txt`, `record.txt` and the record go; made when absent |
| `--host` | | off | host a match |
| `--join [CODE]` | an invite code, or `127.0.0.1:PORT` with `--secret` | | join the host of the code; with no value the code is read from standard input |
| scenario file | path | | the host's match text; for a guest, a match text of its own whose hash goes in its `Hello` |
| `--map NAME` | a map name, at most 64 bytes, no control character | | a host's match made of the flags in the place of a scenario file |
| `--players N` | 2 to 10 | 2 | the people the host waits for (itself included) |
| `--sides LIST` | comma-separated `ARM`/`CORE`, any case | ARM for even slots, CORE for odd | with `--map`: the side of each slot |
| `--commander-death N` | 0 or 1 | 1 | with `--map`: written into the match text |
| `--ticks N` | 1 to 4294967295 | 4000000 | with `--map`: the match's length |
| `--slot N` | 0 to 9 | any | the slot asked for (a guest) or played (a host); 10 or more is refused |
| `--name S` | text | empty | the player's name, cut to 20 bytes with control characters made spaces |
| `--port P` | 0 to 65535 (larger counts as 65535) | 0 | the host's UDP port; 0 lets the system choose. A guest ignores it |
| `--lan` | | off | the code holds this machine's address on its network |
| `--advertise IP` | IPv4 address | | the code holds IP; a loopback IP also binds the socket to 127.0.0.1 |
| `--stun HOST:PORT` | repeatable | the two servers of 4.1 | the STUN servers asked; any given replace the defaults |
| `--no-stun` | | off | no STUN server is asked, by the host or for a reply code |
| `--no-portmap` | | off | the host does not ask its router to forward its port |
| `--lobby` | | | the host fixes the match only when `start` is typed |
| `--auto-start` | | on | the host fixes the match when `--players` people are in |
| `--secret HEX` | 10 hex digits | random | the session secret (a test knob) |
| `--reply-after-ms N` | milliseconds | 5000 | how long a guest waits for a `Welcome` before making a reply code |
| `--deaf` | | off | test knob: the host answers no `Hello` until a reply code is typed |
| `--tick-ms N`, `--delay N`, `--hash-every N`, `--drop-ms N` | | 33, 2, 30, 15000 | the match's pace and checks (4.3, 4.4) |
| `--replay FILE`, `--to-end` | | none, off | plays a record with no network (4.9) |
| `--ai-mod FILE` | | none | the computer-player mod a match names (4.8) |

Refusals of the arguments, each printed alone (exit 2):

| Condition | Printed |
| --- | --- |
| an option that needs a value is last | `OPTION needs a value` |
| a number that is not one | `VALUE is not a number` |
| an unknown option | `unknown option OPTION` then the usage text |
| no `--game` or no `--out`; both or neither of `--host` and `--join`; `--host` with neither a scenario nor `--map` | the usage text |
| `--map` without `--host`, or with a scenario | `--map is for a host, in the place of a scenario file` |
| `--slot` 10 or more | `--slot is 0 to 9` |
| `--secret` not hex, or of an odd length | `--secret is hex` |
| `--secret` not 5 bytes | `--secret is 5 bytes (10 hex digits)` |
| a host's `--players` outside 2 to 10 | `--players is 2 to 10` |
| a host with `--lan` and `--advertise` | `--lan and --advertise are two answers to one question` |
| `--commander-death` above 1 (with `--map`) | `--commander-death is 0 (the match goes on) or 1 (a commander's death ends its player); the respawn is not played between people yet` |
| a side that is not ARM or CORE | `--sides takes ARM and CORE, not SIDE` |
| an empty, too long or control-character map name | `--map needs the name of a map` |

Refusals when the session begins (exit 2 for btm-netplay; exit 1 with `btm-playtest: ` before them for btm-playtest):

| Condition | Printed |
| --- | --- |
| `--out` cannot be made | `netplay: cannot make DIR: ERROR` |
| the scenario file cannot be read | `netplay: cannot read PATH: ERROR` |
| `--map` with a `--slot` other than 0 | `netplay: with --map the host is slot 0` |
| `--map` names no map of the game data | `netplay: the game data has no map named QUOTED(map)` (when the maps cannot be listed: `netplay: the maps of the game data could not be listed; the map is not checked`, and the host goes on) |
| the match text is longer than 4096 bytes | `netplay: the scenario is longer than a match may be (4096 bytes)` |
| the scenario has no `playerN.controller human` line | `netplay: the scenario has no slot of a person` |
| `--slot` is not a person's slot | `netplay: slot S is not a person's in this scenario` |
| fewer person slots than `--players` | `netplay: the scenario has N slots of people, and --players is P` |
| the socket cannot be bound | `netplay: cannot bind: ERROR` |
| no address for the code | see 4.1 |

The usage text is exactly:

```text
usage: btm-netplay --game DIR --out DIR --host scenario.txt [--players N] (--lan | --advertise IP | --stun HOST:PORT) [--port P] [--lobby]
       btm-netplay --game DIR --out DIR --host --map NAME [--players N] [--sides ARM,CORE,...] [--commander-death 0|1] [--ticks N] (--lan | ...)
       btm-netplay --game DIR --out DIR --join [CODE]     (with no code, it is asked for: prefer that, it keeps the code out of the shell's history)
       btm-netplay --game DIR --out DIR --replay FILE
  --lobby: the host waits for `start` on its terminal (there also `map NAME`, `kick SLOT`, `players`) instead of starting when --players have joined
```

#### btm-playtest

btm-playtest takes the game's own arguments (`--game`, `--size`, `--fullscreen`, `--whole-steps`, `--keep-running`, `--fps`, `--headless`, `--script`, `--shots`, `--frames`, `--realtime`; see the host specs) and these for a match between people. With neither `--host` nor `--join` the game starts at its menus, from which multiplayer is entered (4.1). `--join` takes the next argument as its value unless it starts with `--`. An argument it does not know is refused with `unknown argument ARG`.

| Argument | Values | Default | Effect |
| --- | --- | --- | --- |
| `--game DIR` | directory | `$TA_DIR`, else `HOME/.ta` (`USERPROFILE` when there is no `HOME`) | the game data; refused with `no game directory DIR` when it is not a directory |
| `--host` | | off | host; needs `--map` or `--scenario` |
| `--map NAME` | | | the match made of the flags (ignored when `--scenario` is given) |
| `--scenario FILE` | | | the match is the file's |
| `--players N` | 2 to 10 | 2 | as btm-netplay |
| `--sides LIST`, `--commander-death N` | | as btm-netplay | as btm-netplay; the match length is 4000000 ticks |
| `--lan`, `--advertise IP`, `--stun HOST:PORT`, `--no-stun` | | | as btm-netplay; `--advertise` wins over `--lan` when both are given |
| `--port P`, `--name S`, `--delay N`, `--tick-ms N` | | 0, empty, 2, 33 | as btm-netplay |
| `--slot N` | number | any | as btm-netplay, but not range-checked: values above 200 count as 200; a host then fails with `netplay: slot S is not a person's in this scenario`, a guest's `Hello` is refused with reason 3 |
| `--secret HEX` | exactly 10 hex digits | random | as btm-netplay; refused with `--secret is 10 hex digits` |
| `--auto-start` | | **off** | the host fixes the match when `--players` are in; without it the host's terminal waits for `start` |
| `--join [CODE]` | | | as btm-netplay |
| `--net-out DIR` | directory | `btm-net` | btm-netplay's `--out` |

`--host` with `--join` is refused with `--host and --join are two different things`; `--host` with neither `--map` nor `--scenario` with `--host needs --map NAME or --scenario FILE`. btm-playtest has no `--no-portmap`, `--lobby`, `--hash-every`, `--drop-ms`, `--reply-after-ms`, `--deaf`, `--ai-mod` or `--ticks`: those keep their defaults. The join, or the host's code, happens before any window opens.

#### Standard input

| Who | What is read |
| --- | --- |
| a guest given `--join` with no value | `invite code: ` is printed (no line end), then one line is read: the code, or `127.0.0.1:PORT` |
| a host started from the command line | every line, until the end of input, is a lobby command (`start`, `map NAME`, `kick SLOT`, `players`, ...: see the lobby) or a guest's reply code (4.1) |

#### Exit codes

| Program | Code | Meaning |
| --- | --- | --- |
| btm-netplay | 0 | the match reached its last tick or was decided (`lockstep.txt` says `reached tick` or `the match is over`) |
| btm-netplay | 2 | an argument was refused, or the session could not begin (the reason is printed: a file that cannot be read, a socket that cannot be bound, no address for the code, a bad code, ...) |
| btm-netplay | 3 | a desync (`lockstep.txt` says `desync`); with `--replay`, also a record that did not reach its end |
| btm-netplay | 4 | the join failed before tick 1, or the match ended in any other way |
| btm-playtest | 0 | the program ended normally |
| btm-playtest | 1 | anything failed; `btm-playtest: REASON` is printed. A failed join's REASON is `lockstep: ended before tick 1: WHY` |

A failed join of btm-netplay prints `lockstep: ended before tick 1: WHY` and writes that line, with a line end, to `OUT/lockstep.txt`.

### 2.2 The wire

Peers talk in UDP datagrams, each peer through one socket. Every datagram of the protocol is one frame (section 5.1):
a 20-byte header, a body and an 8-byte tag. The join's packets (section 4.1) are tagged with the hello key, a match's
packets with the key of their link's direction (section 4.10). A peer also speaks STUN (RFC 5389) to public servers,
NAT-PMP (RFC 6886) and UPnP IGD (SSDP, then SOAP over HTTP) to its router, and the discovery datagrams of section 5.2 on
the local network.

### 2.3 The netlobby group

Only the multiplayer build of the presentation module imports this group; the plain build imports nothing of it. The group's major version is **1**. Its four imports, with the kinds the manifest gives them (arguments, then the result):

| Import | Arguments | Result | What it does |
| --- | --- | --- | --- |
| `State` | `linear`, `int` | `int` | gives the session as one record (section 5.4, "The session record") |
| `Act` | `int`, `int`, `int`, `linear`, `int` | `int` | asks the network side to do something: a kind, two numbers and a text |
| `ClipboardGet` | `linear`, `int` | `int` | copies the system clipboard's text into the module's memory |
| `ClipboardSet` | `linear`, `int` | `int` | puts a text from the module's memory on the system clipboard |

The manifest entry the multiplayer build adds, in full:

~~~json
{
  "majors": { "netlobby": 1 },
  "imports": {
    "netlobby": {
      "State": [["linear", "int"], "int"],
      "Act": [["int", "int", "int", "linear", "int"], "int"],
      "ClipboardGet": [["linear", "int"], "int"],
      "ClipboardSet": [["linear", "int"], "int"]
    }
  }
}
~~~

The core declares the group, with the same major and kinds, only to a machine that loads the multiplayer build. With no network side installed, every call answers "multiplayer is not available": `State` returns 0 and writes nothing, `Act` returns 0, `ClipboardGet` returns 0 and writes nothing, `ClipboardSet` returns 0.

**`State(buf, cap)`.** The result is the length L of the whole record. The record is written at `buf` only when L > 0, L ≤ `cap` and the L bytes from `buf` lie in the module's memory; otherwise nothing is written and L is still returned. Each call first takes in what the session did since the last call, so two calls in a row can give different records. The module always calls it with `cap` 4096. It treats a result of 0 or less, a result above 4096, a first byte other than 3, or a record that ends before its last field, as "no session record": it then shows no session.

**`Act(kind, a, b, ptr, len)`.** `len` is taken as at most 4096. The text is the `len` bytes at `ptr`, or empty when `len` is 0 or the bytes do not lie in the module's memory. The text is read as UTF-8 (an invalid sequence becomes U+FFFD) and stripped of white space at both ends. The result is 1 when the request is taken and 0 when it is refused; a refusal that has a reason puts it in the record's failure text. Each call first takes in what the session did since the last call. The kinds:

| Kind | Name | `a` | `b` | Text | Result 1 when | Effect |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | host on the local network | | | | no session and no match exist | a session starts as host on the local network (section 4.2) |
| 2 | host over the internet | | | | no session and no match exist | a session starts as host over the internet: the public servers named in the record's internet notice are asked for this machine's outside address |
| 3 | join with a code | | | the invite code | no session and no match exist, and the text is a valid invite code | a session starts as guest of the code's host. A code that is not valid is refused at once: nothing is sent, and the failure text is the reason as a sentence (section 5.4) |
| 4 | set the name | | | the name | the cleaned name is not empty and does not look like a code | the name becomes the player's name. Refused: failure text `Type a name first.` (empty) or `This box is for your name, as the other players will see it. The invite code goes in the box that asks for the code.` (looks like a code) |
| 5 | set the map | | | the map's name | a session exists | the host's lobby is sent `map NAME` (section 4.2) |
| 6 | set an option | option 1 to 4 | value | | a session exists and `a` is 1 to 4 | the host's lobby is sent: 1 `option commander_death V` (V is 1 when `b` is not 0, else 0); 2 `option start_positions fixed` or `random` (`b` not 0, or 0); 3 `option mapping V` (as 1); 4 `option los V` (`b` clamped to 0 to 2) |
| 7 | set a seat's side | lobby slot | 0 ARM, 1 CORE | | see "Seat changes" below | |
| 8 | remove a guest | lobby slot | | | a session exists | the host's lobby is sent `kick S`, S being `a` clamped to 0 to 9 |
| 9 | start | | | | a session exists | the host's lobby is sent `start` |
| 10 | give a reply code | | | the reply code | a session exists | a text whose first three letters, in either case, are `BTM` is sent to the host's lobby as a line (section 4.2); any other text adds the room line `Only a player's reply code can be pasted there.` and the result is 1 |
| 11 | leave | | | | always | the session is left and the others are told at once; the phase becomes 0 and the role 0 |
| 12 | the score screen was left | | | | always | after a match the core goes back to the menus |
| 13 | a failure was read | | | | always | the phase becomes 0, the failure text and the room's message lines are emptied, the role becomes 0 |
| 14 | copy the code again | | | ignored | always | when the session has an invite code and the clipboard takes it: the code is put on the clipboard and the room lines `The invite code is on the clipboard again:` and the code are added |
| 15 | set a seat's colour | lobby slot | 0 to 9 | | see "Seat changes" | |
| 16 | set a seat's team | lobby slot | 0 none, 1 to 4 | | see "Seat changes" | |
| 17 | computer player in a seat, or out | lobby slot | 1 in, 0 out | | the role is host and a session exists | the host's lobby is sent `computer S` (`b` not 0) or `open S` (`b` 0), S being `a` clamped to 0 to 9. For a guest the result is 0 |
| 18 | Select Connection is open or closed | 1 open, 0 closed | | | always | while it is open and there is no session and no match, games on the local network are looked for and listed in the record |
| 19 | join a game of the found list | the game's number | | | the list has a game of that number, and the join of its code is taken (as kind 3) | refused when the number is not on the list: failure text `That game is no longer on the network.` |
| 20 | check a code | | | the code | the text is a valid invite code | nothing is sent; a code that is not valid puts the reason, as a sentence, in the failure text |
| any other | | | | | never | |

**Seat changes (kinds 7, 15, 16).** The result is 0, and nothing is sent, when `a` is not 0 to 255, the room has no seat of lobby slot `a`, the seat is neither this player's own nor (for the host) a computer player's, or `b` is out of range (side 0 to 1, colour 0 to 9, team 0 to 4). Otherwise: the host's lobby is sent `side S ARM` or `side S CORE`, `color S V`, `team S V`; a guest's own change goes to the host as a seat request (`side V`, `color V`, `team V`), and the result is 1 when the line could be passed on. A colour another taken seat has is still sent; the host refuses it (section 4.2).

**`ClipboardGet(buf, cap)`.** The clipboard's text as UTF-8, with L its length in bytes. Let n = min(L, `cap`). When n > 0 and the n bytes from `buf` lie in the module's memory, the first n bytes are written there (a character can be cut) and the result is n; otherwise nothing is written and the result is 0. No clipboard, or no text on it, gives 0. The module calls it with `cap` 255 for Ctrl+V (section 4.11).

**`ClipboardSet(ptr, len)`.** `len` is taken as at most 4096; the bytes are read as for `Act` and as UTF-8 with U+FFFD for an invalid sequence. The result is 1 when the clipboard took the text, else 0. The module's screens never call it.

**What the network side puts on the clipboard by itself.** The host's invite code, the first time the session has one; a guest's reply code, each time it appears or changes; the invite code again on kind 14.

**When the module calls the group.** `State`: once in each frame of a screen of the multiplayer menus (before the frame's update), when Select Connection opens, when a way in is chosen, before each wait box and each refused action's box, and in each battle frame of a match between people (for the notice). `Act`: for the clicks of section 4.11, and kind 12 from the score screen's main menu button after every match, a single-player one too (it has no effect then). `ClipboardGet`: on Ctrl+V in a text input.

### 2.4 Files a peer writes

A peer writes into one output folder: the folder given as `--out DIR` to `btm-netplay`, or as `--net-out DIR` to
`btm-playtest` (default `btm-net`, in the working directory); the menus of `btm-playtest` use the same folder. No
name, map name or other text a peer was sent reaches a path: every name below is made of fixed words, a time stamp, a
tick and a slot.

| File or folder | Written by | When | Format |
| --- | --- | --- | --- |
| `replays/` | every peer | when the match is fixed (a host) or its text has arrived (a guest), before the load | a folder, made if missing |
| `replays/match-<stamp>-slot<p>.btmrec` | every peer | created with the folder; lines added as the match goes (4.9) | the record, section 4.9. `<stamp>` is the UTC date and time of creation as `YYYYMMDD-HHMMSS`; `<p>` is the peer's slot in the fixed match |
| `record.txt` | every peer | right after the record is created | one line: the record's path as `<out>/replays/<name>`, then LF |
| `scenario.txt` | `btm-netplay` | before the match loads, and before a replay | the match text (4.8) followed by the line `local_player <p>` |
| `trace.txt`, `events.txt` | `btm-netplay` (the headless core) | when the match ends | the trace and the sim event digest of a test-mode run (`specs/engine-play.md`, 4.10); the trace's rows are the judged `tick` hash, not the sync hash |
| `lockstep.txt` | every program that plays a match between people, and the headless core under a lockstep source | when the match ends, or when a join fails before tick 1 | one line, then LF: why the match ended (table below) |
| `desync-<T>-slot<p>/` | a peer that is told of a desync | when it stops for the desync | a folder of three files (below). `<T>` is the tick the desync is named at, `<p>` the peer's slot |
| `invite.txt` | a host | when its invite code is made | the code, then LF |
| `port.txt` | a host | with `invite.txt` | the UDP port it listens on, in decimal, then LF |
| `player-name.txt` | the menus | when the player sets a name | the name, then LF; read back as the name when the menus open |

Every file is written whole, replacing an older file of the same name, except the record, which grows line by line.

**The desync folder** `desync-<T>-slot<p>/` holds:

| File | Content |
| --- | --- |
| `sections.txt` | one line per section of the sync hash's walk, in walk order: `<name> <h>`, `<h>` 16 lowercase hex digits, the section's standalone hash (4.5) |
| `state.bin` | the bytes of memory from address 0 to the top of the state block, as they are when the dump is made |
| `tick.txt` | three lines: `named <T>`, `dumped_after <N>`, `slot <p>`; `<N>` is the last tick the peer played, later than or equal to `<T>` |

Two peers' dumps of one desync are of different ticks in general; their `sections.txt` show which section differs.
A replay (4.9) writes no dump.

**`lockstep.txt`**, by writer:

| Writer | Line |
| --- | --- |
| the headless core under a source that is the network | `<message>; <k> datagrams refused`, `<message>` from the table of 4.9, "What a headless match says" |
| the headless core replaying a record (4.9) | `<message>; <replay status>` (4.9) |
| `btm-netplay`, a join that fails before the match | `lockstep: ended before tick 1: <reason>` |
| `btm-playtest --host` or `--join` | `lockstep: <reason>; <k> datagrams refused`, `<reason>` from the table of 4.9, "What a windowed match says" |
| `btm-playtest`, a match started from its menus | `lockstep: <reason>; <status>`, or `lockstep: <error>` when the match failed |

### 2.5 Events

None. A multiplayer match records the sim events of `specs/engine-core.md`, section 4.5, and no kind of its own.

## 3. State

### 3.1 The state of a peer

A match over the network has one **host** and one to nine **guests**. Each guest has one **link**, to the host; guests send
nothing to each other. A link is named by its **link id** (64 bits, chosen at random by the host at the join) and has two
**directions**, guest to host and host to guest, each with its own key and its own packet numbers. A **slot** is a player's
number in the match, 0 to 9. Times are milliseconds of the peer's own clock. A **pass** is one round in which a peer takes
in what has arrived and sends what is due; a peer makes a pass after each datagram it receives and at least every 2 ms.

What follows is what each peer keeps from the moment the guest is welcomed until its socket closes.

**The host, once per match.**

| State | At the start | Changes |
| --- | --- | --- |
| last tick closed | 0 | becomes *t* when the host closes tick *t* |
| next tick to close | 1 (the first tick) | one more at each close |
| input delay *D* | the host's setting: 2 by default, at most 60 | never |
| hash interval *H* | the host's setting: 30 by default, 1 to 100000 | never |
| tick length | 33 ms by default, at least 1 | never |
| game speed *s* | 10 | becomes *v* when the host closes a bundle that holds a decodable `Speed` *v* |
| started | no | yes when the clock starts (4.3, "The start") |
| next tick due | — | set when the clock starts, after each close, on each pause change, and on catch-up (4.3, "Turns") |
| paused | no | turned over by an odd number of pause requests in one pass |
| pause requests | 0 | one more for each request; back to 0 at every pass |
| the host's own held commands | none | each command of the host's player waits with a due tick (4.3, "Bundles") |
| per slot: commands waiting for a bundle | empty | a guest's commands as they are taken; at most 512 of a guest slot |
| per slot: leaving state | playing | playing, then leaving (its `Leave` not yet in a bundle), then left |
| own sync hashes | none | (tick, hash) for each tick the host hashes; only the 256 of the highest ticks are kept |
| early guest hashes | none | per tick, at most one (slot, hash) per slot, for ticks the host has not hashed yet |
| compared count | 0 per tick | per tick, how many guest hashes were compared with the host's |
| verdict | none | the first desync found (4.4); never changes after |
| closed bundles not yet played here | none | the host's own match takes them in tick order |
| last tick of the match | the `ticks` value of the match's text, 0 when it has none | never |
| datagrams refused | 0 | one more for each datagram refused (4.3, "Receiving a datagram") |

**The host, per link.**

| State | At the start | Changes |
| --- | --- | --- |
| slot | the guest's slot | may change before tick 1 is closed, never after |
| link id, keys of both directions | from the join | never |
| guest's address | where its hello came from | the source of each packet that is the newest of the link so far |
| next packet number to send | 0 | one more per datagram sent on the link |
| packet numbers taken | none | the replay window (section 5.1) |
| next command number expected | 0 | one more per command taken |
| unacknowledged bundles | none, the first being of the next tick to close | each closed bundle is added; acknowledged bundles leave; at most 3600 |
| next hash number expected | 0 | one more per hash taken |
| last heard | the time the link was made | each valid packet of the link, and each lobby packet of the guest |
| last flight sent | none | the time of each flight (4.3, "Flights") |
| something new | yes | set by the events of 4.3, "Flights"; cleared by a flight |
| behind since | none | the time the host first saw the guest stalled; cleared by an `Input` that ends the stall |
| pending pongs | none | the time of each `Ping`, at most 4 |
| gone | no | yes when the guest is dropped; a gone link takes no packet and sends none |
| loaded | no | yes when the guest's hash of tick 0 is taken |

**A guest.**

| State | At the start | Changes |
| --- | --- | --- |
| link id, keys of both directions, input delay, hash interval, first tick | from the host's welcome (first tick 1) | never |
| host's address | the address it joined | the source of each packet that is the newest of the link so far |
| next packet number to send | 0 | one more per datagram sent |
| packet numbers taken | none | the replay window (section 5.1) |
| unacknowledged commands | none, the first numbered 0 | each command of its player is added; acknowledged ones leave; at most 256 |
| next bundle tick expected | the first tick (1) | one more per bundle taken |
| bundles not yet played | none | bundles taken in order wait here until played; more than 900 ends the match |
| unacknowledged hashes | none, the first numbered 0 | (tick, hash) of each tick it hashes; acknowledged ones leave; at most 4096 |
| last tick played | 0 | the tick of each bundle played |
| host paused | no | the `paused` byte of each `State` of the host |
| last new bundle | the time it was welcomed | each packet that brings a bundle not taken before |
| last heard | the time it was welcomed | each valid packet of the link |
| last flight sent | none | the time of each flight |
| something new | yes | set by the events of 4.3, "Flights"; cleared by a flight |
| verdict | none | the first decodable `Verdict` received; never changes after |
| why its match ended | none | 4.3, "Timeouts and drops" |
| datagrams refused | 0 | one more for each datagram refused |

### 3.2 What a multiplayer match changes in the state block

A match between people uses the state block of a single-player match (`specs/engine-play.md`, section 3) with these
differences. The **seat** is the peer's own player: the `local_player` of its scenario text (4.8), 0 when the text
has none, and 9 when it names a higher slot. The seat is not a field of the state block. *Nobody* is player 10, the
neutral record after the ten.

| Record and field | Type | In a single-player match | In a multiplayer match |
| --- | --- | --- | --- |
| `Game.localPlayer` | u8 | the local player, set at the setup | the seat after the load and between ticks; 10 during a tick's logic; the issuer while its command is delivered; 10 while fixtures and `Leave` are applied (4.6) |
| `Game.playerIndex` | u8 | the viewed player | the seat after the load and between ticks; changes during a tick's logic and during deliveries by the rules of 4.6 |
| `Unit.flags`, bits 8, 9, 10 (0x100 on radar, 0x200 on sonar, 0x400 jammed; `specs/los_radar.md`) | u32 | computed for the viewed player | at any time they hold the bits of the player `Game.playerIndex` names; the bits of the other players are kept outside the state block and put in when that player is viewed (4.6) |
| `Player.displayTimer` | i32 | the viewed player's record gains 30 each tick when below the tick counter (`specs/engine-play.md`, 4.4) | that write is made for the seat's record only, after each tick (4.6); during the tick it is made for nobody |
| `Game.viewDirtyFlags_142f1`, bit 2 (0x4) | u8 | written by `los_radar.RecordRadarMapped` | cleared in the turn of a player other than the seat, in place of that call (4.6) |
| `Game.gameSpeed`, `Game.effectiveGameSpeed` | u16 each | written by the module's speed requests | the module's requests do not write them; a delivered `Speed` command does (4.7) |
| `Game.endGameFlags`, `Game.endGameVictory` | u16, u8 | set by the players module for the local player | in the windowed loop, set after the tick the match is decided at: `endGameFlags` gains 0x4 and 0x20 (the seat is still in) or 0x40 (it is out); `endGameVictory` becomes 1 or 0 alike |

The sync hash (4.5) reads these fields with the values of the mask; the judged `tick` hash reads them as they are.

What validation and the end of a match read: `Game.units` (the unit table), `Game.poolCount` (u16, the number of
unit slots), and of each `Player` record `unitsBegin` and `unitsEnd` (references to the first and the last unit of
its range), `active` (u32), `type` (u8), `unitCount` (u16), `unitsCreated` (u32) and `allied` (11 bytes).

## 4. Behaviour

The sections follow a match through its life: setup, the lobby, the turns and their checks, the sync hash and the
viewer, commands, the match text, the record, security, and what the player sees.

### 4.1 Session setup

Every peer uses one UDP socket over IPv4 for the whole session: the join, the lobby and the match go through the same socket and port. A datagram of more than 1200 bytes is dropped unread.

#### Entering multiplayer

| Way in | Role | Address in the code |
| --- | --- | --- |
| `--host` with `--advertise IP` | host | IP and the socket's port |
| `--host` with `--lan` | host | this machine's address on its network (the source address the system would use towards 192.0.2.1; nothing is sent) and the port |
| `--host` with neither | host "over the internet" | what STUN reports, or the port the router forwards (below) |
| `--host --no-stun` with neither | | refused: `netplay: with --no-stun, say --lan or --advertise IP: the code needs an address` |
| `--join` | guest | |
| the menus: host over the internet | host | as `--host` with neither flag; the menus first show the notice below with OK and Cancel; the room has 4 seats and waits for its host's start |
| the menus: host on the local network | host | as `--host --lan`; it also answers discovery (below) |
| the menus: join with a code, or a game of the list | guest | as `--join CODE`; a code that does not decode is refused on the spot and nothing is sent |

The menus' notice before hosting over the internet, with LIST the server names without their ports (`A`, `A and B`, or `A, B and C`; `one public server` and `is` when there is one server, `public servers` and `are` otherwise):

> To host over the internet, public servers (LIST) are asked what address this machine has from outside. They see this machine's public IP address and nothing else.
>
> OK asks them. Cancel asks nobody.

**The host.** In order:

1. The socket is bound: to 127.0.0.1 when `--advertise` names a loopback address, otherwise to every interface; on `--port`, or a port the system chooses.
2. The code's address is found (table above; STUN and the router's port below).
3. The secret is `--secret`, or 5 bytes from the system's random source.
4. It prints, in this order: `netplay: this build is COMMIT` (COMMIT: the first 12 hex digits of the commit the program was built from, followed by `-dirty` when the build had uncommitted changes, or `unknown`); then `netplay: hosting as slot S; it begins the match when N more have joined. The invite code:` (N = players − 1), or with `--lobby` `netplay: hosting as slot S; type start when everyone has joined (players, map NAME, kick SLOT also work). The invite code:`; then, when the router forwards the port, `netplay: the router forwards this port: the code is all a player needs.`, or when it does not and the code's address is public, `netplay: the router did not forward the port. If a guest cannot get through, it will show a reply code: paste it here and press Enter.`; then four spaces and the code; then `netplay: the code holds this machine's KIND address (ADDR:PORT) and the session's secret, readable by anyone who sees it. Give it only to the people invited.` (KIND `private` or `public`, 4.10).
5. It writes the code and a line end to `OUT/invite.txt`, and the port and a line end to `OUT/port.txt`.
6. It answers `Hello`s (below) until the match's clock starts.

**The guest.** In order:

1. The code is `--join`'s value or the line read (2.1). A value that is an address is taken only when it is a loopback address and `--secret` is given; otherwise `netplay: an address in place of a code is for tests on this machine; join another machine with its invite code` or `netplay: an address in place of a code needs --secret`. A code that does not decode fails with `netplay: TEXT`, TEXT from the table of refusals below.
2. When the code's "maps per destination" bit is set: `netplay: the code says the host's router maps per destination: joining works only if the host forwarded its port`.
3. The socket is bound to an ephemeral port: on 127.0.0.1 when the host's address is loopback, otherwise on every interface.
4. It prints `netplay: this build is COMMIT` and `netplay: joining the host at ADDR:PORT`.
5. It sends `Hello` and waits for the `Welcome` (Joining, below).

#### The invite code

The code carries 100 bits: a format number (1), a "the router forwards the port" bit, a "the router maps per destination" bit, the host's IPv4 address, its UDP port, the 40-bit session secret, and an 8-bit CRC of the 92 bits before it (layout in 5.2). It is written `BTM-` and 20 characters of Crockford's Base32 alphabet `0123456789ABCDEFGHJKMNPQRSTVWXYZ`, in five groups of four separated by `-`: 28 characters in all, for example `BTM-8ZR0-000G-0281-081G-81EM`.

A code is read as a person may type it: whitespace and `-` anywhere are ignored, letters in either case, `O` is read as 0, `I` and `L` as 1, and the prefix `BTM` may be left out. The CRC refuses every code with one character changed. Refusals, in the order they are checked:

| Condition | Text |
| --- | --- |
| 32 characters after the prefix (an earlier form) | `this code is from another version of the program` |
| not 20 characters after the prefix | `the code is not complete: it is BTM- and 20 more characters` |
| a character outside the alphabet (after the look-alikes) | `the code has a character no code has: 'C'` (C as typed, in single quotes) |
| the CRC does not match | `the code was mistyped somewhere` |
| the format is not 1 | `this code is from another version of the program` |
| port 0, or address 0.0.0.0, 255.255.255.255 or a multicast address | `the code holds an address nothing can be sent to` |

A **reply code** has the same form: the guest's outside address and port, the same secret, the "maps per destination" bit of the guest's router, and the "forwards" bit clear.

#### Joining

All the join's packets are tagged with the **hello key**, made of the secret alone (4.10); a link's packets after the `Welcome` are tagged with the link's keys. Layouts are in 5.2.

**1. `Hello`** (guest to host). The guest draws a 16-byte nonce and a fresh X25519 key pair and sends one `Hello` holding: the nonce, the protocol number 5, the slot asked for (`--slot`, or 255 for any), the hash of its own match text (32 zero bytes when it has none), its build digest and data digest (5.2), its X25519 public key, and its name. The same datagram is sent at once and again every 250 ms.

**2. The host's answer.** The host answers a `Hello` at the address it came from. The first row that applies decides:

| Condition | Answer |
| --- | --- |
| the host runs with `--deaf` and no reply code has been typed | none |
| the source (address and port) is shut out for guessing (4.10) | none |
| the tag is not the hello key's, the type is not `Hello`, or the body is malformed | none; counted as a wrong guess (4.10) |
| the protocol byte is not 5 | `Welcome` refused, reason 1 |
| the nonce is of a guest that has joined | the same `Welcome` as before (same host nonce, key, link id and slot) |
| the nonce is of a guest the host removed | refused, reason 4 |
| the match-text hash is neither zero nor the hash of the host's base match text | refused, reason 2 |
| the data digest differs and the host's environment has no `BTM_NET_ALLOW_MISMATCH` | refused, reason 6 |
| the match's clock has started, or the match is not fixed and players − 1 guests have joined | refused, reason 4 |
| no slot: with 255, no free slot; otherwise the slot asked for is not free | refused, reason 4 when 255 was asked or the match is fixed, otherwise reason 3 |
| the guest's public key gives an all-zero X25519 shared value | none |
| otherwise | `Welcome` joined |

A free slot is, before the match is fixed, a person's slot of the host's base match (a `playerN.controller human` line) that is not the host's, not given to a computer player, and not taken by a guest; after it is fixed, a slot of the match whose player has left. With 255 the lowest free slot is given.

A joined `Welcome` holds: the guest's nonce, the host's 16-byte nonce, the host's X25519 public key for this link, a random 64-bit link id, the slot, 32 zero bytes, a text length of 0, the first tick 1, the input delay and the hash interval. The host prints `netplay: slot S joined as QUOTED(name)`. When the guest's build digest differs from the host's it is taken all the same, and the host prints `netplay: warning: slot S (QUOTED(name)) runs another build of the program; the match may go out of step` (the menus' room shows `Warning: NAME runs another build of the program. The match may go out of step.`). After the match is fixed it also prints `netplay: slot S takes the place of a player who left; the match keeps the name it was fixed with`. Reason 5 is never sent.

**3. The guest's side.** Each datagram the guest receives is examined:

| Datagram | Effect |
| --- | --- |
| any datagram from the host's address | the host's address is marked as answering |
| a `Punch` tagged with the hello key | the first one prints `netplay: the host's punch arrived from ADDR:PORT` |
| a refused `Welcome` carrying this guest's nonce | the join fails: `the host answered but refused: TEXT` |
| a joined `Welcome` carrying this guest's nonce, with hash interval not 0, delay at most 60, slot below 10 and text length at most 4096 | joined |
| anything else | ignored |

| Reason | TEXT |
| --- | --- |
| 1 | `the host speaks another version` |
| 2 | `the host was given another match` |
| 3 | `the slot is taken or is not a person's` |
| 4 | `the match has begun or is full` |
| 5 | `the host's program is of another build (its modules differ from this one's)` |
| 6 | `the host's game data differs from this machine's` |

The join fails when no `Welcome` has come 20 s after the first `Hello` (60 s when the reply code step below began): `the host's address answers, but not with a welcome` when any datagram came from the host's address, otherwise `no answer from the host's address`. A joined `Welcome` whose host key gives an all-zero shared value fails with `the host's welcome holds a key that is not one`. A joined guest prints `netplay: joined the lobby in slot S; waiting for the host to start the match` and waits in the lobby, which is described in its own section. When the match is fixed and its text fetched it prints `netplay: joined as slot S`, and `netplay: the host hashes every N ticks; this peer does the same` when N is not its own `--hash-every`.

A host of an older protocol whose hello key differs gives no answer at all, so such a guest fails with one of the two timeout texts.

#### STUN

The host over the internet asks STUN servers (RFC 5389) for the address its socket has from outside; a guest asks them to make a reply code. The servers are those of `--stun`, otherwise `stun.l.google.com:19302` and `stun.cloudflare.com:3478` (the menus take a comma-separated list from the environment variable `BTM_NET_STUN` when it is set). Each name is resolved and its first IPv4 address is used; a name with none fails the whole probe with `no address for the STUN server NAME`.

Before the first request the host prints `netplay: to learn this machine's address from outside, these STUN servers are about to be asked: LIST` (LIST: the servers as given, joined by `, `) and `netplay: they will see this machine's public IP address and nothing else. --stun HOST:PORT names other servers; --no-stun asks none.`

**The probe.** Each server gets a 20-byte Binding request with its own random 96-bit transaction id, sent from the game socket. Requests go at 0, 500, 1500 and 3500 ms after the start of the probe, each time to every server that has not answered, with the same transaction id. The probe ends when every server has answered, 1 s after the first answer, or 7.5 s after the start. An answer counts only when it comes from the address and port of a server that was asked and is a Binding success response to that server's transaction id. Datagrams of other kinds that arrive during the probe are dropped.

**The result.** The first server in list order that answered gives the address. When two answers differ, the router "maps per destination": the host prints `netplay: two servers saw this socket at different addresses: this router maps per destination, and direct play through it will only work for a guest it can reach by a forwarded port` and sets the code's bit. With no answer and no forwarded port the host fails with `netplay: no STUN server answered (is UDP blocked?)`.

**Keep-alive.** Until the match's clock starts, the host sends new Binding requests (new transaction ids) to every server that answered the probe, every 5 s. When the answer of the first of them names another address (with a forwarded port: another IP address), the host makes a code of the new address with the same secret and prints `netplay: this machine's address from outside changed to ADDR:PORT. The new invite code:` and four spaces and the code. With a forwarded port the new code keeps the forwarded port. `invite.txt` is not rewritten.

#### Hole punching and the reply code

A guest makes a reply code when all of these hold, 5 s (`--reply-after-ms`) after its first `Hello`: no `Welcome` has come; no reply code was made yet; `--no-stun` is not given; the code's "forwards" bit is clear; the code's address is not a private or link-local one (a loopback address does not stop it); and the host's address is not loopback, or `--stun` was given.

It prints `netplay: no answer yet. To make a reply code, these STUN servers are about to be asked for this machine's address from outside: LIST` and `netplay: they will see this machine's public IP address and nothing else. --stun HOST:PORT names other servers; --no-stun asks none.`, then runs the probe above. No `Hello` is sent while the probe runs. With an answer it prints `netplay: the reply code, for the host to paste:`, four spaces and the reply code, `netplay: it holds this machine's address (ADDR:PORT) and the session's secret: send it only the way the invite came.`, and, when two answers differed, `netplay: this machine's router maps per destination: the host's packets may not find the way back`. With none: `netplay: no STUN server answered, so there is no reply code to give`. Either way the guest goes on sending `Hello` every 250 ms until 60 s after its first.

The host is given the reply code as a line on its terminal (or the menus' box). Lines that are not lobby commands are read as a code, until the match's clock starts; after that they are ignored.

| Line | Effect |
| --- | --- |
| a code with this session's secret | prints `netplay: punching towards ADDR:PORT for 20 seconds` (menus: `Reply code taken: reaching that player for 20 seconds.`); a `Punch` goes to that address at once and every 250 ms for 20 s; `--deaf` ends |
| a code with another secret | `netplay: that reply code is of another session` (menus: `That reply code is of another game.`) |
| no code | `netplay: not a reply code, nor start, map, kick or players: TEXT` (menus: `That is not a reply code: TEXT.`), TEXT from the code refusals |

Several addresses may be punched at once. A `Punch` is 28 bytes: the frame with type 13, link id 0, number 0, no body, tagged with the hello key. Its only effect on the guest is the line above; the guest's next `Hello` then reaches the host through the host's router.

Once a link is up its packets keep both routers' mappings open (see the link's timing). A link follows a peer to a new source address only on the newest valid packet of that link.

#### LAN, localhost and direct address

`--lan` asks no STUN server and no router. `--advertise IP` asks none either; a port forwarded by hand is named with `--port`. A guest joins a host on the same network with the code's private address; no reply code is made for it, and when the host does not answer the join fails with the 20 s texts. `--join 127.0.0.1:PORT --secret HEX` joins a host on the same machine without a code.

#### Finding games on the local network

Only the menus use this. A host "on the local network" listens for queries on UDP port 40917 on every interface, sharing the port so that several hosts on one machine all receive a broadcast; when the port cannot be bound the game still hosts, prints `menu: this game cannot be found on the local network: cannot listen on UDP port 40917: ERROR` and its room says so. A host over the internet does not listen.

**The guest.** While the menus' Select Connection list is open (looked at within the last 3 s) and no session is, the guest sends a query every 1000 ms, from an ephemeral port with broadcast allowed, to 255.255.255.255:40917 and, when this machine's network address is a private one, to its /24 broadcast address (A.B.C.255:40917). Each query carries a new random 64-bit number. An answer is taken when it is well formed (5.2), its invite code decodes, and it carries a non-zero number of one of the last three queries. The answer's code is then rewritten with the address the answer came from in place of the address it holds (port, secret and bits kept, check recomputed): that is the code the guest joins with.

| Answer received | List |
| --- | --- |
| from a source (address and port) on the list, same code, seats taken = seats in all | removed: `menu: GAME is off the list: it is full, has begun or was closed` |
| from a source on the list, same code, not full | updated and marked heard; `menu: found GAME` when anything changed |
| from a source on the list, another code | the old entry is removed (`menu: GAME is off the list: the host has another game`); the new one is added as below |
| from a new source, not full, fewer than 8 entries | added at the end with the next number (from 1): `menu: found GAME` |
| full, or the list has 8 entries | not added |

An entry not heard from for 3.5 s is removed: `menu: GAME is off the list: no answer`. GAME is `NAME's game (MAP, TAKEN/TOTAL)`, with `A player` for an empty name.

**The host.** A query is answered only when it is exactly a query (5.2) from a private, link-local or loopback address, or from an address in the same /24 as this machine's network address. The answer goes from port 40917 to the query's source and carries the query's number, the seats taken (people and computer players; all of them once the match is fixed) and in all, the host's name, the map and the invite code. At most 10 answers a second leave, with a burst of 20, and at most one every 250 ms to one source. The first answer prints `netplay: answered a query from ADDR:PORT on the local network`. When the host leaves, every source it answered (at most 32, those whose last answer was within 4 s at the time of the latest query) gets one more answer with seats taken equal to seats in all, carrying that source's last query number.

#### The router's port

A host over the internet (neither `--lan` nor `--advertise`, and no `--no-portmap`) asks its own router to forward its UDP port while the STUN probe runs. It is not asked when every `--stun` server is a loopback IP address. Two ways start at once, with a budget of 2000 ms:

**NAT-PMP** (RFC 6886), only when the machine's default gateway is known and has a private address, to that gateway on UDP 5351 from an ephemeral port. First the external-address request; then a UDP mapping request for the game port, asking the same port outside and a lifetime of 3600 s. Each request is sent, then sent again after 250 ms, 500 ms, 1000 ms (doubling) while the budget lasts. Only replies from the gateway's address and port 5351 are read; a malformed reply is ignored; a result code other than 0 ends the way (`the gateway refused (result C)`). The mapped address is the external address with the external port the gateway gave.

**UPnP IGD**: an SSDP M-SEARCH for an Internet Gateway Device to 239.255.255.250:1900 (multicast TTL 2), sent once and, if the first wait of 300 ms brings no usable reply, once more; the search lasts at most 900 ms. A usable reply is an HTTP 200 whose `ST` names the device (or contains `InternetGatewayDevice`, or names one of the three services) and whose `LOCATION` is an `http://` URL with a literal IPv4 host that is private or link-local and equal to the reply's source address. The device's description is fetched with an HTTP GET (timeout: the rest of the budget, at least 100 ms); it must answer 200. The first service of the description of type `WANIPConnection:2`, else `WANIPConnection:1`, else `WANPPPConnection:1` gives the control URL (an absolute one must name the same host). Then two SOAP actions on it, each with a 1000 ms timeout: `GetExternalIPAddress` (status 200 and a non-zero address), and `AddPortMapping` of the game port to the same port outside, for this machine's address as seen on the connection, with a lease of 3600 s; when the device answers UPnP error 725, the mapping is asked again with lease 0.

| Outcome | Result |
| --- | --- |
| neither way maps | each failure printed: `netplay: the router did not forward the port by WAY: REASON` (WAY `NAT-PMP` or `UPnP`) |
| one maps | `netplay: the router forwards EXT to this machine's UDP port P (WAY, for L s; renewed while hosting)` |
| both map | the NAT-PMP mapping is kept; the UPnP mapping is deleted |

| Router's mapping and STUN | The code |
| --- | --- |
| STUN answered with the mapping's IP address | the mapping's address and port, "forwards" bit set, "maps per destination" bit clear |
| STUN answered with another IP address | the STUN address; `netplay: the router forwards a port at EXT, but the servers saw this machine at IP: another router is in the way, the forwarded port is not used`; the mapping is still held |
| STUN gave no answer | the mapping's address and port, "forwards" bit set |
| no mapping | the STUN address |

A mapping with a lifetime L other than 0 is renewed every max(L/2, 5) s: NAT-PMP with both requests again, UPnP with `AddPortMapping` again (with the same 725 fallback); a failure prints `netplay: the router did not renew the forwarded port`. When the session ends the mapping is deleted: NAT-PMP with a mapping request of external port 0 and lifetime 0, waiting at most 250 ms for a reply and not repeating it; UPnP with `DeletePortMapping`. Then `netplay: the forwarded port was given back to the router` is printed. A guest of a code with the "forwards" bit never makes a reply code.

### 4.2 The lobby

The lobby is the session between hosting and the start of a match. A match is one of two kinds: **generated** (a map, sides and options, made by the host's command line or by the battle room) or a **scenario file**'s. Seats, sides, colours, teams, computer players, the map and the options can be changed only in a generated match and only until the start.

#### The host's terminal lobby

When `btm-playtest` hosts from its command line (`--host`), there are no menus: the host's terminal is the lobby. Each line typed on standard input is trimmed; its first word, in any case, is the command and the rest is its argument. Every reply is a line on standard error that begins `netplay: `.

When it starts, the host prints (each on its own line):

| When | Line |
| --- | --- |
| always | `netplay: this build is C` (C: the first 12 hex digits of the build's commit, with `-dirty` when the tree had changes, or `unknown`) |
| without `--auto-start` | `netplay: hosting as slot S; type start when everyone has joined (players, map NAME, kick SLOT also work). The invite code:` |
| with `--auto-start` | `netplay: hosting as slot S; it begins the match when N more have joined. The invite code:` (N = `--players` - 1) |
| the router forwards the port | `netplay: the router forwards this port: the code is all a player needs.` |
| otherwise, a public address | `netplay: the router did not forward the port. If a guest cannot get through, it will show a reply code: paste it here and press Enter.` |
| always | four spaces and the invite code |
| always | `netplay: the code holds this machine's private address (A) and the session's secret, readable by anyone who sees it. Give it only to the people invited.` (`public` in place of `private` for a public address; A is ADDRESS:PORT) |

With `--map` the host is slot 0 and the lobby has `--players` seats (2 to 10), sides ARM and CORE in turn unless `--sides` gives them, colour of each seat its slot number, no teams, no computer players. With `--scenario` the seats are the file's slots of people.

The commands:

| Line | Condition | Reply |
| --- | --- | --- |
| empty, or `players` | | the roster (below); then, before the start, `netplay: type start to begin, map NAME to change the map, kick SLOT to remove a player` |
| `start` | the match was started | `netplay: the match has started already` |
| | fewer than two seats taken, or everyone on one team | `netplay: not started: R`, R being the refusal of "Starting" below; the room line R is added too |
| | otherwise | `netplay: starting with the N who joined, when they have loaded` (N guests), with ` and K computer players` before the comma when K > 0; then the match is fixed: `netplay: the match is fixed: map M, slot 0 "Alice", slot 1 "Bob". It loads now.` (each player as `slot S` and the name in double quotes, joined by `, `) |
| `map NAME` (NAME may be in double quotes) | the match was started | `netplay: the match has started: its map is fixed` |
| | a scenario file's match | `netplay: this match is a scenario file's, and its map cannot be changed here` |
| | no NAME | `netplay: the map is M; map NAME changes it` |
| | NAME is a map of the game data (any case) | the map becomes it, as the game data spells it: `netplay: the map is now M` |
| | the maps could not be read | `netplay: the maps of the game data could not be read, so the map is not changed` |
| | otherwise | `netplay: the game data has no map named "NAME"; the map stays M` |
| `kick SLOT` or `kick NAME` | SLOT is the host's own | `netplay: that is the host's own slot` |
| | no guest has that slot, or that name (any case) | `netplay: no player who joined has the slot or the name "X"` |
| | otherwise | the guest is removed (below); then `netplay: slot S ("NAME") is removed from the match by the host; the slot is free`, with `; waiting for N more` at its end when the match was started or `--auto-start` is on |
| `side SLOT ARM\|CORE`, `color SLOT 0-9`, `team SLOT 0-4` | the match was started | `netplay: the match has started: it is fixed` |
| | a scenario file's match | `netplay: this match is a scenario file's: its seats and options are the file's` |
| | SLOT or the value cannot be read | `netplay: side SLOT ARM\|CORE, color SLOT 0-9, team SLOT 0-4 (0 is no team)` |
| | taken | `netplay: slot S plays ARM` (or `CORE`), `netplay: slot S has colour V`, `netplay: slot S is on team V`, `netplay: slot S is on no team`; nothing when the value is what the seat has |
| | refused | `netplay: refused: R`, R being `slot S is not a seat that is taken`, `colour V is slot O's` or `no such value for slot S` |
| `computer SLOT`, `open SLOT` | started, or a scenario file's match | as for `side` |
| | `computer` on a seat of the lobby that nobody has | the seat becomes a computer player's: `netplay: slot S is a computer player` |
| | `open` on a computer player's seat | `netplay: slot S is open again` |
| | otherwise | `netplay: computer SLOT puts a computer player in an open seat; open SLOT takes it out` |
| `option KEY VALUE` | started, or a scenario file's match | as for `side` |
| | KEY and VALUE are one of `commander_death 0\|1`, `start_positions fixed\|random`, `mapping 0\|1`, `los 0\|1\|2` | `netplay: the option KEY is now VALUE` (lower case) |
| | otherwise | `netplay: option commander_death 0\|1, option start_positions fixed\|random, option mapping 0\|1, option los 0\|1\|2` |
| anything else | the match has begun to run | nothing |
| | a reply code of this session | `netplay: punching towards A for 20 seconds`; the room line `Reply code taken: reaching that player for 20 seconds.` |
| | a reply code of another session | `netplay: that reply code is of another session`; the room line `That reply code is of another game.` |
| | not a reply code | `netplay: not a reply code, nor start, map, kick or players: R` (R the code's refusal text, section 4.1, "The invite code"); the room line `That is not a reply code: R.` |

The side of a seat nobody has may be set from the terminal (`side` only). With `--auto-start` the match is fixed by itself as soon as `--players` - 1 guests have joined.

**The roster** is `netplay: the lobby: map M, T of N slots taken` (M `(none)` when empty; T the seats people have), then one line per seat, `netplay:     slot S: WHO` (four spaces after the colon). WHO is `free`, `a computer player`, `(no name)` or the name, followed by ` (the host, this machine)` for the host's own seat. In a generated match a taken seat adds `, ARM` or `, CORE`, `, colour V` and `, no team` or `, team V`.

Other lines the host prints during the lobby:

| When | Line |
| --- | --- |
| a guest joins | `netplay: slot S joined as "NAME"` |
| the guest's build differs | `netplay: warning: slot S ("NAME") runs another build of the program; the match may go out of step` |
| a guest takes the place of a player who left after the start | `netplay: slot S takes the place of a player who left; the match keeps the name it was fixed with` |
| a guest goes before the match began | `netplay: slot S ("NAME") is gone before the match began (WHY)`, with `; waiting for N more` as for `kick` |
| every player has joined and loaded | `netplay: every player has joined and loaded; the match starts, a tick every T ms, delay D` |
| the scenario has no room for the names | `netplay: the scenario leaves no room for the players' names: they keep the default name` |
| a scenario slot of a person has nobody at the start | `netplay: slot S of the scenario has nobody: it stays in the match as a player who does nothing` |

A guest that joins from its command line (`--join`) and fails before the match prints `lockstep: ended before tick 1: WHY` and the program ends with that message; no window opens.

#### The battle room's lobby

The menus' lobby is a generated match with **4 seats**, lobby slots 0 to 3. The host has slot 0. At the start of a session:

| Seat | Side | Colour | Team | Whose |
| --- | --- | --- | --- | --- |
| 0 | ARM | 0 | none | the host |
| 1 | CORE | 1 | none | open |
| 2 | ARM | 2 | none | open |
| 3 | CORE | 3 | none | open |

The options start as commander death on (1), fixed start positions on (1), the scenario's mapping 1 (unmapped terrain is black until explored), line of sight 0 (true). The map starts as the game data's map named `Painted Desert` (any case); without one, the first map of the game data in alphabetical order, ignoring case; with no maps at all, `Painted Desert`.

**Joining.** A guest takes the lowest seat that is not the host's, not a computer player's and not a guest's. With no such seat, or when 3 guests are in, it is refused (the guest sees `The game has begun or is full.`). A seat taken by a joining guest, or given to a computer player, keeps its colour when no other taken seat has it, and otherwise gets the lowest colour no taken seat has.

**Who may change what** (before the start; after it nothing changes):

| What | Host | Guest |
| --- | --- | --- |
| its own seat's side, colour, team | yes | yes |
| a computer player's side, colour, team | yes | no |
| another person's seat | no | no |
| put a computer player in an open seat, or open its seat again | yes | no |
| remove a guest | yes | no |
| the map, the four options | yes | no |
| start | yes | no |

**The host's rules for a change.** Side is ARM or CORE. Colour is 0 to 9 and distinct among the taken seats (people and computer players): a colour another taken seat has is refused. Team is 0 (none) or 1 to 4; seats on the same team are allies. A change to what the seat already has is nothing. A refused change leaves the seat as it was; the room shows no line for it, only the unchanged seat.

**Removing a guest.** The guest is told at once, and again whenever it asks, that it was removed; it leaves with `The host removed you from the game.` Its seat is open again.

**Leaving.** A guest that leaves the room frees its seat at once. A host that leaves the room (or closes the program while the phase is 1, 2 or 3) closes the game: every guest leaves with `The host closed the game.` A player lost without a word is noticed after 15 seconds: the guest leaves with `The host left the game, or the connection was lost.`, and the host's room frees the seat.

**The room's message lines** that the session adds (each broken into pieces of at most 48 characters at spaces, section 5.4; at most 24 lines are kept, the oldest dropped first):

| When | Shown to | Lines |
| --- | --- | --- |
| the invite code is first known | host | see "The invite code" in section 4.11 |
| a person's seat appears with a name not seen in that seat before | both | `NAME joined.` (`A player` for an empty name); not for the first seats shown |
| a person's seat that was shown is gone, or has another name | both | `NAME left.` |
| the guest is in the lobby | guest | `You are in the game. The host starts the match.` |
| a guest of another build joins | host | `Warning: NAME runs another build of the program. The match may go out of step.` |
| Start refused | host | the refusal (below) |
| a reply code is given (kind 10) | host | `Reply code taken: reaching that player for 20 seconds.`, `That reply code is of another game.`, `That is not a reply code: R.` or `Only a player's reply code can be pasted there.` |
| the code is copied again (kind 14) | host | `The invite code is on the clipboard again:`, then the code |

In one update the lines come in this order: the invite code's lines, the "joined" lines, the "left" lines, then the session's own lines.

**Starting.** Start may be pressed (record flag 1) when the role is host, at least two seats are taken by people or computer players, and the match is not fixed yet. The host's lobby refuses a start:

| Condition | Refusal (a room line and the terminal) |
| --- | --- |
| fewer than two seats taken | `Nobody to play against yet: wait for a player to join, or click an open seat for a computer player.` |
| every taken seat has the same team, and it is not 0 | `Everybody is on one team, so the match would be over at once. Put a player on another team, or on none.` |

A start that is taken fixes the match: the players present (people and computer players) are numbered again 0, 1, 2, ... in the order of their lobby slots, each keeping its lobby seat's side, colour, team and kind, and each person's name is put in the match. The room then shows the match's seats: as many seats as players, numbered by their new slots. Because the renumbering moves a guest whose lobby slot was above an empty seat, the room shows `NAME joined.` and `NAME left.` for that guest at the start (Q8). The phase becomes 3 (`Starting`); each machine fetches the match, the core takes it and the phase becomes 4. The match's clock starts when every player has loaded it.

### 4.3 Lockstep

**Shape.** The host is the clock and the sequencer. A guest sends its own player's commands to the host. For each tick the
host closes one **bundle**: the commands of every player for that tick, each with its player's slot. The host sends every
bundle to every guest. Every peer plays tick *t* only once it has bundle *t*, and delivers the bundle's commands before the
tick, in bundle order. The slot of a guest's command is the slot of the link it came on, never a value the guest sent.

**The start.** The host closes no tick before its clock starts. The clock starts, and tick 1 becomes due at once, in the
first pass in which all of these hold: the match's text is fixed; every guest the match was fixed with is joined; the host's
own match has computed its hash of tick 0; and every guest not dropped has had its hash of tick 0 taken by the host (4.4).
The host prints, on its standard error:

    netplay: every player has joined and loaded; the match starts, a tick every <tick length> ms, delay <D>

**Turns.** A turn is one tick. The **period** is

    period (µs) = tick length (ms) × 10000 / s'    (integer division)

where *s'* is the game speed *s* held to 1 to 20 (33000 µs at speed 10 with the default tick length; 16500 at 20; 330000
at 1). In each pass, while the host is started and not paused, it closes ticks one after another while all of these hold:

| Condition |
| --- |
| the next tick is due (now is at or past the due time) |
| the last tick closed is below the last tick of the match |
| fewer than 5 ticks were closed in this pass |
| fewer than 300 closed bundles wait to be played by the host's own match |
| no guest is stalled (below) |

Each close adds one period to the due time. After the pass's closes, a due time more than 30 periods in the past becomes
now. The input delay *D* is fixed for the match and sent to each guest in its welcome; nothing measures or adapts it. A
guest has no buffer of its own: it plays each bundle as soon as it has it (in the windowed game, at most 5 ticks a frame).

**Bundles.** When the host closes tick *t*:

1. Each command of the host's own player that was given while the next tick to close was *n* has the due tick *n* + *D*.
   Those whose due tick is *t* or less join the host slot's waiting commands, in the order given (none once the host slot
   has left).
2. The bundle's room is shared out a command at a time: in rounds, slot 0 to 9 in turn, each slot's next waiting command is
   taken when the bundle's size with it is at most 1000 bytes and the slot has fewer than 64 in the bundle. The size starts
   at 2 and each command adds 2 plus its length. A slot whose next command does not fit takes nothing more this tick, even
   if a later, shorter command would fit. Rounds go on until a round takes nothing.
3. The bundle holds the commands taken, ordered by slot and then by each player's own order. After a leaving slot's
   commands, when none of its commands is still waiting and 3 bytes still fit, a `Leave` (wire form `03`) of that slot
   follows and the slot has left. A slot that has left gets no more commands.
4. Commands not taken wait for a later tick.

A command that reaches the host after tick *t* is closed goes into a later bundle.

**Commands.** A command travels in its wire form (section 5.1). A guest numbers its player's commands from 0 and keeps each
until the host acknowledges it. A command given while 256 wait unacknowledged is not taken; the guest prints
`netplay: an order is dropped: too many wait for the host`. When the host takes a guest's command:

| Command | Result |
| --- | --- |
| exactly `01` (`Pause`) | one more pause request; it is never put in a bundle |
| anything else, while fewer than 512 of that slot wait | joins the slot's waiting commands |
| anything else, with 512 waiting | discarded |
| any, from a slot that is leaving or has left | discarded |

The host's own player's `Pause` is a pause request at once; its other commands wait *D* ticks as above.

**Delivery.** Each entry of a bundle is decoded as one command (section 5.1); an entry that is not exactly one command is
skipped by every peer alike. The commands are delivered before the tick in bundle order. `Leave` of slot *p* destroys
*p*'s units on every peer before that tick. `Speed` *v* with *v* 1 to 20 sets `gameSpeed` and `effectiveGameSpeed` to *v*;
another value is skipped. `Pause` changes nothing in the match.

**Flights.** A peer sends to the other end of a link in **flights**. In each pass a flight goes out on a link when the link
has never sent one, or when something is new and at least 10 ms have passed since the last flight, or when 100 ms have
passed since the last flight. The 100 ms flights are the keepalive of the link. Each datagram of a flight takes the link's
next packet number, in the order below.

| Peer | Flight, in order |
| --- | --- |
| host, per guest not gone | `Bundles`; `State`; one `Pong` per pending ping; `Verdict` when there is a verdict |
| guest | `Input`; `State` when it has unacknowledged hashes; `Ping` when a round-trip probe is asked (btm asks none) |

| Something new, host (per link) | Something new, guest |
| --- | --- |
| the link was made | the guest was welcomed |
| a tick was closed (every link) | its player gave a command (even one not taken) |
| a command of the guest was taken | it computed a sync hash |
| a hash of the guest was taken | a bundle was taken |
| a `Ping` was received | |
| the verdict was found (every link) | |

What each body holds:

| Body | Fields |
| --- | --- |
| host's `Bundles` | the next command number it expects of this guest; its last tick closed; the tick of the first unacknowledged bundle; then the unacknowledged bundles, oldest first, as many as fit |
| host's `State` | its last tick closed; pause revision 0; paused 1 or 0; the next hash number it expects of this guest; first 0; no hashes |
| guest's `Input` | the next bundle tick it expects minus 1 (the highest tick whose bundle it has in order); the number of its first unacknowledged command; then its unacknowledged commands, oldest first, as many as fit |
| guest's `State` | its last tick played; pause revision 0; paused 0; ack 0; the number of its first unacknowledged hash; then up to 8 unacknowledged hashes, oldest first |
| `Ping` / `Pong` | the guest's time; the host echoes it; the guest's round trip is now minus the echoed time |
| `Bye` | empty |

**Reliability and acknowledgement.** Commands (guest to host), bundles (host to guest) and sync hashes (guest to host) each
travel as numbered items. Commands and hashes are numbered from 0; a bundle's number is its tick. The sender repeats every
unacknowledged item, oldest first, in every flight; the receiver acknowledges the number of the next item it expects.

| Receiver gets items numbered from *f*, *k* of them, while it expects *e* | Result |
| --- | --- |
| *e* − *f* (modulo 2^32) is at most *k* | the items from number *e* on are taken, in order; *e* grows by their count |
| *e* − *f* (modulo 2^32) is above *k* | nothing is taken (the packet would leave a gap, or is old) |

| Sender gets an acknowledgement *a* while its first unacknowledged item is *f*, *k* of them held | Result |
| --- | --- |
| *a* − *f* (modulo 2^32) is at most *k* | the items below *a* are dropped; the first becomes *a* |
| otherwise | ignored |

The host acknowledges bundles with the `Input`'s tick plus 1; the guest acknowledges commands with the `Bundles`'s
command number and hashes with the `State`'s ack. Loss, duplication and reordering of datagrams need nothing more.

**Receiving a datagram.** A datagram longer than 1200 bytes is dropped unread. Otherwise it is refused (the refused count
grows, nothing else changes, nothing is sent) at the first failing test:

| Test | Refused when |
| --- | --- |
| size | under 28 bytes or over 1200 |
| magic, version, type | not `bT`, not 1, or not a type 1 to 15 |
| link | host: no link that is not gone has this link id; guest: not its own link id |
| tag | not the tag of the datagram under the incoming key of that link |
| packet number | already taken, or 64 or more below the highest taken (section 5.1) |

A datagram that passes is taken: its number is marked taken; when it is above every number taken before on the link, the
peer's address for the other end becomes the datagram's source; the link's last heard becomes now. Then the body is read.
A body that does not decode (section 5.1) changes nothing more. The host acts on `Input`, `State`, `Ping` and `Bye`;
a guest acts on `Bundles`, `State`, `Verdict`, `Pong` and `Bye`; any other type is taken and has no other effect.
On `Input` the host also clears the guest's behind-since time when the guest is no longer stalled. On `State` the guest takes the host's `paused` byte.

**Stall.** A guest is **stalled** when the tick of its first unacknowledged bundle plus 90 is at most the host's last tick
closed. While any guest is stalled the host closes no tick, and its notice is `waiting for slot <s>`, *s* being the first
stalled guest in the order the guests joined. A guest that has acknowledged no bundle of a match whose first tick is 1 is
stalled once the host has closed tick 91.

**Timeouts and drops.** The host checks its links at every pass, and a guest checks its own state at every pass.

| Peer | Condition | Result | Reason |
| --- | --- | --- | --- |
| host | drop timeout not 0 and now − last heard above it (15000 ms by default) | the guest is dropped | `it was silent too long` |
| host | not silent as above, drop timeout not 0, stalled, and now − behind since above 30000 ms (behind since being the first pass that saw it stalled) | the guest is dropped | `it stayed behind too long` |
| host | closing a tick would make 3601 unacknowledged bundles on the link | the guest is dropped | `it acknowledged nothing for too many ticks` |
| host | a `Bye` of the link is taken | the guest is dropped | `it left` |
| host | the host's player removes the guest | the guest is dropped | `the host removed it` |
| guest | now − last heard above 15000 ms | its match ends | `connection to host lost` |
| guest | more than 900 bundles wait unplayed | its match ends | `this machine is too far behind the host` |
| guest | a hash is computed while 4096 wait unacknowledged | its match ends | `the host does not acknowledge this machine's sync hashes` |
| guest | a `Bye` is taken | its match ends | `the host ended the match` |
| guest | the host's lobby message says it was removed | its match ends | `the host removed this player from the match` |

A drop timeout of 0 disables the first two rows. A guest keeps the first reason it gets, except that
`connection to host lost` replaces any earlier reason. A guest's match ends only when no bundle for its next tick is
waiting: every bundle that arrived is played first. A headless peer reports the end as
`lockstep: ended before tick <n>: <reason>`.

**What a drop does.** The link is gone: no more datagrams of it are taken or sent. The host prints one line:

| When | Line |
| --- | --- |
| the last tick closed is 1 or more | `netplay: slot <s> is dropped (<reason>); it leaves in the bundle of tick <t> or the next with room`, *t* being the next tick to close; the slot is leaving (see "Bundles") |
| no tick closed yet, removed by the host | `netplay: slot <s> ("<name>") is removed from the match by the host; the slot is free<more>` |
| no tick closed yet, otherwise | `netplay: slot <s> ("<name>") is gone before the match began (<reason>)<more>` |

Before tick 1 is closed a dropped guest frees its slot, no `Leave` is made, and it is no longer waited for at the start.
`<more>` is `; waiting for <k> more` (*k* the guests still missing) when the match is fixed or starts by itself, else
empty. Commands of a dropped slot already taken stay queued and are bundled before its `Leave`.

**Leaving.** When a peer's match ends for any reason, the peer goes on sending for 400 ms, and then its socket closes.

- A player who leaves the match (the exit dialog) gives a `Leave` command of its own slot first; the match then ends with
  `the player left the match`.
- A guest whose match has ended sends a `Bye` (empty body) in each of its next 3 passes, then no more.
- A host whose match has ended goes on with its passes, and in each pass sends a `Bye` to every guest not gone that has
  acknowledged every bundle; from its 61st pass after the end, to every guest not gone. It goes on closing ticks while
  the conditions of "Turns" hold.
- A host that leaves its lobby before the match sends a `Bye` to every guest at 0, 30, 60, 90 and 120 ms, and its socket
  closes at 150 ms.
- A peer lost without a `Bye` is found by the timeouts above.

**Pause.** Any player may pause the match and any player may let it go on. A request is the command `01`: a guest's
travels as a numbered command in `Input` and counts when the host takes it; the host's own counts when given. In each
pass, an odd number of requests since the last pass turns the pause over and makes the next tick due now; an even number
changes nothing. The host prints `netplay: the match is paused` or `netplay: the match goes on`. While paused the host
closes no tick, flights and timeouts go on, and every host `State` has `paused` 1. A guest prints
`netplay: the match is paused by a player` or `netplay: the match goes on` each time the byte it last took changes.

**Speed.** `Speed` *v* (wire form `02` *v*) travels in a bundle like any command. Every peer applies it before the same
tick (see "Delivery"). The host's game speed *s* becomes *v* when it closes the bundle; the next ticks it closes are a
period of the new speed apart.

**Notices.** What a peer tells its player of the session, in a few words:

| Peer | When | Notice |
| --- | --- | --- |
| host | not started, match not fixed or guests missing | `waiting for players: <j> of <n> have joined` (*j*, *n* counting the host) |
| host | not started otherwise | `waiting for the others to load` |
| host | paused | `paused by a player` |
| host | a guest stalled | `waiting for slot <s>` |
| guest | the host's last `State` says paused | `paused by a player` |
| guest | last tick played 0 and no bundle waiting | `waiting for the others to load` |
| guest | waiting for the host (below) | `waiting for the host` |

A guest is **waiting for the host** while its last tick played is above 0, the host is not paused, no bundle waits
unplayed and more than 300 ms have passed since its last new bundle. It prints `netplay: waiting for the host` when this
becomes true and `netplay: the host is back` when it becomes false, except after its match has ended.

**The end of a match.** The host closes no tick past the last tick of the match; every peer then plays up to that tick and
a headless peer ends with `lockstep: reached tick <n>`. When a tick decides the match, every peer hashes that tick (4.4)
and the match ends there on every peer; a headless peer asked to stop there ends with
`lockstep: the match is over after tick <n>; still in: slot <a>, <b>` (or `slot none`). In the windowed game the
peer keeps the end screen and its session goes on; a desync verdict that arrives then ends it with
`desync at tick <T>, found after the match was decided at tick <n>`. The headless peer's exit status:

| Status | When |
| --- | --- |
| 0 | its match reached its last tick or was decided |
| 3 | its match ended on a desync |
| 4 | the join failed, or the match ended any other way |
| 2 | its arguments were refused |

### 4.4 Desync detection

**Which ticks are hashed.** Every peer computes the sync hash (section 4.5) after the load, as the hash of tick 0, before
tick 1; after tick 1; after every tick that is a multiple of the hash interval *H*; and after the tick that decides the
match, if it is not already one of these. A guest uses the host's *H* from its welcome, and prints
`netplay: the host hashes every <H> ticks; this peer does the same` when that differs from its own setting.

**How hashes travel.** A guest numbers its hashes from 0, each a (tick, hash) pair, and sends the oldest 8 unacknowledged in
the `State` of every flight until the host acknowledges them (4.3, "Reliability and acknowledgement"). The host sends
none of its own hashes.

**How the host compares.** For each guest hash the host takes, in order:

| Case | Result |
| --- | --- |
| its tick is above the host's last tick closed | discarded (it is still acknowledged) |
| tick 0 | the guest is loaded (4.3, "The start"); then as below |
| the host has its own hash of that tick, and they are equal | the tick's compared count grows by 1 |
| the host has its own hash of that tick, they differ, no verdict yet | the compared count grows by 1; the verdict is found (below) |
| the host has its own hash of that tick, they differ, a verdict exists | the compared count grows by 1; nothing else |
| the host has no hash of that tick | kept as that slot's early hash of the tick (the first one per slot); compared when the host computes its own hash of the tick |

When the host computes its own hash of a tick, it compares the early hashes of that tick in the order they arrived, as in
the table. The host keeps its own hashes of the 256 highest ticks hashed; when it drops older ones it drops the early
hashes of ticks below the lowest it keeps. A guest hash of a tick whose host hash was dropped is kept as early and never
compared.

**The verdict.** The verdict is a desync: the tick, and a list of (slot, hash) pairs: the host's slot with its own hash; the
early hashes of that tick from slots other than the guest compared; and that guest's slot with its hash; sorted by slot.
Only the first verdict is ever found. From then on every flight to every guest carries a `Verdict` with it, and a flight
goes to every guest within 10 ms. The host prints

    netplay: desync at tick <T>: slot <s> <hash>, slot <s> <hash>, ...

each hash as 16 lowercase hexadecimal digits. A guest keeps the first decodable `Verdict` it takes; when it is a desync
it prints, once, `netplay: the host reports a desync at tick <T>: slot <s> <hash>, ...` in the same form. The host never
sends a `Verdict` of the drop or end kinds.

**What a peer does on a desync.** A peer whose session knows a desync tick *T* stops playing: it plays no further tick.
A headless peer checks after each tick it plays and while it waits for a bundle; the windowed game checks after each
frame's ticks. The match ends with `desync at tick <T>; stopped after tick <n>` (a headless peer:
`lockstep: desync at tick <T>; stopped after tick <n>`), *n* being its last tick played, which may differ between peers.
The peer writes, in its output directory, a folder `desync-<T>-slot<p>` (*p* its own slot) holding:

| File | Content |
| --- | --- |
| `sections.txt` | one line per section of the sync hash (section 4.5): `<name> <hash>`, the hash as 16 lowercase hexadecimal digits |
| `state.bin` | the state block as it is after tick *n* |
| `tick.txt` | `named <T>`, `dumped_after <n>` and `slot <p>`, one per line |

There is no resynchronisation. The peer then leaves as in 4.3, "Leaving".

### 4.5 The sync hash

The sync hash is a 64-bit number two peers compare to know that they compute the same match. It equals on two peers
that play the same match as different seats.

**What is hashed.** The `tick` row of the judged state (`specs/engine-core.md`, section 3), computed by the same walk,
with the movement class records read as `specs/engine-play.md`, 4.3, builds them from the two tables, and with the
sections of tick 1 included when the tick counter is 1. The only change is the mask below: the walk, the order of the
sections and the rules of every hashed byte are those of the judged hash.

**The mask.** Before the walk these bytes take fixed values in place:

| Field | Masked value |
| --- | --- |
| `Game.localPlayer` | 0 |
| `Game.playerIndex` | 0 |
| `Player.displayTimer` of each of the records 0 to 9 (not 10) | all four bytes 0 |
| `Unit.flags` of every unit slot from 0 to `Game.poolCount` − 1, alive or not | bits 8, 9 and 10 cleared, the other bits as they are; nothing when `Game.units` is null |

Everything else is hashed as it is, the unit index of los_radar included.

**The order.** Mask, then hash, then restore: each masked byte whose value changed gets its old value back, in the
reverse order of the masking. After the sync hash the state block is byte for byte what it was before, and no judged
output differs from a run that takes no sync hash.

**The standalone sections.** For a desync dump the same masked walk is made with the running hash restarted at the FNV
offset basis 0xcbf29ce484222325 after each section, and the value at each section's end is reported with its name
(the list is in section 5.3). The last value is not the sync hash.

**When it is taken.** After the load, before tick 1, as tick 0; then after a tick's logic has ended, its sim events
are drained and the seat is put back (4.6):

| Loop | Ticks hashed |
| --- | --- |
| headless (`btm-netplay`) | 0, 1, and every tick that is a multiple of the hash interval; and, when the match is set to stop at its decision, the tick it is decided at (once, if not already hashed) |
| windowed (`btm-playtest`) | 0, 1, every multiple of the hash interval, and the tick the match is decided at |

The hash interval is the match's (30 by default, at least 1). In the headless loop the hash is taken after the tick's
`trace.txt` row. Each hash is given to the lockstep source, which sends
it to the others and writes it to the record (4.9).

### 4.6 The viewer

The viewer is the pair `Game.playerIndex` (viewed) and `Game.localPlayer` (local). In a match between people it
follows the rules below, which are the same on every peer, so that the logic of a tick computes the same match
whatever the seat. In a single-player match none of this happens. It starts when a match between people starts, before
the tick-0 hash, and stops when the windowed match ends.

**The per-player bits.** The peer keeps, for each viewer 0 to 10 and each unit slot, a copy of bits 8 to 10 of
`Unit.flags`. *Viewing* player *v* means:

1. If the copy does not exist or its size is not `Game.poolCount` (the first viewing of a match), it is made: for every
   viewer *w* and slot *k*, bit 9 (0x200) when `Unit.playerIndex` of slot *k* is *w*, else nothing. The bits the load
   left in the units are not kept for anybody.
2. Otherwise, when *v* is not the player whose bits the units hold now and that player is 0 to 9, each unit's bits 8
   to 10 are copied out as that player's. Bits held for nobody (10) are never copied out.
3. When *v* is not the player whose bits the units hold, each unit's bits 8 to 10 become *v*'s copy; the other bits of
   `Unit.flags` stay.
4. `Game.playerIndex` becomes *v*.

When `Game.units` is null only step 4 happens. Nobody's copy is never written after it is made, so bits 8 to 10 that
the logic sets while nobody is viewed are lost at the next viewing of another player.

**During a tick's logic.**

| Point | Viewed | Local |
| --- | --- | --- |
| the start of the tick's logic | nobody (viewing 10) | 10 |
| a call of `players.UpdatePlayers` or `players.UpdatePlayersOnStream` | unchanged at its start; the players pass begins | 10 |
| `ai.UpdateSquads(p)` during the players pass, *p* 0 to 9 | *p*, viewed by the steps above, until the next `ai.UpdateSquads` or the end of the pass | 10 |
| the end of the players pass (the return of the call that began it) | nobody, viewed by the steps above | 10 |
| a call that names a player (below) | that player, for the call only | unchanged |
| the end of the tick's logic | the seat, viewed by the steps above | the seat |

**Calls answered for a player.** Whenever a tick's logic or a delivery is running:

| Call | Viewed during the call | After the call |
| --- | --- | --- |
| `los_radar.IsUnitVisibleToPlayer(player, unit)` made by the scripts module | the call is not made; it answers 1 | nothing to restore |
| `los_radar.IsUnitVisibleToPlayer(player, unit)`, any other caller, `player` one of the records 0 to 9 | that player. When it is not the player whose bits the units hold and `unit` is a unit slot of the table, that unit's bits 8 to 10 are the player's copy during the call | `Game.playerIndex` and that unit's flags byte back to what they were |
| `los_radar.IsPointVisible(player, ...)`, `player` one of the records 0 to 9 | that player | `Game.playerIndex` back |
| `map.CanBuildAt` whose fourth argument is one of the player records 0 to 9 | that player | `Game.playerIndex` back |
| `orders.GetOrderType` whose second argument is a unit, with `Unit.playerIndex` 0 to 9 | the unit's player | `Game.playerIndex` back |
| any of these with no such player (null, record 10, not a record) | unchanged | |

Only `Game.playerIndex` changes around these calls; the per-player copy is not touched.

**The radar snapshots.** During the players pass, while the viewed player is not the seat:

| Call | Result |
| --- | --- |
| `los_radar.RecordRadarUnits` | not made |
| `los_radar.RecordRadarMapped` | not made; bit 2 (0x4) of `Game.viewDirtyFlags_142f1` is cleared in its place |

In the seat's turn both calls are made as in a single-player match.

**Units made and units that die.** When the units module publishes:

| Effect | Result, before the effect's routes |
| --- | --- |
| `PLAYERS_UNIT_CREATED` of a unit slot of the table, the copy existing | for each viewer 0 to 9 the slot's copy becomes bit 9 for the unit's owner and nothing for the others; the unit's bits 8 to 10 become bit 9 when the player whose bits the units hold is the owner, else 0. Nobody's copy is not changed |
| `PLAYERS_UNIT_DIED` during a tick's logic or a delivery, of a unit whose owner is 0 to 9 and not `Game.playerIndex`, whose `Unit.def` is not null | los_radar's inbox is delivered, then los_radar gets `LOS_RADAR_ADD_EYEBALL` with `Game.playerIndex` the owner: the unit's `Unit.pos` (12 bytes), `UnitDef.range` and `UnitDef.modelMaxYHigh` each sign-extended from 16 to 32 bits, and 60; `Game.playerIndex` then goes back |

The units module publishes the eyeball itself for the viewed player's own unit, so every owner gets exactly one.

**After the tick.** At the end of the tick's logic the seat is viewed (its bits go into the units) and becomes local;
then, the seat being 0 to 9, its `Player.displayTimer`, read as a signed 32-bit number, gains 30 when it is below the
tick counter. During the tick the engine's own write of that field (`specs/engine-play.md`, 4.4) finds nobody
viewed and writes nothing. The display, the sync hash and everything between two ticks see the seat.

**Between ticks.** A command, a fixture or a `Leave` is delivered under a viewer *p*: before, the steps above view
*p* and `Game.localPlayer` becomes *p*; after, the seat is viewed and becomes local again. The calls of the tables
above are answered for their player during it. No `displayTimer` write follows.

| Delivered | *p* |
| --- | --- |
| a `Send` payload | its issuer's slot |
| a `Leave` | nobody (10) |
| the scenario's `spawn` and `console` lines of the tick | nobody (10) |

### 4.7 Commands in a multiplayer match

**What a command is.** A command is one of four things a player does, with the slot it is of. The slot is set by
whoever sequences the match, never taken from the player's own word.

| Command | Meaning |
| --- | --- |
| `Send` | a payload exactly as the presentation module wrote it with `CommandCalls.Send` (`specs/engine-play.md`, 4.9), unit refs included |
| `Pause` | a request to pause or go on |
| `Speed` | a game speed, one byte |
| `Leave` | the player leaves the match |

**The wire form.** A command travels and is recorded as a kind byte and its operands (exact bytes in section 5.3):
`Send` is 0, a length byte *n* and *n* payload bytes; `Pause` is 1; `Speed` is 2 and the speed; `Leave` is 3. A
`Send` whose length is outside 4 to 112, a kind byte above 3, or bytes that end before the command does are not a
command. Where a command is expected to fill its bytes exactly (a bundle entry, a record line), bytes left over make
it no command, and it is skipped by every peer alike.

**What a player gives.** In the windowed loop, what the module requests in a frame becomes commands of the seat, given
to the lockstep source after the frame, in the order of the requests:

| Request | Command |
| --- | --- |
| pause | `Pause` |
| speed, or restore speed, *s* | `Speed` with *s* clamped to 1 to 20 |
| `Send` of kind `PLAYERS_LEAVE_GAME` | `Leave` |
| any other `Send` | `Send` with the payload |
| a console line | nothing: it is not carried |

None of these is applied by the frame itself. Closing the match from the module (a frame whose result is not 0) gives
`Leave` and ends the match on that peer with "the player left the match".

In a headless match the scenario's `order` lines are the players' commands (`specs/engine-core.md`, 4.3). The slot of
an order line is the number before the first `:` of its text; a line whose number cannot be read is nobody's. Of the
order lines of tick *n*, a peer gives those of its own slot (a network peer), every slot's (recording), or none
(replaying). Giving one runs the order as a single-player run would, except that the effects it would publish are
taken instead of published; each becomes a `Send` payload, its unit fields turned from block offsets into refs
(0 stays 0, else offset − `Game.units` + 3315584). An order that fails gives nothing. The lines are given during tick
*n*'s step, before the commands of tick *n* are asked for. The windowed loop ignores `order` lines.

**Delivery before a tick.** Before tick *n* runs, the peer asks its lockstep source for the commands of tick *n*. The
source answers one of:

| Answer | Result |
| --- | --- |
| ready, with a list | the list is delivered in its order and tick *n* runs |
| wait | the tick does not run yet. Headless: the peer asks again, and stops when a desync has been found meanwhile. Windowed: the pass ends and the frame is drawn with no further step |
| ended, with a reason | the match ends on this peer before tick *n* |

Every peer delivers the same list before the same tick. In a tick the order is: the tick counter becomes *n*; the step
before the logic (`specs/engine-play.md`, 4.4); the scenario's `spawn` lines and then its `console` lines of tick *n*,
in file order, with nobody viewed; the commands, in the list's order; the tick's logic; the drain of its sim events.
The windowed loop asks for tick *n* before the tick counter changes and runs at most 5 ticks in a frame; the headless
loop asks after the fixtures and the order lines of tick *n*.

The source with no network (recording) delivers a command given after it was last asked for tick *t* before tick
*t* + 1 + *delay*; the commands of one tick are ordered by slot, and the commands of one slot in the order they were
given.

**Validation and application.** Each command is applied between two ticks, in turn, against the state the commands
before it left:

| Command | Applied | Skipped |
| --- | --- | --- |
| `Send` | the payload passes validation (below): its unit refs become block offsets (ref − 3315584 + `Game.units`, 0 stays 0) and it is published from the engine at once, with its issuer viewed and local (4.6) | it fails validation |
| `Leave` | the slot is 0 to 9: `PLAYERS_KILL_UNITS` with `player` the slot is published from the engine with nobody viewed, so the player's units are destroyed on every peer | the slot is 10 or above |
| `Speed` *v* | *v* is 1 to 20: `Game.gameSpeed` and `Game.effectiveGameSpeed` become *v* | *v* is 0 or above 20 |
| `Pause` | nothing changes in the state block; the pause is acted on by the session (network section) | never |

Validation of a `Send` payload by slot *s* reads only the payload, *s* and the state, so every peer reaches the same
answer and a payload one peer refuses is skipped by all. A slot *plays* when its `Player.active` is not 0 and its
`Player.type` is not 0. Its *range* is the unit slots from (`unitsBegin` − `Game.units`) / 280 to (`unitsEnd` −
`Game.units`) / 280, both included, when `unitsBegin` is not null, not below `Game.units`, and `unitsEnd` is not
below it; else it has none. A word *names a unit slot k* when it is 3315584 + 280 · *k* with *k* below
`Game.poolCount`. A *unit of s* is a word that names a unit slot in *s*'s range. A *player* is a word 0 to 9 that
names a slot that plays, *s* included. Words are 32-bit little-endian at the byte offsets given. The checks run in this
order; the first that fails gives the reason:

| Check | Reason |
| --- | --- |
| *s* is 0 to 9 and plays | `the player does not play` |
| the payload has at least 4 bytes | `no kind` |
| its kind (word 0) is one of the 13 kinds of section 5.3 | `not a kind a player sends` |
| its length is the kind's payload size | `the size is not the kind's` |

Then, by kind:

| Kind | Passes when | Reason |
| --- | --- | --- |
| `ORDERS_GROUP_COMMAND`, `ORDERS_GROUP_BUILD` | *s* has a range | `the player has no units` |
| | word 4 names the first slot of *s*'s range | `the first unit is not the player's first` |
| | word 20 is 0 or names a unit slot (any player's) | `the target is no unit` |
| | no bit *i* (bit *i* mod 8 of byte 48 + *i* / 8, *i* 0 to 511) is set with *i* ≥ the size of *s*'s range | `the unit set leaves the player's range` |
| `ORDERS_CANCEL`, `AI_SET_SQUAD`, `UNITS_FORGET_ATTACKER` | word 4 is a unit of *s* | `the unit is not the player's` |
| `ORDERS_QUEUE_BUILD` | word 4 is a unit of *s* | `the unit is not the player's` |
| | word 8, signed, is −1000 to 1000 | `the count is out of range` |
| | bytes 12 to 43 hold a 0 byte | `the name has no end` |
| `LOS_RADAR_SHARE_MAP` | word 4 is *s* and word 8 is a player | `not from the player to a player` |
| `PLAYERS_TRANSFER` | word 4 is 0, word 8 is *s* and word 12 is a player | `not from the player to a player` |
| | word 16 is 0 or 1 | `no such resource` |
| | word 20, read as a 32-bit float, is finite and ≥ 0 | `the amount is not a finite positive number` |
| `PLAYERS_GIVE_UNIT` | word 4 is a unit of *s* and word 8 is a player | `not the player's unit to a player` |
| `PLAYERS_SET_WATCHING` | word 4 is 0, word 8 is *s*, word 12 is 0 or 1 | `not the player's own flag` |
| `PLAYERS_COMPACT_RANKS` | word 4 is 0 | `a unit where none belongs` |
| `PLAYERS_SET_STORE` | never | `a store may not be set in a match between people` |
| `PLAYERS_LEAVE_GAME` | never (a player who leaves gives `Leave`) | `leaving is not a payload` |

**What is said.** For each `Send` that fails validation the peer prints on stderr, as it skips the command:

`lockstep: before tick <n> a command of slot <s> is refused: <reason>`

A skipped `Leave` or `Speed` is said nowhere. Chat, console lines and changes of alliance are not commands: they are
not carried during a match.

### 4.8 Match configuration

A match between people is described by its **match text**: a scenario text (the keys of `specs/engine-play.md`, 4.2),
the same bytes on every peer, at most 4096 bytes. The host fixes it when it starts the match and every guest receives
it whole, checked by its length and hash (the transport is the network section's).

**The shared text holds no `local_player` line.** Each peer plays the match text followed by the line
`local_player <p>`, *p* its own slot in the fixed match; that line is the only one in which two peers' scenarios
differ. A scenario file a host is given is first made shared: every line whose first word is `local_player` is
dropped, and every other line loses its trailing white space and ends with LF.

**A match made of the host's options** (the host's command-line flags or the battle room of the menus) has this text,
in this order:

| Line | Value |
| --- | --- |
| `ticks <N>` | the match's length; 4000000 unless `--ticks N` gives another (at least 1) |
| `game_type 2` | always 2 |
| `map <name>` | the map, spelled as the game data's `.ota` file names it (matched without regard to case) |
| `game_seed <g>`, `crt_seed <c>`, `view_seed <v>` | three numbers below 2^31, each a 32-bit little-endian word of the system's random source shifted right by 1, drawn once when the host begins hosting |
| `start_positions fixed` or `random` | fixed unless the room's option says random |
| `commander_death <d>` | 0 or 1 (1 from the menus; the command line's default is 1; 2 is refused) |
| `mapping 0` | only when the room's mapping option is 0 (the default 1 is not written) |
| `los_type 0` | only when the room's line of sight is circular |
| `line_of_sight 0` | only when the room's line of sight is permanent (true line of sight, the default, writes neither) |

then, for each player *i* of the match from 0, in the order of the lobby slots taken (people and computer players):

| Line | Value |
| --- | --- |
| `player<i>.controller human` or `ai` | `ai` for a seat the host gave to a computer player |
| `player<i>.side ARM` or `CORE` | the seat's side; by default ARM for an even lobby slot and CORE for an odd one |
| `player<i>.color <c>` | only when the seat's colour *c* (0 to 9) is not *i* |
| `player<i>.team <k>` | only when the seat is on a team *k*, 1 to 4 |

A lobby slot nobody took is left out, so the players of the match are numbered 0, 1, 2 … whatever their lobby slots;
a guest's slot changes to its number in the match when the match is fixed. A match of a scenario file keeps its slots
and its text; a slot of a person nobody took stays in the match as a player who does nothing.

**Names.** After the text, one line `player<i>.name <name>` for each person of the match that has a name, in slot
order: the host's and each guest's. A name is at most 20 bytes, cut at a character, with each control character made a
space and the spaces at its ends removed; an empty name gives no line and the player keeps the default name. When the
text with the names would be longer than 4096 bytes, no name line is added.

**Other keys a match text may hold.** `ai_mod <hex digest>` and `ai_mod_players <slots>` name a computer-player
file every peer must have (the digest is the BLAKE3 hash of the file, lowercase hex); a peer that lacks a file of that
digest does not play the match. The core accepts both keys and ignores them. A scenario file's `spawn` and `console`
lines are fixtures every peer applies (4.7); its `order` lines are given as commands only by headless peers (4.7).

**Local, not in the text.** The input delay and the hash interval travel with the welcome of the network section, not
in the text, and are written in the record (4.9). The size of a peer's screen, its output folder and its window are
not part of the match.

### 4.9 The record and replay

**The record.** Every peer of a match over the network
writes a record: a text file of LF-terminated lines from which the match replays with no network. Its lines are:

| Line | Written | Content |
| --- | --- | --- |
| `btmrec 1` | at creation | the version |
| `slot <p>` | at creation | the peer's slot |
| `delay <d>` | at creation | the input delay in ticks |
| `hash_every <k>` | at creation | the hash interval |
| `scenario <hex>` | at creation | the shared match text (4.8), as hex of its UTF-8 bytes |
| `c <tick> <slot> <hex>` | when the commands of `<tick>` are delivered | one line per command, in delivery order; `<hex>` is the command's wire form. A tick with no command has no line |
| `h <tick> <hex>` | each time the peer takes a sync hash (4.5), tick 0 first | the sync hash after `<tick>`, 16 hex digits |
| `end <tick>` | when the match ends on this peer | the last tick played (0 when none was) |

The header lines are written when the record is created; every later line is flushed as soon as it is written, so a
peer that dies leaves a record of every line up to that point. Two peers' records of one match have equal `c` and
`h` lines as far as both go; their `slot` lines differ.

**Reading a record.** The first line must be `btmrec 1`. Each later line is split at white space; an empty line is
skipped; a line is refused when its first word is none of `slot`, `delay`, `hash_every`, `scenario`, `c`, `h`,
`end`, or when its values do not read (the grammar is in section 5.3). A later `slot`, `delay`, `hash_every`,
`scenario`, `end`, or `h` of the same tick replaces the earlier one; `c` lines add up per tick in file order.
Missing lines read as slot 0, delay 0, hash interval 30, an empty scenario, end 0.

| Failure | Message |
| --- | --- |
| the file cannot be read | `lockstep: cannot read <path>: <error>` |
| the first line is not `btmrec 1` | `lockstep: not a record of version 1` |
| a bad line, *L* its 1-based line number | `lockstep: record line <L>: <line>` |
| the record cannot be created | `lockstep: cannot write <path>: <error>` |

**Replaying.** `btm-netplay --game DIR --out DIR --replay FILE [--slot N] [--to-end]` reads the record, writes
`scenario.txt` (the record's text and `local_player` *N* when *N* is 0 to 9, else the record's slot) and plays it
headless, to the end of the match when `--to-end` is given. The headless core then:

1. refuses the run with `lockstep: the record is of another scenario` when the scenario it was given, made shared
   (4.8), is not the record's text (a failure of the run, `specs/engine-play.md`, 4.13);
2. gives no order line as a command; before each tick *n* up to the record's `end` it delivers the record's `c`
   lines of *n*, in file order, validated and applied as any command (4.7); asked for tick `end` + 1 it answers
   ended, with the reason `the record ends`;
3. takes the sync hash at the ticks of 4.5, with the record's hash interval, and compares each with the record's `h`
   line of that tick when there is one: it counts the comparisons and keeps the first tick that differs. A
   difference does not stop the replay.

Because the sync hash does not depend on the seat, a record replays with equal hashes as any player of the match.

**What a replay reports.** Its `lockstep.txt` line is the headless message, `; ` and the replay status:

| Replay | Status |
| --- | --- |
| every compared hash equal | `<n> sync hashes equal to the record's` |
| a hash differs | `desync at tick <T>: the record has <X>, this run <Y>`, `<X>` and `<Y>` 16 lowercase hex digits, `<T>` the first differing tick |

**What a headless match says** (the `<message>`, also printed on stderr):

| End | Message |
| --- | --- |
| the scenario's last tick *N* was played | `lockstep: reached tick <N>` |
| the match is decided after tick *N*, when it is set to stop then | `lockstep: the match is over after tick <N>; still in: slot <a>, <b>` (the slots still in, ascending, joined by `, `; `slot none` when none is) |
| a desync is named at tick *T*, found after tick *N* | `lockstep: desync at tick <T>; stopped after tick <N>` |
| the source answered ended before tick *N* | `lockstep: ended before tick <N>: <reason>` |

During the match it also prints `lockstep: slot <p> is out after tick <N>` the first tick a slot is out.

**What a windowed match says** (the `<reason>` of `lockstep.txt`):

| End | Reason |
| --- | --- |
| decided after tick *N* and the player left the end screens | `the match is over after tick <N>; still in: slot <a>, <b>` (or `slot none`) |
| a desync named at tick *T*, found after tick *N* | `desync at tick <T>; stopped after tick <N>` |
| a desync reported after the decision at tick *N* | `desync at tick <T>, found after the match was decided at tick <N>` |
| the player closed the window | `the player closed the match` |
| the player left from the module | `the player left the match` |
| the source ended | its reason |

**Exit status of `btm-netplay`:**

| Run | Status |
| --- | --- |
| a replay whose `lockstep.txt` line holds no `desync` and holds `reached tick` or `the match is over` | 0 |
| a replay whose line holds `desync`, or holds neither `reached tick` nor `the match is over` (a record that ends before the scenario's last tick and is replayed without `--to-end` is such a replay) | 3 |
| a match whose line holds `desync` | 3 |
| a match whose line holds `reached tick` or `the match is over` | 0 |
| any other match, or a join that failed | 4 |
| bad arguments, or a record that cannot be read | 2, with the message on stderr |

### 4.10 Security and privacy

**The secret.** A session has a 40-bit secret, drawn by the host from the system's random source (or given by `--secret`). It travels only inside the invite code, the reply codes and the discovery answers.

**Keys.** Every key of the session is derived from the **session key**, which is the secret stretched by 400000 rounds of keyed BLAKE3 (exact algorithm in 5.2). The host stretches once when it starts; a guest stretches once per join. From the session key:

| Key | Derived from | Tags |
| --- | --- | --- |
| the hello key | the session key | `Hello`, `Welcome`, `Ready`, `Lobby`, `Start`, `Punch` |
| a link's guest-to-host key | the session key, the guest's nonce, the host's nonce, the link's X25519 shared value, direction 1 | every packet the guest sends on its link (`Seat`, `Bye` and the match's packets) |
| a link's host-to-guest key | the same, direction 0 | every packet the host sends on that link |

Each end of a link draws a new X25519 key pair (RFC 7748) for that link only and sends its public key in the `Hello` or the `Welcome`. A public key whose shared value is all zeros is refused: the host gives such a `Hello` no answer, and a guest fails such a `Welcome`.

**What is authenticated.** Every datagram of the protocol ends with an 8-byte tag over all the bytes before it. A datagram whose tag does not check under the key its type and link id select is dropped and counted (`N datagrams refused` in the match's last line). Without the secret no datagram can be made that a peer accepts, whatever source address it claims. The join's packets prove only that the sender has the secret.

**Link keys.** A member of the session has the secret, and sees the nonces and public keys of another guest's `Hello` and `Welcome` if it can observe them. It still cannot compute that link's keys, because they need one of the two X25519 private keys, which never leave their machines. So no member can make a packet that the host takes as another guest's, or that a guest takes as the host's on its link. This does not hold against a member who can change a `Hello` or `Welcome` in transit and substitute its own public key.

**Guessing.** A `Hello` that does not check gets no answer. A source (address and port) that sends 20 such datagrams within 10 s of its first is not heard (its `Hello`s are ignored) for 60 s, and the host prints `netplay: ADDR:PORT sent 20 hellos with a wrong secret within 10 s: not heard for 60 s`. At most 1024 sources are tracked. Each guess, online or against a captured datagram, costs the guesser one stretch.

**Replay.** A link's packets carry a number under the tag; a number is taken once, and one 64 or more below the highest taken is refused. The join's `Ready`, `Lobby` and `Start` have no number: the host answers a `Ready` only at the address of that guest's `Hello` or at its link's current address, and answers a removed guest's `Ready` only at the address of that guest's `Hello`. A `Seat` must have a number not below one more than the last taken from that link.

**Amplification.** A peer answers only datagrams with a valid tag. STUN requests go only to the named servers. A discovery answer is never longer than the 160-byte query it answers and is rate limited.

**No encryption.** Bodies are not encrypted: an observer on the path sees addresses, names, digests, the lobby and every command.

**What each party sees.**

| Party | Learns |
| --- | --- |
| anyone given the invite code | the host's address and port, and the secret (Base32 is not encryption) |
| the host | each guest's source address and port, name, build digest, data digest, the hash of its own match text if any, the slot it asked for; a reply code adds the guest's outside address |
| a guest | the host's address (from the code), the names and seats of the lobby, the map and the match text. It does not learn other guests' addresses: nothing travels between guests |
| a STUN server | the public address and port of the socket that asks; the request holds nothing else |
| the router (NAT-PMP, UPnP) | the game port, this machine's address, and the mapping description `btm-playtest` |
| any machine on the local network | from a host "on the local network": its name, the map, the seats and the invite code, secret included |
| an observer on the path | everything sent, in the clear; with one captured datagram it can search the 2^40 secrets offline, each try costing one stretch |

**Text from peers.** A name is cut to 20 bytes at a character boundary and each control character becomes a space, both when sent and when received; a map name likewise to 64 bytes (32 in a discovery answer, where a control character makes the answer invalid instead).

### 4.11 What the player sees

The multiplayer build's screens replace the plain build's multiplayer menus (specs/presentation-frontend.md, section 4.E), which it never opens. Everything else (the main menu, the skirmish's map selector, the match, the score screen) is as specs/presentation-frontend.md and specs/presentation-interface.md say, with the changes below. Sounds are requested as in specs/presentation-frontend.md, section 4.E.1, "Sounds".

#### The way in

The main menu's `MULTI`: sound `BIGBUTTON`; no busy cursor and no check for `maps/multiplay.tdf` (specs/presentation-frontend.md, 4.A.3.4); the main menu's layer closes, the screen is blanked, and Select Connection opens in the next frame.

#### Select Connection (`SELPROV.GUI`)

Opened as specs/presentation-frontend.md, 4.E.3, steps 2 and 3 (game palette, no-background mode), then blanked; in the next frame the backing picture `selconnect2` is set, kind 18 with 1 is sent, and the record is read. The list `DPLAY` gets these rows, the first selected:

| Row | Text | Way in |
| --- | --- | --- |
| 0 | `Host a game on the local network` | host on the local network |
| 1 | `Host a game over the internet` | host over the internet |
| 2 | `Join a game with an invite code` | join with a code |
| 3 to 5 | `Join NAME's game  (MAP, T/N)` (two spaces before the parenthesis; `a player` for an empty name; at most 79 bytes) | join that game |

Rows 3 to 5 are the first three games of the record's found list, in the order the list has them; a row stays on its game while the game is on the list, and a new game comes last. In each frame the rows are made again from the record; when they changed, the selected row stays on its game, or moves to the last row when its game is gone. The slider `SLIDER` is inactive and `SERVICEX` is hidden. The button `SETTINGS` reads `Your Name`. The Enter gadget is `SELECT`.

| Gadget | Sound | Effect |
| --- | --- | --- |
| `SELECT`, or `DPLAY` selected | `BIGBUTTON` | the selected row's way in (below); the layer stays |
| `PREVMENU` | `PREVIOUS` | kind 18 with 0; the main menu opens |
| `SETTINGS` | `OPTIONS` | the name box opens; after it nothing else follows |

**Choosing a way in.** The record is read. With no session record: a message box `Multiplayer is not available in this program.` For row 2: the code box opens. For the other rows: when the record says the player has no name (flag 4 clear) the name box opens first, and the way in goes on after its OK; otherwise it goes on at once:

| Way in | Request | Result 1 | Result 0 |
| --- | --- | --- | --- |
| row 0 | kind 1 | the wait box | the refusal box |
| row 1 | none | the internet notice box (below) | |
| rows 3 to 5 | kind 19 with the row's game number | the wait box | the refusal box |
| row 2, after the name box | kind 3 with the code kept from the code box | the wait box | the refusal box |

**The refusal box** is a message box with the record's failure text, or `That did not work.` when it is empty.

#### The name box and the code box (`TCP.GUI`)

Both open in dim mode over the screen; the label `TEXT` (at x 20, 330 wide) and the text input `ADDRESS` are set, `ADDRESS` gets the focus, the Enter gadget is `OK`.

| | Name box | Code box |
| --- | --- | --- |
| `TEXT` | `Your name, as the other players will see it:` | `Invite code (Ctrl+V pastes it):` |
| `ADDRESS` | the player's current name, caret at its end; at most 12 characters | empty; at most 40 characters; at x 15, 470 wide |

`OK`, or Enter in `ADDRESS` (sound `BIGBUTTON`), with the text trimmed:

| Box | Text | Effect |
| --- | --- | --- |
| name | empty | message box `Type a name first.`; the box stays |
| name | kind 4 gives 0 | `ADDRESS` is emptied; the refusal box; the box stays |
| name | kind 4 gives 1 | the box closes; the way in that asked for it goes on |
| code | empty | message box `Paste the invite code with Ctrl+V, or type it.`; the box stays |
| code | no name yet: kind 20 gives 0 | the refusal box; the box stays |
| code | no name yet: kind 20 gives 1 | the code (at most 63 bytes) is kept, the box closes and the name box opens; after its OK the join goes on (kind 3) |
| code | a name: kind 3 gives 0 | the refusal box; the box stays |
| code | a name: kind 3 gives 1 | the box closes; the wait box opens |

`PREV` (sound `PREVIOUS`) closes the box. When a message box over the name box or the code box closes, `ADDRESS` gets the focus again with the caret at its end.

**Ctrl+V** in any text input of the widget kit: `ClipboardGet` with `cap` 255; each byte, in order, is inserted at the caret by the input's own rules (specs/presentation-interface.md, 4.3.9: the characters it takes, its maximum, at most 127, and the text at most the input's width - 4 pixels). A byte outside 32 to 126 is left out; a space is left out when the input is empty so far or it is the last byte. The first character that would make the text too wide ends the paste.

#### The message boxes (`MSGBOX.GUI`)

A message box of these screens opens in dim mode, centred on the screen. Its text is broken into at most 16 lines no wider than 400 pixels (at spaces and at line ends; an empty line keeps its place), each a label 15 high, 400 wide, at x 10, the first at y 20, the next `font height + 5` lower. The box is 420 wide and `lines × (font height + 5) + OK's height + 45` high. Its buttons, at its foot (15 from the bottom and right edges):

| Box | Text | Buttons | Enter | Escape | OK | Cancel |
| --- | --- | --- | --- | --- | --- | --- |
| message | as given | `OK` | OK | OK | closes; the box under it (name or code box) is on top again | |
| refusal | the failure text, or `That did not work.` | `OK` | OK | OK | closes | |
| failure | the record's failure text, or `The game ended.` | `OK` | OK | OK | kind 13; closes | |
| internet notice | the record's internet notice | `Cancel` left of `OK` | OK | Cancel | kind 2: 1, the wait box; 0, the refusal box | closes |
| wait | below | `Cancel` alone, at the right | Cancel | Cancel | | kind 11; closes |

`Cancel` is a copy of `OK`, at least 90 wide, with Escape as its quick key. OK plays `BIGBUTTON`, Cancel `PREVIOUS`.

**The wait box** says:

| When | Text |
| --- | --- |
| the record has a reply code | `The host does not answer: its router let nothing in. Your reply code was copied to the clipboard: send it to the host the way the invite came, to paste in their room.`, an empty line, then the reply code |
| joining (row 2 or a found game) | `Joining the game...` |
| hosting over the internet | `Asking the servers for this machine's address...` |
| hosting on the local network | `Opening the game...` |

While the phase is 1 and the wait box is open, a reply code that appears or changes opens the wait box again with the new text. A guest's reply code is made only for a code whose host is over the internet without a forwarded port: when 5 seconds pass with no answer, the public servers are asked for this machine's outside address; the guest's machine then waits up to 60 seconds in all, and otherwise 20.

#### What the screens follow

In each frame of these screens, before the update, the record is read and:

| Phase | Effect |
| --- | --- |
| 2 or 3, battle room not open, no box or the wait box open | every layer closes, the screen is blanked, and the battle room opens in the next frame |
| 2 or 3, battle room open, the record's revision changed, no box and no map selector open | the room shows the record again |
| 5, the failure box not yet shown for it | from the battle room, or with no layer open: every layer closes, the screen is blanked, Select Connection opens and the failure box opens over it. Otherwise the open box closes and the failure box opens over the screen |
| 6 | kind 13; every layer closes; the main menu opens |

#### The battle room (`LOUNGE2.GUI`)

Opened with no open mode; the backing picture `battleroom` is set with its palette. These gadgets are hidden: `MEMx`, `READYx`, `PINGx`, `RESx`, `ALLYx`, `CDx`, `TEAMICONSx`, `METAL`, `ENERGY`, `RESCTEXT`, `ENERGYTEXT`, `METALTEXT`, `MAXUNITS`, `MAXUNITSTEXT`, `GAMEOPEN`, `CHEATING`, `WATCHING`, `RESTRICTIONS`, `SYNCHING`, `battlestart`, and every label linked to `ENERGY`, `METAL`, `MAXUNITS`, `CHEATING`, `WATCHING` or `GAMEOPEN`.

**Seats.** For each of 10 rows p (only the first `number of seats` rows show), four gadgets 20 × p pixels below the templates: the name (a copy of `PLAYERx`, named `PLAYERp`), the side (`SIDEx`, `SIDEp`), the colour (`LOGOx`, `LOGOp`: a hot spot showing frame `colour` of `32xlogos` in `textures/logos.gaf`) and the team (`TEAMp`: a hot spot 37 wide, centred in the place of `TEAMICONSx`, on the name's line, showing a made picture: the name button's picture cut to 36 pixels, both its ends kept, with `-` for no team or the team's number in the middle, grayed and faded by -20 for a seat this player may not change). The team pictures are drawn in the room's first frame and shown from the next.

| Seat | Name text | Name button | Side, colour, team shown | Changeable by this player |
| --- | --- | --- | --- | --- |
| a person's | the name, and ` (you)` for this player's seat | for the host, every seat but its own; grayed otherwise | yes | its own |
| a computer player's | `Computer` | as above | yes | the host |
| open | `Open` | as above | no | no |

The side button shows stage 0 for ARM and 1 for CORE. A seat this player may not change has its side button grayed, and its colour and team do not answer clicks.

**Options and map.** `COMMANDER` shows commander death (stage 0 or 1), `FIXEDLOC` fixed start positions (0 or 1), `MAPPING` stage 1 when the mapping value is 0, else 0, `LOSTYPE` the line of sight (0 true, 1 circular, 2 permanent). `MAPNAME` shows the map. For a guest these and `MAP` are grayed.

**Message lines.** `OUTPUT` lists the record's lines, scrolled to show the last ones, with no row selected. The text input `MESSAGE` takes 127 characters, is 414 wide and has the focus. `HELPTEXT` is empty, at (21, 322), 300 wide.

**Start.** `START` reads `Start Game` when the role is host and flag 1 is set; otherwise `Starting` in phase 3, else `Waiting`. It is grayed except for `Start Game`.

**Clicks:**

| Gadget | Who | Sound | Effect |
| --- | --- | --- | --- |
| `PREVMENU` | both | `PREVIOUS` | kind 11; every layer closes; Select Connection opens |
| `START` | host, flag 1 | `BIGBUTTON` | kind 9; result 0: the refusal box |
| `START` | otherwise | none | nothing |
| a guest's name | host | `MULTI` | the remove box |
| an open seat's name | host | `MULTI` | kind 17 with the slot and 1 |
| a computer seat's name | host | `MULTI` | kind 17 with the slot and 0 |
| side, changeable seat | | `MULTI` | kind 7 with the slot and the other side |
| colour, changeable seat | | `MULTI` | kind 15 with the slot and the next colour after the seat's (counting up from it, 9 followed by 0) that no other non-open seat has; the seat's own colour when every other is taken |
| team, changeable seat | | `MULTI` | kind 16 with the slot and the next of none, 1, 2, 3, 4, none |
| `COMMANDER` | host | `MULTI` | kind 6 with 1 and the other value |
| `FIXEDLOC` | host | `MULTI` | kind 6 with 2 and the other value |
| `MAPPING` | host | `MULTI` | kind 6 with 3 and 1 when the mapping value is 0, else 0 |
| `LOSTYPE` | host | `MULTI` | kind 6 with 4 and (line of sight + 1) mod 3 |
| `MAP` | host | `MULTI` | the skirmish's map selector opens over the room (specs/presentation-frontend.md, 4.C.5), with the room's map as the skirmish's map. When it closes, the skirmish's own map is put back, and the map chosen, when not empty and not the room's map, is sent (kind 5) |
| an option button | guest | the kit's | the room shows the record again (the host's value) |
| Enter in `MESSAGE` | host | none | a non-empty text is sent as kind 10; the input is emptied |
| Enter in `MESSAGE` | guest | none | a non-empty text is sent as kind 14 (no effect); the input is emptied |
| `OUTPUT` | host, with an invite code | none | kind 14 |

Each seat click shows the record again; a change appears when the host's lobby has taken it.

**The remove box** (`YESORNO.GUI`, dim mode): `TITLE` reads `Remove NAME from the game?`; Enter is `CHOICE1`, Escape `CHOICE2`. `CHOICE1`: sound `MULTI`, kind 8 with the slot. `CHOICE2`: the box closes.

#### The invite code

When the host's session first has its invite code, the code is put on the clipboard and the room gets these lines (each wrapped at 48 characters):

| Line | Text |
| --- | --- |
| 1 | `Invite code, on the clipboard (click to copy):`, or without a clipboard `Invite code (no clipboard: give it as shown):` |
| 2 | the code |
| 3 | on the local network, answering the others' lists: `People on this network see this game in their list and can join it.`; on the local network, not able to answer: `Others here cannot see this game in their list (port 40917 busy): give them the code.`; over the internet: `Give it only to the people you invite: it holds your address.` |
| 4 | on the local network: `Player cannot get in? Allow btm-playtest in this machine's firewall.`; over the internet with the port forwarded: `Your router opened the port: the code is all a player needs.`; over the internet, the port not forwarded: `Your router did not open the port. A player who cannot join gets a reply code: paste it below.` |
| 5 | only when the servers saw this machine at two addresses: `This router maps per destination: players on the internet may not get through. Forward a port to this machine, or host on the local network.` |

A click on the lines copies it again (kind 14). A guest's reply code is pasted by the host into `MESSAGE` and sent with Enter.

#### The match

The core plays the match on a machine of its own; the menus' screens are not drawn until it ends. The match is a skirmish-type match (game type 2) with the players' names.

**The notice** is a short text of the session's state, in phase 4:

| Shown to | When | Notice |
| --- | --- | --- |
| host | before the start, a player missing | `waiting for players: J of N have joined` |
| host | before the start, everyone in | `waiting for the others to load` |
| both | the match is paused | `paused by a player` |
| host | a guest's commands are late | `waiting for NAME` (the player's name in the match; `waiting for slot S` when the match has no name for it) |
| guest | before the first tick | `waiting for the others to load` |
| guest | no bundle for 300 ms, not paused | `waiting for the host` |
| both | otherwise | none |

In each battle frame, at the pause picture's place (x = (screen width + 128) / 2, y = screen height / 2; specs/presentation-interface.md, 4.8.1): `paused by a player` draws the pause picture `anims/igtitles.gaf:igpaused:0` unless this machine's own pause request is on (then the module draws it already); any other notice is drawn as text in the font `comix`, colour 255 (the other two colour values 254, 254), at (x - w / 2, y), w being the text's width in the widget kit's font.

**Pause.** The Pause key, and every dialog that requests a pause or its end (specs/presentation-interface.md, 4.8.1 and 4.8.2), sends the host a pause request whatever its value; each request turns the session's pause over, for every player. The module's own pause picture follows this machine's pause request, not the session's: when two players each press Pause once, the match runs on and both still show the pause picture (Q9).

**Speed.** A speed request (keys or the options menu) goes to every machine and takes effect before the same tick everywhere (1 to 20); it is shown as specs/presentation-battle.md says.

**Chat and console lines** are not carried.

#### The end of a match

When the match is decided the score screen follows as for a skirmish. Its main menu button (specs/presentation-frontend.md, 4.F) also sends kind 12; the menus then go to phase 6 and the main menu opens. Any other end shows the failure box over Select Connection:

| End | Failure text |
| --- | --- |
| a desync, also one found while the end screens show | `The players' games stopped agreeing (a desync), so the match was stopped. The records are in the btm-net folder.` |
| the host silent for 15 seconds (a guest's drop) | `The connection to the host was lost.` |
| the host left the match | `The host ended the match; N datagrams refused.` (N the session's count of refused datagrams) |
| the host removed this player | `The host removed you from the game.` |
| this machine fell too far behind | `This machine is too far behind the host; N datagrams refused.` |
| the host stopped taking this machine's hashes | `The host does not acknowledge this machine's sync hashes; N datagrams refused.` |
| the module ended the match (its `Frame` returned 1) | `The player left the match; N datagrams refused.` |

A host's guest that stalls makes the host's match wait (`waiting for NAME`) until the guest is dropped; the match then goes on without it. A player that closes the window ends the program.

**Failures before the match** (the failure box, from the wait box or the battle room):

| Cause | Failure text |
| --- | --- |
| no answer from the host's address | `The host does not answer. Check that the code is the one the host gave and that the host's game is still open. On one network, the host's firewall must let btm-playtest in on private networks.` |
| the host answers, but not with a welcome | `The host's address answers, but not with a welcome.` |
| refused: the match has begun or is full | `The game has begun or is full.` |
| refused: another build | `The host's program is of another build. Both players need btm-playtest of the same build.` |
| refused: other game data | `The host's game data differs from this machine's.` |
| refused: another version | `The host answered but refused: the host speaks another version.` |
| refused: another match | `The host answered but refused: the host was given another match.` |
| refused: the slot | `The host answered but refused: the slot is taken or is not a person's.` |
| removed by the host | `The host removed you from the game.` |
| the host left its room | `The host closed the game.` |
| the host silent 15 seconds in the lobby | `The host left the game, or the connection was lost.` |
| the host started but the match did not come within 20 seconds | `The host started the match but did not send it.` |
| the match fetched is not the one named | `The match the host sent is not the one it named.` |
| no server answered (hosting over the internet) | `No server answered, so this machine's address from outside is not known. UDP may be blocked here. On one network, host on the local network instead.` |
| no network (hosting on the local network) | `This machine has no network.` |
| any other reason R | R with its first letter in capitals and a full stop added when it has none |

A guest of another build is let in: only the host's room warns (`Warning: NAME runs another build of the program. The match may go out of step.`). If the builds compute differently, the match ends with the desync text.

#### Closing the program

When the program closes while the phase is 1, 2 or 3, the session is left (kind 11) and the goodbyes are given 300 ms.

## 5. Exactness

### 5.1 Frames, keys and the bodies of a match

**Integers.** Every integer on the wire is unsigned and little endian: u8, u16, u32 or u64.

**The datagram.**

| Offset | Bytes | Field | Value |
| --- | --- | --- | --- |
| 0 | 2 | magic | `62 54` (`bT`) |
| 2 | 1 | version | 1 |
| 3 | 1 | type | 1 to 15 (below) |
| 4 | 8 | link id | u64 |
| 12 | 8 | packet number | u64 |
| 20 | *n* | body | *n* from 0 to 1172 |
| 20 + *n* | 8 | tag | the first 8 bytes of the BLAKE3 keyed hash, under the direction's key, of bytes 0 to 19 + *n* |

A datagram is 28 to 1200 bytes. A body that would make it longer is not sent.

**The tag and the keys.** The tag is BLAKE3 in keyed-hash mode (the BLAKE3 specification) with a 32-byte key, cut to its
first 8 bytes; it covers the header and the body. `derive_key` is BLAKE3's key-derivation mode with the context string
given. The invite's secret is 5 bytes *s*; the invite version is 1.

| Key | Definition |
| --- | --- |
| session key *K* (32 bytes) | seed = `01 05` *s* (7 bytes); *k* = derive_key(`"btm-net 2 stretch"`, seed); then for *i* = 0 to 399999: *k* = keyed_hash(*k*, seed followed by *i* as u32); *K* = *k* |
| hello key | derive_key(`"btm-net 1 hello"`, *K*): the join's packets (link id 0, packet number 0) |
| link key of a direction | derive_key(`"btm-net 2 link"`, the byte 32 (`20`), *K* (32), guest nonce (16) host nonce (16) shared (32) *d* (1)): 98 bytes, *d* = 1 for guest to host, 0 for host to guest; shared is X25519 (RFC 7748) of the end's secret with the other end's public key, from the join |

Every session packet (types 7 to 12 and 14) is tagged with the link key of its direction.

**Packet numbers and the replay window.** Each direction of each link numbers its datagrams from 0, one more per
datagram, as u64; numbers do not wrap. The receiver keeps the highest number taken, *top*, and which of *top*, *top* − 1,
..., *top* − 63 were taken.

| Number *n* arriving | Result |
| --- | --- |
| first of the link | taken; *top* = *n* |
| above *top* | taken; *top* = *n*; numbers 64 or more below the new *top* are forgotten |
| *top* − 63 to *top*, not yet taken | taken |
| *top* − 63 to *top*, already taken | refused |
| below *top* − 63 | refused |

Only a number above *top* (or the first) moves the peer's address for the other end.

**Types.**

| Code | Type | Direction | In a match |
| --- | --- | --- | --- |
| 1 | `Hello` | guest to host | join only |
| 2 | `Welcome` | host to guest | join only |
| 3 | `Lobby` | host to guest | join; a removal ends a guest's match |
| 4 | `Ready` | guest to host | join only |
| 5 | `Start` | host to guest | join only |
| 6 | `Loaded` | — | never sent |
| 7 | `Input` | guest to host | commands and bundle ack |
| 8 | `Bundles` | host to guest | bundles and command ack |
| 9 | `State` | both | tick, pause, hashes and hash ack |
| 10 | `Verdict` | host to guest | desync |
| 11 | `Ping` | guest to host | round-trip probe |
| 12 | `Pong` | host to guest | its echo |
| 13 | `Punch` | host to guest | join only |
| 14 | `Bye` | both | the sender leaves |
| 15 | `Seat` | guest to host | lobby only |

**A command** (its wire form, the bytes a bundle entry or an `Input` entry carries):

| First byte | Command | Rest | Length |
| --- | --- | --- | --- |
| `00` | `Send` | payload length *m* (u8, 4 to 112), then the payload | 2 + *m* |
| `01` | `Pause` | — | 1 |
| `02` | `Speed` | the speed (u8) | 2 |
| `03` | `Leave` | — | 1 |

A bundle entry decodes as a command only when its bytes are exactly one command of this table. The longest command is
114 bytes.

**Bodies.** Every decoder reads fields in order and refuses a body that is cut short or has bytes left over.

`Input` (guest to host):

| Field | Width | Value |
| --- | --- | --- |
| ack tick | u32 | the highest tick whose bundle the guest has in order |
| first | u32 | the number of the first command here |
| count | u8 | 0 to 255 |
| per command: length | u8 | 1 to 114 (else refused) |
| per command: bytes | length | the command |

`Bundles` (host to guest):

| Field | Width | Value |
| --- | --- | --- |
| ack command | u32 | the next command number expected of this guest |
| host tick | u32 | the last tick closed |
| first | u32 | the tick of the first bundle here |
| count | u16 | the bundles this packet stands for, at most 1024 (else refused) |
| then entries until *count* bundles | | |
| a run of empty bundles | u16 `ff ff`, u16 run | *run* empty bundles; *run* 1 or more and not past *count* (else refused) |
| a bundle | u16 *k*, then *k* commands | *k* 1 to 65534 (0 is refused: an empty bundle is a run) |
| per command: slot | u8 | 0 to 9 (else refused) |
| per command: length | u8 | 1 to 114 (else refused) |
| per command: bytes | length | the command |

A bundle whose commands' sizes (2 + length each) add up to more than 1000 is refused. The host writes a bundle only when
2 plus that sum is at most 1000 (see 4.3, "Bundles").

`State` (both ways):

| Field | Width | Value |
| --- | --- | --- |
| tick | u32 | host: last tick closed; guest: last tick played |
| pause revision | u32 | 0 |
| paused | u8 | 0 or 1 (else refused); a guest sends 0 |
| ack | u32 | the next hash number the sender expects; a guest sends 0 |
| first | u32 | the number of the first hash here; the host sends 0 |
| count | u8 | 0 to 8 (else refused); the host sends 0 |
| per hash: tick | u32 | |
| per hash: hash | u64 | |

`Verdict` (host to guest):

| Kind byte | Then | Limits |
| --- | --- | --- |
| `01` desync | tick u32; count u8; per pair: slot u8, hash u64 | count at most 10, slot below 10 (else refused); the sender writes at most 10 pairs |
| `02` drop | slot u8; tick u32 | slot below 10 |
| `03` end | length u8; reason, *length* bytes | length at most 100; the sender cuts the reason to 100 bytes; the receiver reads it as UTF-8 with invalid bytes replaced (U+FFFD) and every control character replaced by a space |

Any other kind byte is refused. `Ping` and `Pong`: one u64, the time in milliseconds. `Bye`: empty (its body is not
read).

**What a sender puts in one packet.** The body room is 1172 bytes.

| Body | Rule |
| --- | --- |
| `Input` | commands oldest first while the count is below 255 and the body with the next command (1 + its length more) stays within 1172; it stops at the first that does not fit |
| `Bundles` | from the first unacknowledged bundle while fewer than 1024 are stood for: a run of consecutive empty bundles (cut so that the total stays at most 1024) when 4 more bytes fit; else the next bundle when its size (2 + the sum of 2 + length) fits; it stops at the first that does not fit |
| guest `State` | the 8 oldest unacknowledged hashes, or all when fewer |

**Numbers.** Ticks, command numbers and hash numbers are u32; acknowledgement arithmetic is modulo 2^32 (4.3).

**Constants.**

| Constant | Value |
| --- | --- |
| magic | `bT` (`62 54`) |
| datagram version | 1 |
| invite version (in the session key) | 1 |
| invite secret | 5 bytes |
| header | 20 bytes |
| tag | 8 bytes |
| largest datagram | 1200 bytes |
| largest body | 1172 bytes |
| stretch rounds | 400000 |
| replay window | 64 numbers |
| longest command | 114 bytes |
| `Send` payload | 4 to 112 bytes |
| bundles one `Bundles` stands for | at most 1024 |
| bytes of one bundle | 1000 |
| commands of one slot in one bundle | 64 |
| hashes in one `State` | 8 |
| pairs in a desync verdict | 10 |
| reason of an end verdict | 100 bytes |
| first tick | 1 |
| input delay | 2 by default, 0 to 60 |
| hash interval | 30 by default, 1 to 100000 |
| tick length | 33 ms by default, at least 1 |
| game speed | 10 at the start; 1 to 20 for the clock |
| flight: least gap | 10 ms |
| flight: keepalive | 100 ms |
| pass | at least every 2 ms |
| ticks closed in one pass | 5 |
| closed bundles waiting for the host's own match | below 300 to close another |
| clock catch-up | a due time more than 30 periods late becomes now |
| stall | 90 ticks behind |
| drop for silence (host, default) and loss of the host (guest) | above 15000 ms |
| drop for staying behind | above 30000 ms |
| unacknowledged bundles per link (host) | 3600 |
| unacknowledged commands (guest) | 256 |
| commands of a guest waiting at the host | 512 |
| bundles a guest holds unplayed | 900 |
| unacknowledged hashes (guest) | 4096 |
| host's own hashes kept | 256 |
| pongs pending per link | 4 |
| guest's "waiting for the host" | above 300 ms with no new bundle |
| sending after the match ends | 400 ms |
| guest's `Bye` after the end | 3, one per pass |
| host's forced `Bye` after the end | from the 61st pass |
| host leaving its lobby | `Bye` at 0, 30, 60, 90, 120 ms; closed at 150 ms |

### 5.2 Setup, digests, discovery and the router

All multi-byte integers of the frame and of the bodies are little-endian unless a table says otherwise. STUN and NAT-PMP fields are big-endian, as their RFCs define.

**Constants**

| Name | Value |
| --- | --- |
| protocol number | 5 |
| invite format | 1 |
| secret | 5 bytes |
| code characters after `BTM` | 20 (28 with `BTM` and the dashes) |
| frame magic, version | `bT` (0x62 0x54), 1 |
| frame header, tag | 20 bytes, 8 bytes |
| largest datagram | 1200 bytes (largest body 1172) |
| largest name | 20 bytes |
| largest map name | 64 bytes (lobby), 32 bytes (discovery answer) |
| largest match text | 4096 bytes; parts of 1000 bytes |
| "any slot" | 255 |
| stretch rounds | 400000 |
| `Hello` resend | 250 ms |
| join timeout | 20 s; 60 s after the reply-code step began |
| reply-code wait | 5000 ms (`--reply-after-ms`) |
| `Punch` resend, duration | 250 ms, 20 s |
| wrong `Hello`s | 20 in 10 s shuts a source out for 60 s; 1024 sources tracked |
| STUN sends | at 0, 500, 1500, 3500 ms; end at all answered, first answer + 1000 ms, or 7500 ms |
| STUN keep-alive | every 5000 ms until the clock starts |
| default STUN servers | `stun.l.google.com:19302`, `stun.cloudflare.com:3478` |
| discovery port | UDP 40917 |
| discovery query interval, list expiry, list size | 1000 ms, 3500 ms, 8 |
| discovery "looked at" window | 3000 ms |
| discovery answers | 10 per s, burst 20; one per source per 250 ms; 32 sources, 4000 ms |
| port-map budget | 2000 ms |
| NAT-PMP port, resends | 5351; after 250, 500, 1000 ... ms |
| SSDP | 239.255.255.250:1900, TTL 2, at most 2 searches, 300 ms waits, 900 ms window |
| SOAP timeout | 1000 ms (connect, read and write each); description GET: rest of the budget, at least 100 ms |
| HTTP reply read | at most 65536 bytes |
| lease asked | 3600 s; renewed every max(L/2, 5) s; NAT-PMP delete waits 250 ms |

**Invite code.** The 100-bit value V, most significant bit first:

| Bits | Field |
| --- | --- |
| 99–98 | format, 1 |
| 97 | the router forwards the port |
| 96 | the router maps per destination |
| 95–64 | IPv4 address, first octet highest |
| 63–48 | UDP port |
| 47–8 | secret, byte 0 highest |
| 7–0 | CRC-8 of bits 99–8 |

The CRC: register c = 0; for each of the 92 bits from bit 99 down to bit 8: t = (c >> 7) XOR bit; c = (c << 1) mod 256; if t = 1 then c = c XOR 0x07. The CRC is the final c (polynomial x^8 + x^2 + x + 1, initial 0, no reflection, no final XOR).

Encoding: character i (i = 0 to 19) is ALPHABET[(V >> (5 × (19 − i))) AND 31]; `-` precedes characters 0, 4, 8, 12, 16; the result is `BTM` followed by these 25 characters.

Decoding: remove every whitespace character and `-`; make ASCII letters upper case; when the length is 23 or 35 and the first three are `BTM`, remove them; length 32 is "another version"; length other than 20 is "not complete"; map `O` to 0 and `I`, `L` to 1, then each character to its index in the alphabet (a character with none is refused, naming the character as typed after case folding); V = the 20 five-bit values, first highest; refuse when the CRC of bits 99–8 is not bits 7–0; refuse a format other than 1; refuse port 0 or address 0.0.0.0, 255.255.255.255 or 224.0.0.0/4.

An address is **private** when it is in 10.0.0.0/8, 172.16.0.0/12, 192.168.0.0/16, 127.0.0.0/8 or 169.254.0.0/16.

The frame, the drop rule and the keys are in section 5.2.1.

**`Hello` body** (152 to 172 bytes; datagram 180 to 200)

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 16 | guest nonce |
| 16 | 1 | protocol, 5 |
| 17 | 1 | slot asked for (255: any) |
| 18 | 32 | BLAKE3 hash of the guest's own match text, or zeros |
| 50 | 32 | build digest |
| 82 | 32 | data digest |
| 114 | 32 | X25519 public key |
| 146 | 1 | name length n, at most 20 |
| 147 | n | name, UTF-8 (invalid sequences read as U+FFFD), then cleaned |

A body that ends after byte 16 with a protocol other than 5 is refused with reason 1 even when the rest is missing.

**`Welcome` body**

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 16 | the guest nonce it answers |
| 16 | 1 | 0: joined; 1 to 6: refused, with this reason |
| 17 | 16 | host nonce (joined only, to the end of the table) |
| 33 | 32 | host X25519 public key |
| 65 | 8 | link id |
| 73 | 1 | slot (below 10) |
| 74 | 32 | match-text hash (zeros) |
| 106 | 2 | match-text length (0; at most 4096) |
| 108 | 4 | first tick (1) |
| 112 | 4 | input delay (at most 60) |
| 116 | 4 | hash interval (not 0) |

A refused `Welcome` body is 17 bytes (datagram 45); a joined one 120 (datagram 148). A reason byte above 6 makes the `Welcome` invalid.

**Other packets tagged with the hello key**

| Packet | From | Body |
| --- | --- | --- |
| `Ready` | guest | guest nonce (16): "still here"; or guest nonce and a part index (17): "send this part" |
| `Start` | host | guest nonce (16), part index (1), 1 to 1000 bytes of the match text from offset index × 1000 |
| `Lobby` | host | the table below |
| `Punch` | host | empty |

**`Lobby` body**

| Field | Width | Value |
| --- | --- | --- |
| guest nonce | 16 | the guest it answers |
| revision | u32 | changes whenever anything below does |
| state | u8 | 0 waiting, 1 removed, 2 started |
| (started only) match-text hash | 32 | the BLAKE3 hash of the fixed match text |
| (started only) text length | u16 | 1 to 4096 bytes |
| (started only) slot | u8 | the slot the guest plays in the match, below 10; it may differ from its lobby slot |
| seat count *n* | u8 | at most 10 |
| per seat: slot, taken, name length *m*, name | u8, u8, u8, *m* | slot below 10; taken 0 or 1; *m* at most 20; the name cleaned as section 4.10 says |
| map length *m*, map | u8, *m* | *m* at most 64 |
| (optional) extra length *e*, extra | u8, *e* | present only when *e* is 1 to 64. A match made of flags sends: commander death, fixed start positions (0 or 1), mapping, line of sight, the seat count *k*, then per lobby slot 0 to *k* − 1 its side (0 ARM, 1 CORE), colour (0 to 9), team (0 none, 1 to 4) and computer player (0 or 1). A match of a scenario file sends none |

A seat the extra bytes don't cover has side *slot* mod 2, colour *slot*, no team, and is not a computer player's. A guest refuses a `Lobby` with another nonce, an unknown state, a started state with a text length of 0 or over 4096 or a slot of 10 or more, or any limit above broken.

**Build digest.** BLAKE3 hash of: [5] ‖ COMMIT ‖ [0] ‖ for each module in this order: NAME ‖ [0] ‖ BLAKE3(module binary). COMMIT is the ASCII text of the commit the program was built from: 40 lower-case hex digits, followed by `-dirty` when tracked files had changes, or `unknown`. The modules, in order: `economy`, `units`, `orders`, `players`, `features`, `weapons`, `map`, `wind_meteors`, `targeting`, `ai`, `los_radar`, `pathfinding`, `scripts`, `movement`, `mission`, `presentation`, `presentation_mp` (the multiplayer build of the presentation module).

**Data digest.** Take the regular files directly in the game directory (not in subdirectories; a symbolic link is not a regular file) whose lower-cased name has, after its last `.`, the extension `hpi`, `ufo`, `ccx`, `gp3` or `gpf`. Sort the (lower-cased name, size) pairs by name bytes, then size. The digest is the BLAKE3 hash of, for each pair in order: NAME (UTF-8) ‖ [0] ‖ size as u64 LE. A directory that cannot be read gives the hash of nothing.

**Match-text hash** (in `Hello`, `Lobby`): the BLAKE3 hash of the text's bytes.

**STUN** (RFC 5389, big-endian)

| Message | Layout |
| --- | --- |
| request | 0x0001, length 0x0000, cookie 0x2112A442, 12-byte transaction id; nothing more |
| response taken | type 0x0101; first byte's top two bits 0; cookie 0x2112A442; the transaction id asked; length a multiple of 4 and equal to the datagram's length − 20; attributes, each type (2), length n (2), value padded to a multiple of 4, none running past the end |
| address | from the first XOR-MAPPED-ADDRESS (0x0020) with n = 8 and family 1: port XOR 0x2112, address XOR 0x2112A442; else the first MAPPED-ADDRESS (0x0001) with n = 8 and family 1; port 0 or address 0.0.0.0 gives none |

MESSAGE-INTEGRITY and FINGERPRINT are not checked.

**Discovery query** (exactly 160 bytes)

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | `BTMD` |
| 4 | 1 | version, 1 |
| 5 | 1 | 1 (query) |
| 6 | 8 | number, u64 LE |
| 14 | 146 | zeros (not checked on receipt) |

**Discovery answer** (16 to 160 bytes)

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 4 | `BTMD` |
| 4 | 1 | 1 |
| 5 | 1 | 2 (answer) |
| 6 | 8 | the query's number |
| 14 | 1 | seats taken (at most seats in all) |
| 15 | 1 | seats in all (1 to 10) |
| 16 | 1 + n | host's name: n ≤ 20 bytes, UTF-8, no control character |
| | 1 + m | map: m ≤ 32 bytes, UTF-8, no control character |
| | 1 + 28 | the invite code as written (28 characters), which must decode |

The answer must end exactly after the code. The sender cuts the name and map to fit at a character boundary, control characters made spaces; the receiver refuses an answer whose texts are not valid UTF-8 or hold a control character.

**NAT-PMP** (RFC 6886, big-endian)

| Message | Bytes |
| --- | --- |
| address request | `00 00` |
| address reply taken | 12 bytes: `00`, `80`, result (2), time (4, not read), external address (4) |
| map request | `00 01 00 00`, internal port (2), external port asked (2), lifetime (4): mapping = game port, game port, 3600; delete = game port, 0, 0 |
| map reply taken | 16 bytes: `00`, `81`, result (2), time (4), internal port (2, must be the game port), external port (2), lifetime (4) |

Another version or opcode, or another size, is malformed and ignored.

**UPnP.** The search, sent as one datagram (CR LF line ends):

```text
M-SEARCH * HTTP/1.1
HOST: 239.255.255.250:1900
MAN: "ssdp:discover"
MX: 1
ST: urn:schemas-upnp-org:device:InternetGatewayDevice:1

```

A reply's first line starts `HTTP/1.1 200` or `HTTP/1.0 200`; header names are matched in any case; a `LOCATION` value of 512 characters or more is ignored. The URL: `http://` or `HTTP://`, a literal IPv4 host, an optional port (default 80, not 0), a path (default `/`) without spaces or control characters.

The description request: `GET PATH HTTP/1.1\r\nHOST: IP:PORT\r\nConnection: close\r\n\r\n` over TCP. The service types, in order of preference: `urn:schemas-upnp-org:service:WANIPConnection:2`, `urn:schemas-upnp-org:service:WANIPConnection:1`, `urn:schemas-upnp-org:service:WANPPPConnection:1`; the control URL is the first `controlURL` element after the matching `serviceType` element (element names compared without a namespace prefix and in any case); an empty control URL or one of more than 512 characters ends the way; a relative one gets a leading `/` when it has none.

A SOAP action:

```text
POST PATH HTTP/1.1\r\nHOST: IP:PORT\r\nCONTENT-TYPE: text/xml; charset="utf-8"\r\nSOAPACTION: "SERVICE#ACTION"\r\nContent-Length: LEN\r\nConnection: close\r\n\r\nBODY
```

with BODY (ARGS: `<NAME>VALUE</NAME>` for each argument in order, VALUE with `&`, `<`, `>` escaped):

```text
<?xml version="1.0"?>\r\n<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" s:encodingStyle="http://schemas.xmlsoap.org/soap/encoding/"><s:Body><u:ACTION xmlns:u="SERVICE">ARGS</u:ACTION></s:Body></s:Envelope>\r\n
```

| Action | Arguments, in order |
| --- | --- |
| `GetExternalIPAddress` | none; the reply's `NewExternalIPAddress` |
| `AddPortMapping` | `NewRemoteHost` empty, `NewExternalPort` P, `NewProtocol` `UDP`, `NewInternalPort` P, `NewInternalClient` this machine's address on the TCP connection, `NewEnabled` `1`, `NewPortMappingDescription` `btm-playtest`, `NewLeaseDuration` 3600 or 0 |
| `DeletePortMapping` | `NewRemoteHost` empty, `NewExternalPort` P, `NewProtocol` `UDP` |

A fault's UPnP error is the integer in its `errorCode` element. `AddPortMapping` succeeds on status 200; error 725 is retried with lease 0; any other error ends the way with `it refused the mapping (UPnP error E)`, or `it refused the mapping (HTTP C)` when there is no error code.

### 5.3 The match on the core

**The command wire form.**

| Command | Bytes | Length |
| --- | --- | --- |
| `Send` | `00`, *n* (one byte, 4 ≤ *n* ≤ 112), the *n* payload bytes | 2 + *n* |
| `Pause` | `01` | 1 |
| `Speed` *v* | `02`, *v* (one byte, any value; values outside 1 to 20 are skipped at application) | 2 |
| `Leave` | `03` | 1 |

Reading: a first byte above 3, a `Send` length outside 4 to 112, or fewer bytes than the command needs gives no
command. Every strict prefix of a command's wire form is no command.

**The kinds a player may send**, with their payload sizes in bytes (the payload layouts are those of the module that
receives the kind):

| Kind | Number | Size |
| --- | --- | --- |
| `LOS_RADAR_SHARE_MAP` | 136 | 12 |
| `PLAYERS_GIVE_UNIT` | 192 | 48 |
| `PLAYERS_TRANSFER` | 196 | 28 |
| `PLAYERS_SET_STORE` | 197 | 24 (always refused) |
| `PLAYERS_LEAVE_GAME` | 202 | 8 (always refused) |
| `PLAYERS_COMPACT_RANKS` | 205 | 8 |
| `PLAYERS_SET_WATCHING` | 206 | 16 |
| `AI_SET_SQUAD` | 226 | 12 |
| `ORDERS_QUEUE_BUILD` | 289 | 44 |
| `ORDERS_CANCEL` | 296 | 12 |
| `ORDERS_GROUP_COMMAND` | 297 | 112 |
| `ORDERS_GROUP_BUILD` | 298 | 112 |
| `UNITS_FORGET_ATTACKER` | 398 | 8 |

A unit ref is 3315584 + 280 · *k* for unit slot *k*; 0 is no unit.

**Hex encodings.**

| Where | Encoding |
| --- | --- |
| `scenario` of a record, `<hex>` of a `c` line | each byte as two lowercase hex digits, in byte order, no separator; read in either case; an odd number of digits or a non-hex digit is a bad line |
| `h` of a record, `sections.txt`, replay status, hashes in messages | the 64-bit value as 16 lowercase hex digits, zero-padded; a record's `h` value reads as any hex number that fits 64 bits |

**The record line grammar** (`<u>` a decimal 32-bit unsigned number; fields separated by runs of white space):

```text
record    = "btmrec 1" LF { line LF }
line      = "" | "slot " <u below 10> | "delay " <u> | "hash_every " <u above 0>
          | "scenario " hexbytes            (must decode to UTF-8)
          | "c " <tick u> " " <slot u below 10> " " hexbytes   (exactly one command, no byte left over)
          | "h " <tick u> " " hex64
          | "end " <tick u>
```

Words after the ones a line needs are ignored.

**The masked fields of the sync hash.**

| Field | Bytes masked | Value during the hash |
| --- | --- | --- |
| `Game.localPlayer` | 1 | 0x00 |
| `Game.playerIndex` | 1 | 0x00 |
| `Game.players[i].displayTimer`, *i* 0 to 9 | 4 each | 0x00000000 |
| `Game.units[k].flags`, *k* 0 to `Game.poolCount` − 1 | the second byte (bits 8 to 15) | that byte AND 0xF8 |

**The standalone sections**, in order, as `sections.txt` names them: `start`, `walk_new`, `maps` (each always
0000000000000000), `units`, `projectiles`, `players`, `features`, `wind`, `meteors`, `game`, `cells`,
`visibility`, `explored`, `spatial`, `mc18`, `pm<c>` for each movement class *c* with a pass map, `move_classes`,
`orders`, `mo<i>` for each alive unit slot *i*, `motions`, `order_effects`, `scripts`, `los_radar_index`,
`factory_index`, `unit_resources`, and at tick 1 only `df<i>` for each unit definition *i*, `unit_definitions`,
`weapon_definitions`, `mission`.

**The viewer's numbers.** Nobody is 10. A unit made gets bit 9 (0x200) for its owner. The seat's `displayTimer` gains
30 when below the tick counter. The eyeball of a death lasts 60.

### 5.4 The screens

**The session record** (`State`), version 3, little endian. Offsets from 0:

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 1 | version, 3 |
| 1 | 1 | phase: 0 idle, 1 being set up, 2 the battle room, 3 starting, 4 in the match, 5 failed, 6 over |
| 2 | 1 | role: 0 none, 1 host, 2 guest |
| 3 | 1 | this machine's slot (the lobby slot, the match's slot after the start), 255 none |
| 4 | 4 | revision (unsigned) |
| 8 | 1 | flags: 1 Start may be pressed; 2 (never set); 4 the player has a name |
| 9 | 1 | commander death, 0 or 1 |
| 10 | 1 | fixed start positions, 0 or 1 |
| 11 | 1 | mapping (1 unmapped) |
| 12 | 1 | line of sight: 0 true, 1 circular, 2 permanent |
| 13 | 1 | S, the number of seats (at most 10) |
| 14 | 1 | M, the number of message lines (at most 24) |
| 15 | 1 | 0 |
| 16 | | seven strings, in order: the player's name, the invite code, the reply code, the map, the match's notice, the failure text, the internet notice |
| | | S seats, each: slot (1), kind (1: 0 open, 1 a person's, 2 a computer player's), side (1: 0 ARM, 1 CORE), colour (1: 0 to 9), team (1: 0 none, 1 to 4), name (a string; `Computer` for a computer player's seat, empty for an open one) |
| | | M strings: the message lines, oldest first |
| | 1 | F, the number of found games (at most 8) |
| | | F games, each: number (4), seats taken (1), seats in all (1), host's name (string), map (string) |

A string is a length byte n (at most 255) and n bytes of UTF-8; a longer text is cut to 255 bytes at a character's start. With no session the options are 1, 1, 1, 0 and there are no seats. A seat that the lobby's extra data does not cover has side `slot mod 2`, colour `slot`, team 0. The invite code is set only for a host, and the reply code only for a guest that has made one. The found list is empty unless Select Connection is open (kind 18) and there is no session and no match; a game's number starts at 1 and counts up for each game found. The revision starts at 1 and goes up by 1 (wrapping) for each record that differs from the last one given in its length or in any byte but the revision's own; the first record has revision 2.

**Cleaning a name.** Characters are taken while the result stays at most 20 bytes; each control character becomes a space; the result is then trimmed. A name **looks like a code** when, trimmed and in upper case, it begins `BTM-` or `BTM `, or is a valid invite code, or begins `BTM` and is at least 7 bytes long with only letters, digits and `-` after `BTM`.

**The invite code** is `BTM` and 20 characters of the alphabet `0123456789ABCDEFGHJKMNPQRSTVWXYZ` in five groups of four, each group after a `-`: 28 characters. It holds 100 bits, highest first: the format (2 bits, 1), the port is forwarded (1), the router maps per destination (1), the IPv4 address (32), the UDP port (16), the secret (40), and a CRC-8 (polynomial 0x07, starting at 0, highest bit first) of the 92 bits before it. A code is read in either case, without regard to `-` and white space, with or without `BTM`, with `O` read as 0 and `I` and `L` as 1. Its reasons (`R`), and the failure text a refused code gives (`R` as a sentence):

| Fault | R | Failure text |
| --- | --- | --- |
| not 20 characters after `BTM` (and not 32) | `the code is not complete: it is BTM- and 20 more characters` | `The code is not complete: it is BTM- and 20 more characters.` |
| 32 characters, or a format other than 1 | `this code is from another version of the program` | `This code is from another version of the program.` |
| a character outside the alphabet | `the code has a character no code has: 'C'` | `The code has a character no code has: 'C'.` |
| the check fails | `the code was mistyped somewhere` | `The code was mistyped somewhere.` |
| port 0, or the address 0.0.0.0, 255.255.255.255 or multicast | `the code holds an address nothing can be sent to` | `The code holds an address nothing can be sent to.` |

**Breaking a message line.** A line is trimmed. While text is left: when it has at most 48 characters it is one piece; otherwise the piece ends at the last space among its first 48 characters (not at the first character), or after 48 characters when there is none; the rest, with its leading spaces removed, goes on.

**The internet notice**, with the two public servers asked by default:

`To host over the internet, public servers (stun.l.google.com and stun.cloudflare.com) are asked what address this machine has from outside. They see this machine's public IP address and nothing else.\n\nOK asks them. Cancel asks nobody.`

(`\n` is a line end.) With one server it reads `one public server (NAME) is asked`; with more, the names joined by `, ` and the last by ` and `. Each name is the server's address without its `:PORT`.

**The screens' texts:**

| Where | Text |
| --- | --- |
| Select Connection, row 0 | `Host a game on the local network` |
| Select Connection, row 1 | `Host a game over the internet` |
| Select Connection, row 2 | `Join a game with an invite code` |
| Select Connection, a found game | `Join ` + name (or `a player`) + `'s game  (` + map + `, ` + taken + `/` + total + `)` |
| Select Connection, `SETTINGS` | `Your Name` |
| no session record | `Multiplayer is not available in this program.` |
| name box label | `Your name, as the other players will see it:` |
| code box label | `Invite code (Ctrl+V pastes it):` |
| empty name | `Type a name first.` |
| empty code | `Paste the invite code with Ctrl+V, or type it.` |
| a code in the name box | `This box is for your name, as the other players will see it. The invite code goes in the box that asks for the code.` |
| a found game gone | `That game is no longer on the network.` |
| refused, no reason | `That did not work.` |
| failed, no reason | `The game ended.` |
| wait, joining | `Joining the game...` |
| wait, internet | `Asking the servers for this machine's address...` |
| wait, local network | `Opening the game...` |
| wait, reply code | `The host does not answer: its router let nothing in. Your reply code was copied to the clipboard: send it to the host the way the invite came, to paste in their room.` + `\n\n` + the code |
| box buttons | `OK` (the file's), `Cancel` |
| seat names | `Open`, `Computer`, name + ` (you)` |
| team buttons | `-`, `1`, `2`, `3`, `4` |
| Start | `Start Game`, `Starting`, `Waiting` |
| remove box | `Remove ` + name + ` from the game?` |
| notices | `waiting for players: J of N have joined`, `waiting for the others to load`, `paused by a player`, `waiting for NAME`, `waiting for slot S`, `waiting for the host` |
| title | `TA: Byte Tactics (btm play-test)`, and ` - ` + the notice |

The room's lines and the failure texts are those of sections 4.2 and 4.11.

**Sizes and limits:**

| What | Limit |
| --- | --- |
| a name typed in the name box | 12 characters |
| a name the session takes | 20 bytes after cleaning |
| a seat's name as the room keeps it | 23 bytes |
| a found game's name, map | 23, 39 bytes |
| the record's map, notice as the module keeps them | 63 bytes each |
| the invite code, a reply code | 28 characters |
| the code box | 40 characters; a code kept for after the name box, 63 bytes |
| `MESSAGE` | 127 characters |
| an `Act` or `ClipboardSet` text | 4096 bytes |
| the record the module reads | 4096 bytes |
| a record string | 255 bytes |
| `ClipboardGet` as the module calls it | 255 bytes |
| message lines kept | 24, each piece at most 48 characters (the module keeps 95 bytes of each) |
| a message box text | 319 bytes, 16 lines of 400 pixels |
| Select Connection's rows | 3 ways in and 3 games (the record has at most 8); 79 bytes a row |
| seats | 4 in the battle room; at most 10 in the record; 2 to 10 from the command line |
| a reply code is made | after 5 s with no answer |
| a guest waits for the host's welcome | 20 s, or 60 s once a reply code is made |
| a reply code's punch | 20 s |
| silence before a player is dropped | 15 s |
| the match's text after the start | 20 s |
| a guest's notice `waiting for the host` | after 300 ms without a bundle |
| goodbyes at the program's close | 300 ms |

## 6. Quirks

Behaviours that look wrong but are what btm does today. A rebuild reproduces them; a fix changes the code and this
section together.

- **Q1.** A `Speed` command outside 1 to 20 is skipped by the match (4.7), but the host's clock still takes it, clamped
  to 1 to 20: `Speed 0` slows the clock to speed 1 while the match's own speed doesn't change.
- **Q2.** The host's clock starts at speed 10, whatever speed the match text sets.
- **Q3.** A match text with no `ticks` line makes the last tick 0, and the host never closes a tick.
- **Q4.** The host's limit of 1000 bytes for a bundle counts the bundle's 2-byte count field; a decoder doesn't, so a
  bundle 1 or 2 bytes over the host's limit is still taken.
- **Q5.** A guest keeps the first `Verdict` it receives, of any kind.
- **Q6.** The refusal reason 5 ("another build") is defined but never sent: a guest of another build is warned, not
  refused (4.1).
- **Q7.** `btm-playtest --host --scenario FILE` doesn't check `--players`; with `--players 0` the host waits for −1
  guests.
- **Q8.** When a match starts, the players are numbered again (4.2), and the room shows a "*NAME* joined." or "*NAME*
  left." line for each player whose number changed.
- **Q9.** A machine's pause picture follows its own pause requests, not the shared pause (4.11): when two players each
  press Pause once, the match runs and both machines show the pause picture.
- **Q10.** Bits 8 to 10 of `Unit.flags` that the logic sets while nobody is viewed are lost at the next viewing (4.6).
- **Q11.** Command validation counts a player as playing when `Player.type` is not 0; the end of a match counts it when
  `Player.type` is 1 to 3 (4.7).
- **Q12.** A replay of a match that was decided before its last scenario tick, played without `--to-end`, ends with
  "the record ends" and exits 3, even when every hash matched (4.9).
- **Q13.** A replay whose record the core refuses writes no `lockstep.txt`, so a `lockstep.txt` left by an earlier run
  decides its exit status (4.9).
- **Q14.** A player who leaves from the in-game exit menu, and every guest whose host leaves, sees the failure box with
  the end reason (for example `The host ended the match; 0 datagrams refused.`), as after a lost connection (4.11).

## 7. Examples

### 7.1 The wire

**7.a A datagram and its tag** (test `a_packet_that_was_changed_cut_or_made_by_another_is_refused`). An
`Input` (type 7) on link 7, packet number 1, body the 9 bytes `some body`, under the key of 32 bytes `01`:

    62 54 01 07  07 00 00 00 00 00 00 00  01 00 00 00 00 00 00 00
    73 6f 6d 65 20 62 6f 64 79
    fa 3f 68 24 32 94 e5 4e

37 bytes: the 20-byte header, the body, and the tag, the first 8 bytes of the BLAKE3 keyed hash of the first 29 bytes
(the full hash is `fa3f68243294e54ee7b8421fde452bb011a304d55094d5ed0c07f0a7acba176d`). Under the key of 32 bytes `02` the
datagram is refused at the tag; with any one bit changed, any prefix, or one byte added it is refused. A body of 1172 bytes
is sent and one of 1173 is not; a datagram of 1201 bytes and an empty one are refused for size; byte 0 changed to `x` is
refused for magic, byte 2 changed to 9 for version, byte 3 changed to 200 for type.

**7.b Bodies byte for byte** (test `bodies_round_trip_and_no_cut_body_is_taken`). A command written
`cmd(p, n)` below is the 6 bytes `c0`, *p*, *n* as u32.

- `Bundles` with ack command 4, host tick 900, first 893 and the 8 bundles empty, empty, F, empty, F, empty, empty,
  empty, where F is (0, cmd(0, 1)), (0, cmd(0, 2)), (3, cmd(3, 1)): 78 bytes,

      04 00 00 00  84 03 00 00  7d 03 00 00  08 00
      ff ff 02 00
      03 00  00 06 c0 00 01 00 00 00  00 06 c0 00 02 00 00 00  03 06 c0 03 01 00 00 00
      ff ff 01 00
      03 00  00 06 c0 00 01 00 00 00  00 06 c0 00 02 00 00 00  03 06 c0 03 01 00 00 00
      ff ff 03 00

- `Bundles` with ack 0, host tick 900, first 1 and 900 empty bundles: 18 bytes, the run costing 4 whatever its length:
  `00 00 00 00  84 03 00 00  01 00 00 00  84 03  ff ff 84 03`.
- `Input` with ack tick 77, first 5 and the commands cmd(1, 5), cmd(1, 6) and 114 bytes `09`: 138 bytes, beginning
  `4d 00 00 00  05 00 00 00  03  06 c0 01 05 00 00 00  06 c0 01 06 00 00 00  72 09 09` ... (114 bytes `09` in all).
- `State` with tick 300, pause revision 2, paused, ack 9, first 4 and the hashes (270, 1), (300, 2^64 − 1): 42 bytes,
  `2c 01 00 00  02 00 00 00  01  09 00 00 00  04 00 00 00  02  0e 01 00 00 01 00 00 00 00 00 00 00  2c 01 00 00 ff ff ff ff ff ff ff ff`.
- `Verdict` desync at tick 60 with (0, 1), (1, 2): `01  3c 00 00 00  02  00 01 00 00 00 00 00 00 00  01 02 00 00 00 00 00 00 00`
  (24 bytes); drop of slot 2 at tick 99: `02 02 63 00 00 00`; end `the host left`: `03 0d 74 68 65 20 68 6f 73 74 20 6c 65 66 74`.
- The end reason `a`, ESC, `[2Jb`, newline decodes as `a [2Jb `; the same body with one byte `00` added is refused.
  Every one of these bodies cut short by any number of bytes is refused.

**7.c The replay window, the held-back command and the stall** (tests
`a_packet_number_is_taken_once`, `the_hosts_own_commands_are_held_back`,
`a_guest_that_cannot_keep_up_is_told_and_the_command_limit_holds`).

- Packet numbers arriving in this order on a fresh link: 5 taken, 5 refused, 7 taken, 6 taken, 6 refused, 7 refused, 4
  taken, 100 taken, 37 taken (100 − 37 = 63), 37 refused, 36 refused (64 below 100), 5 refused, 10000 taken, 100 refused.
- With first tick 1 and input delay 3, a command of the host's player given before tick 1 is closed and a guest's command
  of slot 1 taken then: bundle 1 holds only the guest's command; bundles 2 and 3 are empty; bundle 4 holds the host's.
- A guest given 400 commands with none acknowledged takes 256. A host with first tick 1 and one guest that acknowledges
  nothing closes ticks 1 to 91 and then is stalled for that guest: the first unacknowledged bundle is of tick 1, and
  1 + 90 ≤ 91. A guest last heard at time 0 is lost at time 15001, not at 15000.

### 7.2 Setup

**E1. An invite code** (test `the_known_code`). Address 127.0.0.1, port 9, secret `01 02 03 04 05`, both bits clear.

- Fields: format `01`, bits `0 0`, address 0x7F000001, port 0x0009, secret 0x0102030405. The 92 bits before the CRC, as a number: 0x47F00000100090102030405.
- CRC-8 of the 92 bits: 0xD4. V = 0x47F00000100090102030405D4.
- V in 5-bit groups: 8, 31, 24, 0, 0, 0, 0, 16, 0, 2, 8, 1, 0, 8, 1, 16, 8, 1, 14, 20.
- Code: `BTM-8ZR0-000G-0281-081G-81EM`. `btm8zr0000g0281081g81em` and `8ZR0 OOOG O28l O8lG 8lEM` decode to the same.

**E2. A refused code** (test `what_is_not_a_code`). Address 203.0.113.5, port 4711, secret `01 02 03 04 05`: V = 0x4CB0071051267010203040522 (CRC 0x22), code `BTM-9JR0-E42H-4SR1-081G-8192`. Changing any one of its 20 characters to any other of the alphabet gives `the code was mistyped somewhere` (all 620 such codes). Putting `U` at character 6 gives `the code has a character no code has: 'U'`. `BTM-25ZG-0001-XT3P-MHTP-ZXSX-SGR8-AZZP-PG0C` (32 characters) gives `this code is from another version of the program`.

**E3. `Hello` and `Welcome`** (test `a_hello_and_a_welcome_need_the_secret_and_answer_each_other`). The test uses the 10 bytes `a secret..` directly as the session key S.

- hello key = derive_key(`btm-net 1 hello`, S) = `a80f1978f41b40e339c808e7b1bbb8841bc682a0b1c3d5e30ba7c32dd3f40a9d`.
- `Hello` with nonce 16 × 0x07, slot 1, hash 32 × 0x09, build 32 × 0x04, data 32 × 0x05, key 32 × 0x06, name `Guest`: 180 bytes: `62 54 01 01`, 16 zero bytes, the body (`07`×16, `05`, `01`, `09`×32, `04`×32, `05`×32, `06`×32, `05`, `47 75 65 73 74`), tag `41e5af31dfb6ebde`.
- `Welcome` joined, host nonce 16 × 0x08, host key 32 × 0x02, link 0xFEED, slot 1, hash 32 × 0x03, length 2500, first tick 1, delay 2, interval 30: 148 bytes:
  `6254010200000000000000000000000000000000` `07070707070707070707070707070707` `00` `08080808080808080808080808080808` `0202…02` (32) `edfe000000000000` `01` `0303…03` (32) `c409` `01000000` `02000000` `1e000000`, tag `31af7a1c5c47e430`.
- Link keys for that S, nonces 7s and 8s, Z = 32 × 0x01: guest to host `5598b5cb67045d425d53838ab11d760d2d68a560c23caedd70dd8e0695fffc28`, host to guest `46fd279f966f17861745cf9accbd0661fa3c9e0e5f41c38dc6fb4860d5f6a2ca`.
- Test `a_hello_of_another_protocol_is_refused_with_its_own_nonce`: the body `07`×16 then `06` tagged with the hello key (`6254010100000000000000000000000000000000` `07…07` `06` tag `30d3215993a01c31`) is answered with the refused `Welcome` `6254010200000000000000000000000000000000` `07…07` `01` tag `97a8dfd793dea8bc` (45 bytes), which the guest reads as `the host speaks another version`.

**E4. A discovery answer** (test `an_answer_reads_back_and_is_never_longer_than_a_query`). Number 42; name `Alice`; map `Painted Desert`; 1 of 4 seats taken; the code of 192.168.1.20:50123, secret 5 × 0x07, which is `BTM-9G58-04AC-7JR7-0W3G-E1YB`. The answer is 66 bytes:
`42544d44 01 02 2a00000000000000 01 04 05 416c696365 0e 5061696e74656420446573657274 1c 42544d2d394735382d303441432d374a52372d305733472d45315942`.
The query of number 0x1122334455667788 begins `42544d44 01 01 8877665544332211` and is followed by 146 zero bytes.

**E5. Key derivation and NAT-PMP** (values from the implementation's own key functions).

- stretch of secret `01 02 03 04 05`: K₀ = `2f736846514e651b253c028096e664094634dec7510966f1cfca33e61a388331`; S = `f8c5367473f49bed675920da8c871df1adedad0169afb258b55ec957bb23cedd`; hello key `084db192d5c6654772297254d0db1afc1d628634ab13a3d59b58eb5ef1a30723`. The `Punch` under that key: `6254010d00000000000000000000000000000000` tag `8f5749d70fbb2781`.
- X25519 with private keys 32 × 0x11 (guest) and 32 × 0x22 (host): public keys `7b4e909bbe7ffe44c465a220037d608ee35897d31ef972f07f74892cb0f73f13` and `0faa684ed28867b97f4a6a2dee5df8ce974e76b7018e3f22a1c4cf2678570f20`; Z = `9e004098efc091d4ec2663b4e9f5cfd4d7064571690b4bea97ab146ab9f35056`. With that S and nonces 7s and 8s: guest to host `f39e0abb7844f05b74c22fe7a77f307e129fdb012a19b3ad2fcb47c4699f6023`, host to guest `1934a54c108b1d32c0fede2aa767efb1fe86ccdf83e2c4e5216c8516751700b2`.
- NAT-PMP (test `natpmp_messages`): the mapping of port 50123 for 7200 s is `00 01 00 00 c3 cb c3 cb 00 00 1c 20`; the reply `00 81 00 00 00 00 00 05 c3 cb c3 cc 00 00 1c 20` gives external port 50124, lifetime 7200; the address reply `00 80 00 00 00 00 00 05 cb 00 71 07` gives 203.0.113.7.
- STUN (test `the_published_response_gives_its_address`): the RFC 5769 sample IPv4 response gives 192.0.2.1:32853.

### 7.3 The match on the core

1. **A record reads back** (test `a_record_reads_back`). The text

   ```text
   btmrec 1
   slot 1
   delay 3
   hash_every 30
   scenario 6d6170204d0a
   c 5 0 03
   c 5 1 020c
   h 30 00000000000000ff
   end 60
   ```

   reads as slot 1, delay 3, hash interval 30, end 60, the scenario text `map M` and LF, before tick 5 the commands
   `Leave` of slot 0 then `Speed` 12 of slot 1, and the sync hash 255 after tick 30. `btmrec 2` as the first line is
   refused; so are `c 5 12 03` (slot 12), `c 5 0 0303` (a byte left over after `Leave`) and `what 1`. The wire form
   of an `ORDERS_CANCEL` payload naming unit slot 7 (test `the_wire_form_round_trips_and_refuses_what_is_cut`) is
   the 14 bytes `000c28010000289f320000000000`: kind byte 0, length 12, the kind 296, the ref 3317544, four zero
   bytes; each of its 13 strict prefixes is no command, and so are `09`, `00020102` (length 2) and `00c8` (length 200).

2. **A group order is held to the issuer's range** (test `group_order_is_held_to_the_players_range`). 1000 unit
   slots; slot 0 plays with the range 1 to 250, slot 1 with 251 to 500. An `ORDERS_GROUP_COMMAND` payload (112 bytes)
   with word 4 = 3385864 (the ref of unit slot 251), word 8 = 2 and byte 48 = 0b101 passes for slot 1. It fails for
   slot 0 (`the first unit is not the player's first`), as does word 4 = the ref of slot 252 or of slot 1 for slot 1.
   Setting bit 2 of byte 79 (bit 250 of the set: unit slot 501) fails it with `the unit set leaves the player's
   range`, the range having 250 units. Word 20 = 7 fails with `the target is no unit`; word 20 = 3316424 (unit slot 3,
   the other player's) passes.

3. **A match of the host's flags** (test `a_match_of_the_flags_is_made_again_for_the_people_present`). Map Painted
   Desert, 4 players, sides given `CORE`, commander death 0, 300 ticks, seeds 11, 22, 33. The sides are CORE (given),
   CORE, ARM, CORE. The full text begins

   ```text
   ticks 300
   game_type 2
   map Painted Desert
   game_seed 11
   crt_seed 22
   view_seed 33
   start_positions fixed
   commander_death 0
   ```

   and holds `player3.controller human` and `player3.side CORE`. With only lobby slots 0 and 2 taken, the text has two
   players: `player0.side CORE` then `player1.controller human`, `player1.side ARM` (lobby slot 2's side), and no
   `player2.` line. Names appended to `ticks 9` (test `a_name_in_the_match_is_safe`): `Alice` for slot 0 gives
   `player0.name Alice`; a blank name for slot 1 gives nothing; the name `a`, LF, `map Other`, the byte 0x07 for slot 2 gives
   `player2.name a map Other`; 40 `x` for slot 3 give 20; a name for slot 12 gives nothing.

### 7.4 The screens

**Example 1: joining with a code, the first time.** Bob's machine has no name kept. Alice hosts on the local network at 192.168.1.20, port 50123, secret `3a 91 0c 5e d7`; her invite code is `BTM-9G58-04AC-7JST-J465-XNS8` and Bob has it on his clipboard.

1. Bob chooses `MULTI`, then row 2 `Join a game with an invite code` and `Select`. The module calls `State(buf, 4096)`: the record has phase 0, role 0, flags 0. The code box opens.
2. Bob presses Ctrl+V. `ClipboardGet(buf, 255)` returns 28 and writes `BTM-9G58-04AC-7JST-J465-XNS8`; the input takes all 28 characters (its maximum is 40).
3. Bob presses Enter. Flag 4 is clear, so the module calls `Act(20, 0, 0, ptr, 28)`: the code is valid, the result is 1, nothing is sent. The code is kept; the code box closes and the name box opens, empty.
4. Bob types `Bob` and presses Enter: `Act(4, 0, 0, ptr, 3)` returns 1; the name is kept. The way in goes on: `Act(3, 0, 0, ptr, 28)` returns 1, and the wait box shows `Joining the game...` with `Cancel`.
5. While the hello is unanswered the record has phase 1, role 2 and slot byte 0 (the session has no slot yet). Alice's host welcomes Bob into lobby slot 1 (the lowest free seat). The next `State` returns 355 bytes:

| Bytes | Value |
| --- | --- |
| 0 to 3 | `03 02 02 01`: version 3, phase 2, role guest, slot 1 |
| 4 to 7 | the revision |
| 8 | `04`: Bob has a name; Start may not be pressed |
| 9 to 12 | `01 01 01 00`: commander death, fixed positions, mapping 1, line of sight true |
| 13 to 15 | `04 01 00`: 4 seats, 1 line |
| 16 to 19 | `03` `Bob` |
| 20, 21 | `00`, `00`: no invite code (Bob is a guest), no reply code (the host answered) |
| 22 to 36 | `0E` (14) and `Painted Desert` |
| 37, 38 | `00`, `00`: no notice, no failure |
| 39 to 273 | `EA` (234) and the internet notice |
| 274 to 284 | seat: `00 01 00 00 00`, `05` `Alice` |
| 285 to 293 | seat: `01 01 01 01 00`, `03` `Bob` |
| 294 to 299 | seat: `02 00 00 02 00`, `00` |
| 300 to 305 | seat: `03 00 01 03 00`, `00` |
| 306 to 353 | `2F` (47) and `You are in the game. The host starts the match.` |
| 354 | `00`: no found games |

6. Phase 2 with the wait box open: every layer closes, the screen is blanked, and the battle room opens. It shows `Alice` (ARM, colour 0, team `-`), `Bob (you)` (CORE, colour 1, team `-`), `Open`, `Open`; the options and `MAP` grayed; `Start` reads `Waiting`; the line `You are in the game. The host starts the match.`
7. Bob clicks his colour square. The next colour after 1 that no non-open seat has is 2 (seat 2 is open), so the module calls `Act(15, 1, 2, ptr, 0)`: slot 1 is Bob's own, so the change goes to the host as a seat request, and the result is 1. When Alice's host takes it, the record's seat 1 reads `01 01 01 02 00` and its revision changes; the room shows colour 2.

**Example 2: the host's room and the start.** Alice, with no clipboard program, hosts on the local network (row 0; `Act(1, 0, 0, ptr, 0)` returns 1; the wait box shows `Opening the game...`). When her code is known the phase becomes 2 and the room opens with these six lines:

~~~
Invite code (no clipboard: give it as shown):
BTM-9G58-04AC-7JST-J465-XNS8
People on this network see this game in their
list and can join it.
Player cannot get in? Allow btm-playtest in
this machine's firewall.
~~~

`Start` reads `Waiting` (one seat taken). Bob joins slot 1: the line `Bob joined.` is added; two seats are taken, flag 1 is set and `Start` reads `Start Game`. Alice clicks seat 2's `Open`: `Act(17, 2, 1, ptr, 0)`; seat 2 becomes `Computer` (colour 2, free, kept). Alice sets her own team and the computer's to 1 (`Act(16, 0, 1, ptr, 0)`, `Act(16, 2, 1, ptr, 0)`), Bob sets his to 1 (`Act(16, 1, 1, ptr, 0)` on his machine), and Alice clicks `Start Game`: `Act(9, 0, 0, ptr, 0)` returns 1, but the lobby refuses, and the room gets:

~~~
Everybody is on one team, so the match would be
over at once. Put a player on another team, or
on none.
~~~

She sets the computer's team to 2 (`Act(16, 2, 2, ptr, 0)`) and presses `Start Game` again: the match is fixed with slots 0 (Alice), 1 (Bob) and 2 (the computer player), the phase becomes 3 and `Start` reads `Starting`, then the match is played (phase 4).

Not covered by an example: the internet notice and reply codes, the found list, a removal, and every failure text.

## 8. Versions

Multiplayer is btm's own, so no kit version applies. The versions a peer sends, checks or writes:

| What | Version |
| --- | --- |
| protocol, in a `Hello` (4.1) | 5 |
| frame (section 5.1) | 1 |
| invite (section 5.2) | 1 |
| record (4.9) | `btmrec 1` |
| `netlobby` group (2.3) | major 1 |
| build and data digests (section 5.2) | as computed; peers compare them, they carry no number |
