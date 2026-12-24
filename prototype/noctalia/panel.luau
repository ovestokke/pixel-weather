-- Each open gets a new socket so a closing producer cannot serve the next panel.
local pending = nil
local deadline = 0

function onOpen(context)
  local motif = if context == "bryggene" or context == "tjern" then context else "fjord"
  local path = `{noctalia.getenv("XDG_RUNTIME_DIR")}/pixel-weather-{noctalia.nowMs()}.sock`
  local helper = `{noctalia.pluginDir()}/stream.py`
  if not noctalia.runAsync({ "python3", "-B", helper, path, motif }) then
    panel.render(ui.label({ text = "Kunne ikke starte Pixel Weather" }))
    return
  end
  -- Wait for bind rather than triggering the host's one-second connection retry.
  pending = path
  deadline = noctalia.nowMs() + 2500
  panel.render(ui.box({}))
  panel.setNeedsFrameTick(true)
end

function onFrameTick()
  local path = pending
  if not path then return end
  local ready = noctalia.fileExists(path)
  if not ready and noctalia.nowMs() < deadline then return end
  pending = nil
  panel.setNeedsFrameTick(false)
  if ready then
    panel.render(ui.pixelStream({ key = path, path = path, width = 512, height = 380, fit = "contain" }))
  else
    panel.render(ui.label({ text = "Ingen bildestrøm. Sjekk Python og Pillow." }))
  end
end

function onClose()
  pending = nil
  panel.setNeedsFrameTick(false)
  -- Drop the client even if the host retains the closed panel's tree.
  panel.render(ui.box({}))
end
