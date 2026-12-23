-- Armed units pick targets and fire while they build, assist, repair, reclaim or capture.
if Mod.setting(1) == 1 then
  Mod.on("WeaponSlotsForOrder", function() return false end)
end
