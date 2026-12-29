-- The battle is shown at more pictures a second than the game's 30 (specs/client-lua.md, section 4.20). An older btm has no such call,
-- and there the mod does nothing.
if UI.frameRate then UI.frameRate(60) end
