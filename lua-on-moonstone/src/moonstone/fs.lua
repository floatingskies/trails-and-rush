-- Small file helpers. Lua has no directory API in its standard library, so
-- listing uses `find` on POSIX and `dir` on Windows. Reading and writing use
-- the standard `io` library on every platform.

local M = {}

function M.read(path)
  local file = io.open(path, "rb")
  if not file then return nil end
  local text = file:read("*a")
  file:close()
  return text
end

function M.write(path, text)
  local directory = path:match("^(.*)[/\\][^/\\]+$")
  if directory then M.mkdir(directory) end
  local file = io.open(path, "wb")
  if not file then return false, "cannot write `" .. path .. "`" end
  file:write(text)
  file:close()
  return true
end

function M.mkdir(path)
  if path == "" or path == "." then return true end
  if M.is_dir(path) then return true end
  local separator = package.config:sub(1, 1)
  if separator == "\\" then
    os.execute('mkdir "' .. path:gsub("/", "\\") .. '" >nul 2>nul')
  else
    os.execute('mkdir -p "' .. path .. '"')
  end
  return true
end

function M.exists(path)
  local file = io.open(path, "rb")
  if file then file:close(); return true end
  return false
end

function M.is_dir(path)
  local base = package.config:sub(1, 1) == "\\"
  local command = base and ('if exist "' .. path:gsub("/", "\\") .. '\\*" (echo 1)')
    or ('test -d "' .. path .. '" && echo 1')
  local handle = io.popen(command)
  if not handle then return false end
  local result = handle:read("*a")
  handle:close()
  return result:match("1") ~= nil
end

function M.list_files(path)
  if not M.is_dir(path) then return {} end
  local base = package.config:sub(1, 1) == "\\"
  local command = base
    and ('dir /b /s /a-d "' .. path:gsub("/", "\\") .. '" 2>nul')
    or ('find "' .. path .. '" -type f 2>/dev/null')
  local handle = io.popen(command)
  if not handle then return {} end
  local out = {}
  for raw_line in handle:lines() do
    local line = raw_line:gsub("\r$", "")
    if line ~= "" then out[#out + 1] = line end
  end
  handle:close()
  table.sort(out)
  return out
end

function M.basename(path)
  return (path:gsub("\\", "/"):match("([^/]+)$")) or path
end

function M.remove_tree(path)
  local base = package.config:sub(1, 1) == "\\"
  if base then
    os.execute('rmdir /s /q "' .. path:gsub("/", "\\") .. '" >nul 2>nul')
  else
    os.execute('rm -rf "' .. path .. '"')
  end
end

function M.relative(root, path)
  local prefix = root:gsub("/$", "") .. "/"
  if path:sub(1, #prefix) == prefix then return path:sub(#prefix + 1) end
  return path
end

return M
