-- A small TOML reader for the TOML that a Moonstone site needs:
-- strings, numbers, booleans, arrays, [tables] and [[array tables]].
-- It is not a complete TOML 1.0 parser, and it says so in the README.

local M = {}

local function new_table() return {} end

local function split_key(key)
  local parts = {}
  for part in key:gmatch("[^%s%.]+") do
    local name = part:match('^"(.*)"$') or part:match("^'(.*)'$") or part
    parts[#parts + 1] = name
  end
  return parts
end

local function assign(root, key, value)
  local parts = split_key(key)
  if #parts == 0 then return end
  local node = root
  for index = 1, #parts - 1 do
    local name = parts[index]
    if type(node[name]) ~= "table" then node[name] = new_table() end
    node = node[name]
  end
  node[parts[#parts]] = value
end

local function unescape(text)
  local out = {}
  local index = 1
  while index <= #text do
    local char = text:sub(index, index)
    if char == "\\" and index < #text then
      local next_char = text:sub(index + 1, index + 1)
      local map = {
        n = "\n", t = "\t", r = "\r", ["\\"] = "\\", ['"'] = '"',
        b = "\b", f = "\f",
      }
      if map[next_char] then
        out[#out + 1] = map[next_char]
        index = index + 2
      elseif next_char == "u" then
        local hex = text:sub(index + 2, index + 5)
        if #hex == 4 and hex:match("^%x+$") then
          local code = tonumber(hex, 16)
          out[#out + 1] = (code < 128) and string.char(code) or "?"
          index = index + 6
        else
          out[#out + 1] = char
          index = index + 1
        end
      else
        out[#out + 1] = next_char
        index = index + 2
      end
    else
      out[#out + 1] = char
      index = index + 1
    end
  end
  return table.concat(out)
end

-- Split `a, b, "c, d"` at the commas that are outside quotes and brackets.
local function split_items(text)
  local items = {}
  local depth = 0
  local quote = nil
  local start = 1
  local index = 1
  while index <= #text do
    local char = text:sub(index, index)
    if quote then
      if char == "\\" then
        index = index + 1
      elseif char == quote then
        quote = nil
      end
    elseif char == '"' or char == "'" then
      quote = char
    elseif char == "[" or char == "{" then
      depth = depth + 1
    elseif char == "]" or char == "}" then
      depth = depth - 1
    elseif char == "," and depth == 0 then
      items[#items + 1] = text:sub(start, index - 1)
      start = index + 1
    end
    index = index + 1
  end
  items[#items + 1] = text:sub(start)
  return items
end

local function parse_value(text)
  text = text:match("^%s*(.-)%s*$")
  if text == "" then return "" end
  local first = text:sub(1, 1)
  if first == '"' then
    local body = text:match('^"(.*)"%s*$')
    if body then return unescape(body) end
    return unescape(text:sub(2))
  elseif first == "'" then
    local body = text:match("^'(.*)'%s*$")
    return body or text:sub(2)
  elseif text == "true" then return true
  elseif text == "false" then return false
  elseif first == "[" then
    local inner = text:match("^%[(.*)%]%s*$") or text
    local out = {}
    for _, item in ipairs(split_items(inner)) do
      if item:match("%S") then out[#out + 1] = parse_value(item) end
    end
    return out
  elseif first == "{" then
    local inner = text:match("^%{(.*)%}%s*$") or ""
    local out = {}
    for _, item in ipairs(split_items(inner)) do
      local key, value = item:match("^%s*([^=]+)%s*=%s*(.-)%s*$")
      if key then assign(out, key, parse_value(value)) end
    end
    return out
  end
  local number = tonumber(text)
  if number ~= nil then return number end
  return text
end

local function strip_comment(line)
  local quote = nil
  local index = 1
  while index <= #line do
    local char = line:sub(index, index)
    if quote then
      if char == "\\" then index = index + 1
      elseif char == quote then quote = nil end
    elseif char == '"' or char == "'" then
      quote = char
    elseif char == "#" then
      return line:sub(1, index - 1)
    end
    index = index + 1
  end
  return line
end

function M.parse(text)
  local root = new_table()
  local current = root
  text = (text or ""):gsub("\r\n", "\n"):gsub("^\239\187\191", "")
  local lines = {}
  for line in (text .. "\n"):gmatch("(.-)\n") do lines[#lines + 1] = line end

  local index = 1
  while index <= #lines do
    local line = strip_comment(lines[index]):match("^%s*(.-)%s*$")
    if line == "" then
      index = index + 1
    elseif line:match("^%[%[.+%]%]$") then
      local name = line:match("^%[%[(.-)%]%]$")
      local parts = split_key(name)
      local node = root
      for part_index = 1, #parts - 1 do
        if type(node[parts[part_index]]) ~= "table" then node[parts[part_index]] = new_table() end
        node = node[parts[part_index]]
      end
      local last = parts[#parts]
      if type(node[last]) ~= "table" then node[last] = new_table() end
      local entry = new_table()
      table.insert(node[last], entry)
      current = entry
      index = index + 1
    elseif line:match("^%[.+%]$") then
      local name = line:match("^%[(.-)%]$")
      local parts = split_key(name)
      local node = root
      for part_index = 1, #parts - 1 do
        if type(node[parts[part_index]]) ~= "table" then node[parts[part_index]] = new_table() end
        node = node[parts[part_index]]
      end
      local last = parts[#parts]
      if type(node[last]) ~= "table" then node[last] = new_table() end
      current = node[last]
      index = index + 1
    else
      local key, value = line:match("^([^=]+)=(.*)$")
      if key then
        -- Join a value that continues on the next lines (an array).
        local buffer = value
        local opened = select(2, buffer:gsub("%[", "")) - select(2, buffer:gsub("%]", ""))
        local quotes = 0
        for _ in buffer:gmatch('"') do quotes = quotes + 1 end
        while (opened > 0 or quotes % 2 == 1) and index < #lines do
          index = index + 1
          local next_line = strip_comment(lines[index]):match("^%s*(.-)%s*$")
          buffer = buffer .. " " .. next_line
          opened = select(2, buffer:gsub("%[", "")) - select(2, buffer:gsub("%]", ""))
          quotes = 0
          for _ in buffer:gmatch('"') do quotes = quotes + 1 end
        end
        assign(current, key:match("^%s*(.-)%s*$"), parse_value(buffer))
      end
      index = index + 1
    end
  end

  return root
end

function M.parse_file(path)
  local file, error_message = io.open(path, "rb")
  if not file then return nil, error_message end
  local text = file:read("*a")
  file:close()
  local ok, result = pcall(M.parse, text)
  if not ok then return nil, result end
  return result
end

return M
