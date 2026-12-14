-- `moonstone` command line entry point.

local site = require("moonstone.site")
local scaffold = require("moonstone.scaffold")
local server = require("moonstone.server")

local M = {}
local VERSION = "0.1.0"

local HELP = [[moonstone — websites built with convention over configuration

Usage:
  moonstone init <name> [--force]
  moonstone generate page <name> [--force]
  moonstone generate collection <name> [--force]
  moonstone build [--base-url /subpath]
  moonstone serve [--port 4000] [--base-url /subpath]
  moonstone --version
  moonstone --help
]]

local function fail(message)
  io.stderr:write("error: " .. tostring(message) .. "\n")
  os.exit(1)
end

local function flags(args)
  local positional, options = {}, { force = false, port = 4000, base_url = nil }
  local index = 1
  while index <= #args do
    local value = args[index]
    if value == "--force" then
      options.force = true
    elseif value == "--port" or value == "-p" then
      index = index + 1
      options.port = tonumber(args[index]) or 4000
    elseif value == "--base-url" then
      index = index + 1
      options.base_url = args[index]
    elseif value == "--version" then
      options.version = true
    elseif value == "--help" or value == "-h" then
      options.help = true
    else
      positional[#positional + 1] = value
    end
    index = index + 1
  end
  return positional, options
end

function M.main(args)
  args = args or {}
  local positional, options = flags(args)
  local command = positional[1]
  local cwd = io.popen("pwd"):read("*l")

  if options.version or command == "version" then
    print("moonstone " .. VERSION)
    return 0
  end
  if options.help then
    print(HELP)
    return 0
  end
  if not command then
    print(HELP)
    return 1
  end

  local ok, result = pcall(function()
    if command == "init" then
      local name = positional[2]
      if not name then error("init needs a site name", 0) end
      local files = scaffold.init(cwd, name, options.force)
      print("Created site `" .. name .. "` with " .. #files .. " files:")
      for _, path in ipairs(files) do print("  " .. name .. "/" .. path) end
      print("\nNext steps:\n  cd " .. name .. "\n  moonstone serve       # http://127.0.0.1:4000\n  moonstone build       # static site in dist/")
      return 0
    elseif command == "generate" or command == "g" then
      local target, name = positional[2], positional[3]
      if not target or not name then error("use `moonstone generate page <name>` or `collection <name>`", 0) end
      if target == "page" then
        local files = scaffold.generate_page(cwd, name, options.force)
        print("Generated page `/" .. name .. "`:")
        for _, path in ipairs(files) do print("  " .. path) end
      elseif target == "collection" then
        local files = scaffold.generate_collection(cwd, name, options.force)
        print("Generated collection `" .. name .. "` (routes /" .. name .. " and /" .. name .. "/:slug):")
        for _, path in ipairs(files) do print("  " .. path) end
      else
        error("unknown generator `" .. target .. "`; use page or collection", 0)
      end
      return 0
    elseif command == "build" then
      local loaded = site.load(cwd)
      local report = loaded:build(options.base_url)
      for _, warning in ipairs(report.warnings) do io.stderr:write("warning: " .. warning .. "\n") end
      print("Built " .. report.pages .. " HTML pages into dist/ (base_url = " .. report.base_url .. ")")
      for _, path in ipairs(report.files) do print("  dist/" .. path) end
      print("\nUpload `dist/` to any static host, or push to run CI.")
      return 0
    elseif command == "serve" then
      local loaded = site.load(cwd)
      server.serve(loaded, options.port, options.base_url)
      return 0
    end
    error("unknown command `" .. command .. "`. Try `moonstone --help`.", 0)
  end)

  if not ok then fail(result) end
  return result
end

return M
