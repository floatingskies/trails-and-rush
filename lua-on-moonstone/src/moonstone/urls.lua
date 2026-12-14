-- base_url aware link resolution, the same rules as the other two ports.

local M = {}

local EXTERNAL = {
  "http://", "https://", "//", "mailto:", "tel:", "data:", "javascript:", "#",
}

function M.is_external(target)
  for _, prefix in ipairs(EXTERNAL) do
    if target:sub(1, #prefix) == prefix then return true end
  end
  return false
end

function M.normalize_base(base)
  base = (base or ""):match("^%s*(.-)%s*$")
  if base == "" then return "/" end
  if base:sub(1, 1) ~= "/" then base = "/" .. base end
  while #base > 1 and base:sub(-1) == "/" do base = base:sub(1, -2) end
  return base
end

function M.join_url(base, target)
  if M.is_external(target) then return target end
  base = M.normalize_base(base)
  target = (target or ""):match("^%s*(.-)%s*$")
  if target == "" then return base end

  local cut = #target + 1
  for index = 1, #target do
    local char = target:sub(index, index)
    if char == "#" or char == "?" then cut = index; break end
  end
  local path, suffix = target:sub(1, cut - 1), target:sub(cut)
  if path:sub(1, 1) ~= "/" then path = "/" .. path end

  local out = path
  if base ~= "/" then out = base .. path end
  while out:find("//", 1, true) do out = out:gsub("//", "/") end
  return out .. suffix
end

return M
