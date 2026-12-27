-- The selected units' panel is opened again after the game closed it (specs/client-lua.md, section 4.17.4). An older btm has
-- no such rule, and there the mod does nothing.
if UI.keepPanel then UI.keepPanel(true) end
