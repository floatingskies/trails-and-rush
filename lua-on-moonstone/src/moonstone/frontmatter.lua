-- YAML front matter for the subset a Moonstone entry uses: `key: value`
-- lines with strings, numbers, booleans and one-line arrays.

local M = {}

local function trim(text) return (text:match("^%s*(.-)%s*$")) end

local function unquote(text)
  local body = text:match('^"(.*)"$') or text:match("^'(.*)'$")
  if not body then return nil end
  if text:sub(1, 1) == '"' then
    body = body:gsub('\\"', '"'):gsub("\\n", "\n"):gsub("\\\\", "\\")
  end
  return body
end

local function split_array(inner)
  local out = {}
  for raw_item in (inner .. ","):gmatch("(.-),") do
    local item = trim(raw_item)
    if item ~= "" then out[#out + 1] = M.value(item) end
  end
  return out
end

function M.value(text)
  text = trim(text)
  if text == "" then return "" end
  local quoted = unquote(text)
  if quoted then return quoted end
  if text == "true" then return true end
  if text == "false" then return false end
  local first = text:sub(1, 1)
  if first == "[" then
    return split_array(text:match("^%[(.*)%]$") or "")
  end
  local number = tonumber(text)
  if number then return number end
  return text
end

function M.split(raw)
  local text = (raw or ""):gsub("\r\n", "\n"):gsub("^\239\187\191", "")
  local head = text:gsub("^\n+", "")
  if head:sub(1, 3) ~= "---" then return {}, text end
  local rest = head:sub(4)
  if rest:sub(1, 1) ~= "\n" then return {}, text end
  rest = rest:sub(2)

  local offset = 1
  while offset <= #rest do
    local line_end = rest:find("\n", offset, true) or (#rest + 1)
    local line = trim(rest:sub(offset, line_end - 1))
    if line == "---" or line == "..." then
      local block = rest:sub(1, offset - 1)
      local body = rest:sub(line_end + 1)
      local data = {}
      for raw_line in (block .. "\n"):gmatch("(.-)\n") do
        local clean = raw_line:gsub("\r", "")
        if not clean:match("^%s*#") and not clean:match("^%s*$") then
          local key, value = clean:match("^%s*([%w_%-]+)%s*:%s*(.-)%s*$")
          if key then data[key] = M.value(value) end
        end
      end
      return data, body
    end
    offset = line_end + 1
  end

  error("unterminated front matter: add a closing `---` line")
end

return M
