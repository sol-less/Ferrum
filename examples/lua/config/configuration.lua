local extra = ferrum.include("extra.lua")
local night = ferrum.hour() >= 18 or ferrum.hour() < 6

return {
  clock = { format = "HH:mm", seconds = false },
  theme = { mode = night and "dark" or "light", accent = extra.accent },
  dock = { "firefox", "kitty", "nautilus" },
  host = ferrum.hostname(),
}
