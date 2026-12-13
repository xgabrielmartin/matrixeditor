-- :Backdrop            toggle the rain
-- :Backdrop on|off
-- :Backdrop rrggbb      rain in that colour
-- :Backdrop rainbow     Rainbow Rain
-- :Backdrop intensity N  /  :Backdrop speed N
vim.api.nvim_create_user_command("Backdrop", function(o)
  local dr = require("digital_rain")
  local a = o.fargs
  if #a == 0 then return dr.toggle() end
  if a[1] == "on" then return dr.start() end
  if a[1] == "off" then return dr.stop() end
  if a[1] == "rainbow" then
    dr.setup({ color = require("digital_rain.bgcore").RAIN_RAINBOW })
  elseif a[1] == "intensity" or a[1] == "speed" then
    dr.setup({ [a[1]] = tonumber(a[2] or "") or dr.config[a[1]] })
  elseif a[1]:match("^%x%x%x%x%x%x$") then
    dr.setup({ color = tonumber(a[1], 16) })
  else
    return vim.notify("Backdrop: on, off, rrggbb, rainbow, intensity N, speed N", vim.log.levels.WARN)
  end
  dr.start()
end, {
  nargs = "*",
  complete = function() return { "on", "off", "rainbow", "intensity", "speed" } end,
})
