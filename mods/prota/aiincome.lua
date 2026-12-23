-- The computer players' income, in thousandths, by difficulty: easy, medium, hard.
local COMPUTER = 2
local rates = {[0] = Mod.setting(2), Mod.setting(3), Mod.setting(4)}

Mod.on("ResourceIncome", function(player, controller, difficulty)
  if controller == COMPUTER then return rates[difficulty] end
end)
