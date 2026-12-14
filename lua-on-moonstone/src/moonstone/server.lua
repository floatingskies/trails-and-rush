-- `moonstone serve`. Lua has no HTTP server in its standard library, so the
-- preview builds the site and hands `dist/` to Python's static server. The
-- build command is the one that matters: preview and deploy share it.

local urls = require("moonstone.urls")

local M = {}

local function quote(path)
  return "'" .. path:gsub("'", "'\\''") .. "'"
end

function M.available()
  local handle = io.popen("command -v python3 2>/dev/null")
  if not handle then return false end
  local result = handle:read("*a")
  handle:close()
  return result:match("%S") ~= nil
end

function M.serve(site, port, base_url)
  port = port or 4000
  local configured = urls.normalize_base(base_url or site.config.base_url)
  if configured ~= "/" then
    print("note: the preview serves the site at / so links work; run `moonstone build --base-url " ..
      configured .. "` to test the subpath.")
  end
  site:build("/")
  if not M.available() then
    print("Built dist/. Start any static server in it, for example:")
    print("  python3 -m http.server " .. port .. " --bind 127.0.0.1 --directory " .. site.root .. "/dist")
    return
  end
  print("moonstone serve — http://127.0.0.1:" .. port .. "/")
  print("base_url = /  (Ctrl+C to stop)")
  os.execute("python3 -m http.server " .. port .. " --bind 127.0.0.1 --directory " ..
    quote(site.root .. "/dist"))
end

return M
