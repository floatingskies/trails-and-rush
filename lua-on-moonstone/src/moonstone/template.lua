-- A small Jinja-style template engine: {{ value }}, {% if %}, {% for %},
-- {% block %}, {% extends %} and {% include %}. It supports the filters the
-- scaffold uses (`safe`, `default`) and the three globals `url`, `link_to`
-- and `t`. Unknown syntax is reported with the template name.

local M = {}
M.__index = M

local ESCAPES = { ["&"] = "&amp;", ["<"] = "&lt;", [">"] = "&gt;", ['"'] = "&quot;", ["'"] = "&#39;" }

local function escape(text)
  return (tostring(text):gsub("[&<>\"']", ESCAPES))
end

local function trim(text) return (text:match("^%s*(.-)%s*$")) end

-- ---------------------------------------------------------------- lexer

local function lex(source)
  local tokens = {}
  local position = 1
  local length = #source
  while position <= length do
    local var_at = source:find("{{", position, true)
    local tag_at = source:find("{%", position, true)
    local start, kind
    if var_at and (not tag_at or var_at <= tag_at) then
      start, kind = var_at, "var"
    elseif tag_at then
      start, kind = tag_at, "tag"
    else
      tokens[#tokens + 1] = { type = "text", value = source:sub(position) }
      break
    end
    if start > position then
      tokens[#tokens + 1] = { type = "text", value = source:sub(position, start - 1) }
    end
    local close = kind == "var" and "}}" or "%}"
    local finish = source:find(close, start + 2, true)
    if not finish then
      tokens[#tokens + 1] = { type = "text", value = source:sub(start) }
      break
    end
    local code = source:sub(start + 2, finish - 1)
    local left_trim, right_trim = false, false
    if code:sub(1, 1) == "-" then left_trim = true; code = code:sub(2) end
    if code:sub(-1) == "-" then right_trim = true; code = code:sub(1, -2) end
    if left_trim then
      local previous = tokens[#tokens]
      if previous and previous.type == "text" then
        previous.value = previous.value:gsub("%s+$", "")
      end
    end
    tokens[#tokens + 1] = { type = kind, code = trim(code) }
    if right_trim and finish + 2 <= length then
      local rest = source:sub(finish + 2)
      position = finish + 2 + (#rest - #rest:gsub("^%s+", ""))
    else
      position = finish + 2
    end
  end
  return tokens
end

-- ---------------------------------------------------------------- parser

local function parse(tokens)
  local position = 1
  local extends = nil
  local blocks = {}

  local parse_nodes

  local function parse_tag_body(stop_names)
    local nodes = {}
    while position <= #tokens do
      local token = tokens[position]
      if token.type == "tag" then
        local name, rest = token.code:match("^(%S+)%s*(.*)$")
        if stop_names and stop_names[name] then
          position = position + 1
          return nodes, name, rest
        end
        position = position + 1
        if name == "extends" then
          extends = rest:match('"(.-)"') or rest:match("'(.-)'") or rest
        elseif name == "block" then
          local block_name = rest:match("^(%S+)")
          local body, stop = parse_nodes({ endblock = true })
          if stop ~= "endblock" then error("block `" .. tostring(block_name) .. "` has no end", 0) end
          nodes[#nodes + 1] = { type = "block", name = block_name, body = body }
          blocks[block_name] = body
        elseif name == "include" then
          local target = rest:match('"(.-)"') or rest:match("'(.-)'") or rest
          nodes[#nodes + 1] = { type = "include", name = target }
        elseif name == "for" then
          local variables, expression = rest:match("^(.-)%s+in%s+(.*)$")
          if not variables or not expression then error("for needs `for x in list`", 0) end
          local body, stop, stop_rest = parse_nodes({ ["else"] = true, endfor = true })
          local else_body = nil
          if stop == "else" then
            else_body, stop = parse_nodes({ endfor = true })
          end
          if stop ~= "endfor" then error("for has no endfor", 0) end
          nodes[#nodes + 1] = {
            type = "for", names = trim(variables), expression = trim(expression),
            body = body, else_body = else_body, stop_rest = stop_rest,
          }
        elseif name == "if" then
          local branches = {}
          local condition = rest
          local body, stop, stop_rest = parse_nodes({ ["elif"] = true, ["else"] = true, endif = true })
          branches[#branches + 1] = { condition = condition, body = body }
          while stop == "elif" do
            condition = stop_rest
            body, stop, stop_rest = parse_nodes({ ["elif"] = true, ["else"] = true, endif = true })
            branches[#branches + 1] = { condition = condition, body = body }
          end
          local else_body = nil
          if stop == "else" then
            else_body, stop = parse_nodes({ endif = true })
          end
          if stop ~= "endif" then error("if has no endif", 0) end
          nodes[#nodes + 1] = { type = "if", branches = branches, else_body = else_body }
        elseif name == "set" then
          local variable, value = rest:match("^(%S+)%s*=%s*(.*)$")
          nodes[#nodes + 1] = { type = "set", name = variable, expression = value }
        elseif name == "raw" then
          local body, stop = parse_nodes({ endraw = true })
          if stop ~= "endraw" then error("raw has no endraw", 0) end
          for _, node in ipairs(body) do nodes[#nodes + 1] = node end
        end
      else
        nodes[#nodes + 1] = token
        position = position + 1
      end
    end
    return nodes, nil
  end

  parse_nodes = parse_tag_body

  local nodes = parse_nodes(nil)
  return { nodes = nodes, extends = extends, blocks = blocks }
end

-- ---------------------------------------------------------------- expressions

local function tokenize_expression(text)
  local tokens = {}
  local position = 1
  local length = #text
  while position <= length do
    local char = text:sub(position, position)
    if char:match("%s") then
      position = position + 1
    elseif char == '"' or char == "'" then
      local quote = char
      local index = position + 1
      local buffer = {}
      while index <= length do
        local current = text:sub(index, index)
        if current == "\\" and index < length then
          local next_char = text:sub(index + 1, index + 1)
          buffer[#buffer + 1] = (next_char == "n") and "\n" or next_char
          index = index + 2
        elseif current == quote then
          break
        else
          buffer[#buffer + 1] = current
          index = index + 1
        end
      end
      tokens[#tokens + 1] = { type = "string", value = table.concat(buffer) }
      position = index + 1
    elseif char:match("%d") then
      local number = text:match("^%d+%.?%d*", position)
      tokens[#tokens + 1] = { type = "number", value = tonumber(number) }
      position = position + #number
    elseif char:match("[%a_]") then
      local name = text:match("^[%w_]+", position)
      tokens[#tokens + 1] = { type = "name", value = name }
      position = position + #name
    else
      local two = text:sub(position, position + 1)
      if two == "==" or two == "~=" or two == "!=" or two == ">=" or two == "<=" then
        tokens[#tokens + 1] = { type = "op", value = two }
        position = position + 2
      elseif two == "or" or two == "and" then
        tokens[#tokens + 1] = { type = "name", value = two }
        position = position + 2
      else
        tokens[#tokens + 1] = { type = "op", value = char }
        position = position + 1
      end
    end
  end
  return tokens
end

local function truthy(value)
  if value == nil or value == false or value == "" then return false end
  if type(value) == "table" and value.__empty then return false end
  return true
end

local function lookup(scope, name)
  local value = scope[name]
  if value == nil and scope._globals then return scope._globals[name] end
  return value
end

local function child_scope(parent)
  return setmetatable({}, { __index = parent })
end

local function evaluate(text, scope)
  local tokens = tokenize_expression(text)
  local position = 1

  local function peek() return tokens[position] end
  local function take() local token = tokens[position]; position = position + 1; return token end
  local function accept(value)
    local token = peek()
    if token and ((token.type == "op" or token.type == "name") and token.value == value) then
      position = position + 1
      return true
    end
    return false
  end

  local parse_or, parse_and, parse_not, parse_compare, parse_primary

  parse_or = function()
    local value = parse_and()
    while accept("or") do
      local right = parse_and()
      value = truthy(value) and value or right
    end
    return value
  end

  parse_and = function()
    local value = parse_not()
    while accept("and") do
      local right = parse_not()
      value = truthy(value) and right or value
    end
    return value
  end

  parse_not = function()
    if accept("not") then return not truthy(parse_not()) end
    return parse_compare()
  end

  parse_compare = function()
    local value = parse_primary()
    local token = peek()
    if token and token.type == "op" and (token.value == "==" or token.value == "~=" or token.value == "!="
      or token.value == ">" or token.value == "<" or token.value == ">=" or token.value == "<=") then
      local operator = take().value
      local right = parse_primary()
      if operator == "==" then return value == right end
      if operator == "~=" or operator == "!=" then return value ~= right end
      if operator == ">" then return (tonumber(value) or 0) > (tonumber(right) or 0) end
      if operator == "<" then return (tonumber(value) or 0) < (tonumber(right) or 0) end
      if operator == ">=" then return (tonumber(value) or 0) >= (tonumber(right) or 0) end
      if operator == "<=" then return (tonumber(value) or 0) <= (tonumber(right) or 0) end
    end
    return value
  end

  parse_primary = function()
    local token = peek()
    if not token then return nil end
    if token.type == "string" or token.type == "number" then
      take()
      return token.value
    end
    if token.type == "op" and token.value == "(" then
      take()
      local value = parse_or()
      accept(")")
      return value
    end
    if token.type == "op" and token.value == "-" then
      take()
      return -(tonumber(parse_primary()) or 0)
    end
    if token.type == "name" then
      take()
      local name = token.value
      if name == "true" then return true end
      if name == "false" then return false end
      if name == "nil" or name == "none" then return nil end
      -- A function call: url('/x'), link_to('A', '/b').
      if peek() and peek().type == "op" and peek().value == "(" then
        take()
        local args = {}
        if not (peek() and peek().type == "op" and peek().value == ")") then
          repeat
            args[#args + 1] = parse_or()
          until not accept(",")
        end
        accept(")")
        local fn = lookup(scope, name)
        if type(fn) == "function" then return fn(table.unpack(args)) end
        return nil
      end
      local value = lookup(scope, name)
      while peek() and peek().type == "op" and peek().value == "." do
        take()
        local field = take()
        if type(value) == "table" and field then value = value[field.value] else value = nil end
      end
      return value
    end
    take()
    return nil
  end

  return parse_or()
end

local function apply_filters(text, scope)
  -- Split only at a pipe that is not inside a string.
  local pieces = {}
  local current = {}
  local quote = nil
  for index = 1, #text do
    local char = text:sub(index, index)
    if quote then
      current[#current + 1] = char
      if char == quote then quote = nil end
    elseif char == '"' or char == "'" then
      quote = char
      current[#current + 1] = char
    elseif char == "|" then
      pieces[#pieces + 1] = table.concat(current)
      current = {}
    else
      current[#current + 1] = char
    end
  end
  pieces[#pieces + 1] = table.concat(current)

  local value = evaluate(trim(pieces[1]), scope)
  for index = 2, #pieces do
    local filter = trim(pieces[index])
    local name, argument = filter:match("^(%S+)%s*%((.-)%)$")
    name = name or filter
    if name == "safe" then
      value = { __safe = true, __html = tostring(value == nil and "" or value) }
    elseif name == "default" and (value == nil or value == "") then
      value = evaluate(argument or "", scope) or ""
    elseif name == "upper" then
      value = tostring(value or ""):upper()
    elseif name == "lower" then
      value = tostring(value or ""):lower()
    elseif name == "trim" then
      value = trim(tostring(value or ""))
    end
  end
  return value
end

local function to_html(value)
  if type(value) == "table" and value.__safe then return value.__html end
  if value == nil or value == false then return "" end
  if value == true then return "true" end
  return escape(value)
end

-- ---------------------------------------------------------------- renderer

function M.new(options)
  options = options or {}
  return setmetatable({
    root = options.root,
    globals = options.globals or {},
    cache = {},
  }, M)
end

function M:load(name)
  if self.cache[name] then return self.cache[name] end
  local path = self.root .. "/" .. name
  local file = io.open(path, "rb")
  if not file then return nil, "view `" .. name .. "` not found" end
  local source = file:read("*a")
  file:close()
  local ok, parsed = pcall(parse, lex(source))
  if not ok then
    error("cannot render `" .. name .. "`: " .. tostring(parsed), 0)
  end
  parsed.name = name
  self.cache[name] = parsed
  return parsed
end

function M:has_template(name)
  local ok, template = pcall(function() return self:load(name) end)
  if not ok then error(template, 0) end
  return template ~= nil
end

local function render_nodes(nodes, scope, engine, overrides)
  local out = {}
  for _, node in ipairs(nodes) do
    if node.type == "text" then
      out[#out + 1] = node.value
    elseif node.type == "var" then
      out[#out + 1] = to_html(apply_filters(node.code, scope))
    elseif node.type == "include" then
      local included, error_message = engine:load(node.name)
      if not included then error(error_message, 0) end
      out[#out + 1] = render_nodes(included.nodes, scope, engine, overrides)
    elseif node.type == "block" then
      local body = overrides[node.name] or node.body
      out[#out + 1] = render_nodes(body, scope, engine, overrides)
    elseif node.type == "if" then
      local chosen = nil
      for _, branch in ipairs(node.branches) do
        if truthy(evaluate(branch.condition, scope)) then chosen = branch.body; break end
      end
      if chosen then
        out[#out + 1] = render_nodes(chosen, scope, engine, overrides)
      elseif node.else_body then
        out[#out + 1] = render_nodes(node.else_body, scope, engine, overrides)
      end
    elseif node.type == "for" then
      local list = evaluate(node.expression, scope)
      local body = node.body
      if type(list) ~= "table" or #list == 0 then
        if node.else_body then out[#out + 1] = render_nodes(node.else_body, scope, engine, overrides) end
      else
        for index, item in ipairs(list) do
          local child = child_scope(scope)
          if node.names:find(",", 1, true) then
            local names = {}
            for name in node.names:gmatch("[^,%s]+") do names[#names + 1] = name end
            if type(item) == "table" then
              for name_index, name in ipairs(names) do child[name] = item[name_index] end
            end
          else
            child[node.names] = item
          end
          child.loop = {
            index = index, index0 = index - 1, first = index == 1,
            last = index == #list, length = #list,
          }
          out[#out + 1] = render_nodes(body, child, engine, overrides)
        end
      end
    elseif node.type == "set" then
      scope[node.name] = evaluate(node.expression, scope)
    end
  end
  return table.concat(out)
end

function M:render(name, context)
  local template, error_message = self:load(name)
  if not template then error(error_message, 0) end

  local ok, html = pcall(function()
    local chain = {}
    local current = template
    local seen = {}
    while current do
      if seen[current.name] then error("template inheritance loops at `" .. current.name .. "`", 0) end
      seen[current.name] = true
      table.insert(chain, 1, current)
      if current.extends then
        local parent, parent_error = self:load(current.extends)
        if not parent then error(parent_error, 0) end
        current = parent
      else
        current = nil
      end
    end

    local overrides = {}
    for _, layer in ipairs(chain) do
      for block_name, body in pairs(layer.blocks) do overrides[block_name] = body end
    end

    local scope = setmetatable({}, {
      __index = function(_, key)
        return context[key] ~= nil and context[key] or self.globals[key]
      end,
    })
    scope._globals = self.globals

    local root_template = chain[1]
    return render_nodes(root_template.nodes, scope, self, overrides)
  end)
  if not ok then
    local message = tostring(html)
    if not message:find("^cannot render `") then
      message = "cannot render `" .. name .. "`: " .. message
    end
    error(message, 0)
  end
  return html
end

M.escape = escape
M.truthy = truthy

return M
