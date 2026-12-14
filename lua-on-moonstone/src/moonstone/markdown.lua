-- A small Markdown renderer. It covers what a site entry normally uses:
-- headings, paragraphs, lists, quotes, fenced code, links, images, emphasis
-- and inline code. Raw HTML is kept as written.

local M = {}

local function escape(text)
  return (text:gsub("&", "&amp;"):gsub("<", "&lt;"):gsub(">", "&gt;"))
end

local function inline(text)
  -- Protect code spans first so their content is not styled.
  local codes = {}
  text = text:gsub("`([^`]+)`", function(code)
    codes[#codes + 1] = "<code>" .. escape(code) .. "</code>"
    return "\0" .. #codes .. "\0"
  end)
  text = escape(text)
  text = text:gsub("!%[([^%]]*)%]%(([^%s%)]+)%)", function(alt, src)
    return '<img src="' .. src .. '" alt="' .. alt .. '">'
  end)
  text = text:gsub("%[([^%]]+)%]%(([^%s%)]+)%)", function(label, href)
    return '<a href="' .. href .. '">' .. label .. "</a>"
  end)
  text = text:gsub("%*%*([^%*]+)%*%*", "<strong>%1</strong>")
  text = text:gsub("__([^_]+)__", "<strong>%1</strong>")
  text = text:gsub("%*([^%*]+)%*", "<em>%1</em>")
  text = text:gsub("_([^_]+)_", "<em>%1</em>")
  text = text:gsub("\0(%d+)\0", function(index)
    return codes[tonumber(index)] or ""
  end)
  return text
end

local function is_blank(line) return line:match("^%s*$") ~= nil end

function M.render(source)
  local lines = {}
  for line in ((source or "") .. "\n"):gmatch("(.-)\n") do
    lines[#lines + 1] = (line:gsub("\r", ""))
  end

  local out = {}
  local index = 1
  local paragraph = {}

  local function flush_paragraph()
    if #paragraph == 0 then return end
    out[#out + 1] = "<p>" .. inline(table.concat(paragraph, " ")) .. "</p>"
    paragraph = {}
  end

  while index <= #lines do
    local line = lines[index]
    if is_blank(line) then
      flush_paragraph()
      index = index + 1
    else
      local fence = line:match("^%s*```(.*)$")
      if fence then
        flush_paragraph()
        local language = fence:match("^%s*(%S+)") or ""
        local code = {}
        index = index + 1
        while index <= #lines and not lines[index]:match("^%s*```%s*$") do
          code[#code + 1] = lines[index]
          index = index + 1
        end
        index = index + 1
        local class = language ~= "" and (' class="language-' .. language .. '"') or ""
        out[#out + 1] = "<pre><code" .. class .. ">" .. escape(table.concat(code, "\n")) .. "</code></pre>"
      else
        local heading, level = line:match("^(#+)%s+(.*)$")
        if heading then
          flush_paragraph()
          local size = #heading
          out[#out + 1] = "<h" .. size .. ">" .. inline(level) .. "</h" .. size .. ">"
          index = index + 1
        elseif line:match("^%s*%-%-%-+%s*$") or line:match("^%s*%*%*%*+%s*$") then
          flush_paragraph()
          out[#out + 1] = "<hr>"
          index = index + 1
        elseif line:match("^%s*>%s?") then
          flush_paragraph()
          local quote = {}
          while index <= #lines and lines[index]:match("^%s*>%s?") do
            quote[#quote + 1] = lines[index]:gsub("^%s*>%s?", "", 1)
            index = index + 1
          end
          out[#out + 1] = "<blockquote>" .. inline(table.concat(quote, " ")) .. "</blockquote>"
        elseif line:match("^%s*[-%*+]%s+") then
          flush_paragraph()
          local items = {}
          while index <= #lines do
            local item = lines[index]:match("^%s*[-%*+]%s+(.*)$")
            if not item then break end
            items[#items + 1] = "<li>" .. inline(item) .. "</li>"
            index = index + 1
          end
          out[#out + 1] = "<ul>" .. table.concat(items) .. "</ul>"
        elseif line:match("^%s*%d+%.%s+") then
          flush_paragraph()
          local items = {}
          while index <= #lines do
            local item = lines[index]:match("^%s*%d+%.%s+(.*)$")
            if not item then break end
            items[#items + 1] = "<li>" .. inline(item) .. "</li>"
            index = index + 1
          end
          out[#out + 1] = "<ol>" .. table.concat(items) .. "</ol>"
        else
          paragraph[#paragraph + 1] = line:match("^%s*(.-)%s*$")
          index = index + 1
        end
      end
    end
  end
  flush_paragraph()
  return table.concat(out, "\n")
end

function M.plain(html)
  return (html:gsub("<[^>]+>", " "):gsub("%s+", " "):match("^%s*(.-)%s*$"))
end

return M
