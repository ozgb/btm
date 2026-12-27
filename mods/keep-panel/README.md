# Keep Panel

A client mod (`specs/client-lua.md`, section 4.17.4) for matches with several computer players or people. When a commander
dies and the match goes on, the game closes the orders and build menu of the units you have selected. They stay selected, but
they look as if they weren't, and the menu comes back only when you click one. 3.1c does the same, so btm does too. With this
mod the menu opens again at once, on the build page it showed, and the order or building you had picked stays picked.

A menu, dialog or chat line that is open when a commander dies still closes, as without the mod. It has no settings, changes only
your own screen, and needs no one else to run it.

To play it, put it in a mod store and name the digest D that the tool prints in `--mod-store STORE --client-mod D`:

    python3 -I tools/mod_store.py STORE mods/keep-panel

After a change to the script, run the tool with `--fix` before STORE, which corrects the digest in `mod.json`.
