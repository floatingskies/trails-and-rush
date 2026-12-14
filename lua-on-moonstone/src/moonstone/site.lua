-- Load a Moonstone site, render its routes and export `dist/`.
-- The rules match Rust on Rush and Python on Trails: routes and controllers
-- in TOML, entries in Markdown, templates in Jinja-like HTML.

local toml = require("moonstone.toml")
local frontmatter = require("moonstone.frontmatter")
local markdown = require("moonstone.markdown")
local template = require("moonstone.template")
local urls = require("moonstone.urls")
local fs = require("moonstone.fs")

local M = {}
M.__index = M

local LANGUAGES = {
  en = "English", pt = "Português", es = "Español", ja = "日本語",
  zh = "中文", de = "Deutsch", fr = "Français", it = "Italiano",
}

local function trim(text) return (tostring(text or ""):match("^%s*(.-)%s*$")) end

local function titleize(slug)
  local parts = {}
  for part in tostring(slug):gsub("[-_]", " "):gmatch("%S+") do
    parts[#parts + 1] = part:sub(1, 1):upper() .. part:sub(2)
  end
  return table.concat(parts, " ")
end

local function split_key_path(path)
  local parts = {}
  for part in path:gmatch("[^%.]+") do parts[#parts + 1] = part end
  return parts
end

local function set_path(root, path, value)
  local parts = split_key_path(path)
  local node = root
  for index = 1, #parts - 1 do
    if type(node[parts[index]]) ~= "table" then node[parts[index]] = {} end
    node = node[parts[index]]
  end
  node[parts[#parts]] = value
end

local function flatten(prefix, value, out)
  if type(value) == "table" then
    for key, child in pairs(value) do
      flatten(prefix == "" and key or (prefix .. "." .. key), child, out)
    end
  else
    out[prefix] = tostring(value)
  end
end

local function item_text(item, key)
  local value = item.data[key]
  if value == nil then return nil end
  if value == true then return "true" end
  if value == false then return "false" end
  return tostring(value)
end

local function item_tags(item)
  local value = item.data.tags
  if value == nil then return {} end
  if type(value) == "table" then
    local out = {}
    for _, part in ipairs(value) do
      local text = trim(part)
      if text ~= "" then out[#out + 1] = text end
    end
    return out
  end
  local out = {}
  for part in tostring(value):gmatch("[^,]+") do
    local text = trim(part)
    if text ~= "" then out[#out + 1] = text end
  end
  return out
end

local function summary_of(item)
  local explicit = item_text(item, "summary")
  if explicit and explicit ~= "" then return explicit end
  local plain = markdown.plain(item.html)
  if #plain <= 160 then return plain end
  return trim(plain:sub(1, 160)) .. "…"
end

local function read_toml(path, label)
  local raw, error_message = toml.parse_file(path)
  if not raw then error(label .. ": " .. tostring(error_message or "cannot read"), 0) end
  return raw
end

-- Latin letters folded to ASCII, the same table as the other ports, so the
-- tag urls are the same everywhere.
local FOLD = {
  ["à"] = "a", ["á"] = "a", ["â"] = "a", ["ã"] = "a", ["ä"] = "a", ["å"] = "a",
  ["ā"] = "a", ["ă"] = "a", ["ą"] = "a", ["æ"] = "ae", ["ç"] = "c", ["ć"] = "c",
  ["č"] = "c", ["ď"] = "d", ["đ"] = "d", ["è"] = "e", ["é"] = "e", ["ê"] = "e",
  ["ë"] = "e", ["ē"] = "e", ["ĕ"] = "e", ["ė"] = "e", ["ę"] = "e", ["ě"] = "e",
  ["ğ"] = "g", ["ĝ"] = "g", ["ì"] = "i", ["í"] = "i", ["î"] = "i", ["ï"] = "i",
  ["ī"] = "i", ["į"] = "i", ["ł"] = "l", ["ñ"] = "n", ["ń"] = "n", ["ň"] = "n",
  ["ò"] = "o", ["ó"] = "o", ["ô"] = "o", ["õ"] = "o", ["ö"] = "o", ["ø"] = "o",
  ["ō"] = "o", ["ő"] = "o", ["œ"] = "oe", ["ř"] = "r", ["ś"] = "s", ["š"] = "s",
  ["ß"] = "ss", ["ť"] = "t", ["ù"] = "u", ["ú"] = "u", ["û"] = "u", ["ü"] = "u",
  ["ū"] = "u", ["ů"] = "u", ["ű"] = "u", ["ý"] = "y", ["ÿ"] = "y", ["ź"] = "z",
  ["ž"] = "z", ["ż"] = "z",
}

local function ascii_fold(text)
  local out = {}
  for _, code in utf8.codes(text:lower()) do
    local char = utf8.char(code)
    out[#out + 1] = FOLD[char] or char
  end
  return table.concat(out)
end

local function tag_slug(name)
  local out = {}
  for _, code in utf8.codes(ascii_fold(name)) do
    local char = utf8.char(code)
    if char:match("^[a-z0-9]$") then
      out[#out + 1] = char
    elseif #out > 0 and out[#out] ~= "-" then
      out[#out + 1] = "-"
    end
  end
  return (table.concat(out):gsub("^%-+", ""):gsub("%-+$", "")):gsub("^$", "tag")
end

local function split_entry_language(slug, languages)
  local head, tail = slug:match("^(.*)%.([^%.]+)$")
  if head and tail then
    for _, code in ipairs(languages) do
      if code == tail then return head, tail end
    end
  end
  return slug, ""
end

local function route_params(path)
  local out = {}
  for segment in path:gmatch("[^/]+") do
    if segment:sub(1, 1) == ":" then out[#out + 1] = segment:sub(2) end
  end
  return out
end

local function item_field(item, name)
  if name == "slug" then return item.slug end
  return item_text(item, name)
end

local function bind_path(route, item)
  local path = route
  for _, param in ipairs(route_params(route)) do
    local value = item_field(item, param)
    if not value then return nil, param end
    path = path:gsub(":" .. param, value)
  end
  return path, nil
end

local function output_path(route_path)
  local path = route_path:gsub("[#?].*$", ""):gsub("^/+", ""):gsub("/+$", "")
  if path == "" then return "index.html" end
  for part in path:gmatch("[^/]+") do
    if part == "." or part == ".." then error("invalid route path `" .. route_path .. "`", 0) end
  end
  return path .. "/index.html"
end

local function normalize_request(path)
  path = path:gsub("[#?].*$", "")
  if path:sub(1, 1) ~= "/" then path = "/" .. path end
  while #path > 1 and path:sub(-1) == "/" do path = path:sub(1, -2) end
  return path
end

local function match_pattern(pattern, path)
  local pattern_segments = {}
  for segment in pattern:gsub("^/", ""):gsub("/$", ""):gmatch("[^/]*") do
    if segment ~= "" then pattern_segments[#pattern_segments + 1] = segment end
  end
  local path_segments = {}
  for segment in path:gsub("^/", ""):gsub("/$", ""):gmatch("[^/]*") do
    if segment ~= "" then path_segments[#path_segments + 1] = segment end
  end
  if #pattern_segments ~= #path_segments then return nil end
  local captures = {}
  for index, segment in ipairs(pattern_segments) do
    if segment:sub(1, 1) == ":" then
      captures[#captures + 1] = { segment:sub(2), path_segments[index] }
    elseif segment ~= path_segments[index] then
      return nil
    end
  end
  return captures
end

local function feed_timestamp(date)
  if not date or date == "" then return "1970-01-01T00:00:00Z" end
  date = trim(date)
  if #date == 10 then return date .. "T00:00:00Z" end
  if date:find("T", 1, true) then
    if date:sub(-1) ~= "Z" then return date .. "Z" end
    return date
  end
  return "1970-01-01T00:00:00Z"
end

-- ---------------------------------------------------------------- site

function M.load(root)
  local self = setmetatable({
    root = root, controllers = {}, models = {}, routes = {},
  }, M)
  local routes_path = root .. "/config/routes.toml"
  local raw = toml.parse_file(routes_path)
  if not raw then
    error("no `config/routes.toml` in " .. root .. " — run `moonstone init <name>` first", 0)
  end
  self.config = {
    base_url = raw.base_url or "/",
    title = raw.title or "My Site",
    description = raw.description or "",
    lang = raw.lang or "en",
    url = raw.url or "",
    languages = raw.languages or {},
    default_language = raw.default_language or "en",
    content_language = raw.content_language or "en",
  }
  for _, route in ipairs(raw.routes or {}) do
    self.routes[#self.routes + 1] = {
      path = route.path, controller = route.controller, title = route.title,
      description = route.description, nav = route.nav == true,
    }
  end

  local controller_dir = root .. "/app/controllers"
  for _, path in ipairs(fs.list_files(controller_dir)) do
    if path:match("%.toml$") then
      local data = read_toml(path, "app/controllers/" .. fs.basename(path))
      if not data.template then error("app/controllers/" .. fs.basename(path) .. ": missing `template`", 0) end
      local name = fs.basename(path):gsub("%.toml$", "")
      self.controllers[name] = {
        template = data.template, collection = data.collection, content = data.content,
        dynamic_only = data.dynamic_only == true,
      }
    end
  end

  local model_dir = root .. "/app/models"
  for _, path in ipairs(fs.list_files(model_dir)) do
    if path:match("%.toml$") then
      local data = read_toml(path, "app/models/" .. fs.basename(path))
      local name = fs.basename(path):gsub("%.toml$", "")
      self.models[name] = {
        source = data.source, route = data.route, sort_by = data.sort_by or "date",
        order = data.order or "desc", title = data.title,
        per_page = tonumber(data.per_page), tags = data.tags, feed = data.feed == true,
      }
    end
  end
  return self
end

function M:language_list()
  local out, seen = {}, {}
  local function add(code)
    if code and code ~= "" and not seen[code] then
      seen[code] = true
      out[#out + 1] = code
    end
  end
  add(self.config.default_language)
  for _, code in ipairs(self.config.languages) do add(code) end
  return out
end

function M:prefix(lang)
  if lang == self.config.default_language then return "" end
  return "/" .. lang
end

function M:source_dir(name, model)
  return model.source or ("content/" .. name)
end

function M:url_route(name, model)
  return model.route or ("/" .. name .. "/:slug")
end

function M:collections(include_drafts, lang)
  lang = lang or self.config.content_language
  local out, warnings = {}, {}
  local languages = self:language_list()

  for name, model in pairs(self.models) do
    local directory = self.root .. "/" .. self:source_dir(name, model)
    local variants, drafts = {}, 0
    if fs.is_dir(directory) then
      for _, path in ipairs(fs.list_files(directory)) do
        if path:match("%.md$") then
          local raw = fs.read(path) or ""
          local data, body = frontmatter.split(raw)
          local slug = data.slug
          local file_lang
          if type(slug) ~= "string" or trim(slug) == "" then
            local relative = fs.relative(directory, path):gsub("%.md$", "")
            slug, file_lang = split_entry_language(relative, languages)
            file_lang = file_lang ~= "" and file_lang or self.config.content_language
          else
            file_lang = self.config.content_language
          end
          variants[slug] = variants[slug] or {}
          variants[slug][file_lang] = {
            slug = slug, data = data, html = markdown.render(body), languages = {},
          }
        end
      end

      local items = {}
      for slug, by_lang in pairs(variants) do
        local item = by_lang[lang] or by_lang[self.config.content_language]
        if not item then
          for _, candidate in pairs(by_lang) do item = candidate; break end
        end
        if item and item.data.draft == true and not include_drafts then
          drafts = drafts + 1
        elseif item then
          item.languages = {}
          for code in pairs(by_lang) do item.languages[code] = true end
          items[#items + 1] = item
        end
      end

      table.sort(items, function(a, b)
        local left = item_text(a, model.sort_by) or ""
        local right = item_text(b, model.sort_by) or ""
        if left == right then return a.slug < b.slug end
        return left < right
      end)
      if (model.order or "desc"):lower() ~= "asc" then
        local reversed = {}
        for index = #items, 1, -1 do reversed[#reversed + 1] = items[index] end
        items = reversed
      end
      out[name] = { name = name, model = model, items = items }
    else
      out[name] = { name = name, model = model, items = {} }
      warnings[#warnings + 1] = "collection `" .. name .. "`: content directory `" ..
        self:source_dir(name, model) .. "` does not exist"
    end
    if drafts > 0 then
      warnings[#warnings + 1] = "collection `" .. name .. "`: skipped " .. drafts ..
        " draft " .. (drafts == 1 and "entry" or "entries") ..
        " (`draft: true`); `moonstone serve` still shows them"
    end
  end
  return out, warnings
end

function M:collection_item_path(collection, item)
  local path = bind_path(self:url_route(collection.name, collection.model), item)
  return path or ("/" .. collection.name .. "/" .. item.slug)
end

function M:tag_groups(collection)
  local order, grouped = {}, {}
  for _, item in ipairs(collection.items) do
    for _, tag in ipairs(item_tags(item)) do
      if not grouped[tag] then grouped[tag] = {}; order[#order + 1] = tag end
      table.insert(grouped[tag], item)
    end
  end
  local used, out = {}, {}
  for _, tag in ipairs(order) do
    local slug, number = tag_slug(tag), 2
    local candidate = slug
    while used[candidate] do candidate = slug .. "-" .. number; number = number + 1 end
    used[candidate] = true
    out[#out + 1] = { name = tag, slug = candidate, items = grouped[tag] }
  end
  return out
end

function M:strings_for(lang)
  local out = {}
  local function read_locale(code)
    local path = self.root .. "/config/locales/" .. code .. ".toml"
    if not fs.exists(path) then return end
    local raw = toml.parse_file(path)
    if not raw then return end
    local flat = {}
    flatten("", raw, flat)
    for key, value in pairs(flat) do out[key] = value end
  end
  if lang ~= self.config.default_language then read_locale(self.config.default_language) end
  read_locale(lang)
  return out
end

function M:site_json(base, lang)
  return {
    title = self.config.title, description = self.config.description, lang = lang,
    content_language = self.config.content_language, base_url = base,
    url = self.config.url:gsub("/$", ""),
  }
end

function M:languages_json(logical_path, current)
  local out = {}
  for _, code in ipairs(self:language_list()) do
    local path = self:prefix(code) .. logical_path
    out[#out + 1] = {
      code = code, label = LANGUAGES[code] or code, url = path, path = path,
      active = code == current,
    }
  end
  return out
end

function M:nav_json(active, prefix)
  local out = {}
  for _, route in ipairs(self.routes) do
    if route.nav then
      out[#out + 1] = {
        title = route.title or titleize(route.controller),
        path = prefix .. route.path, path_plain = route.path,
        url = prefix .. route.path, active = route.path == active,
      }
    end
  end
  return out
end

function M:item_json(item, path, lang)
  local data = {}
  for key, value in pairs(item.data) do data[key] = value end
  data.slug = item.slug
  data.url = path
  data.title = data.title or titleize(item.slug)
  data.summary = summary_of(item)
  data.translated = lang ~= nil and item.languages[lang] == true
  return data
end

function M:list_pages(collection, route, controller, prefix)
  local base_path = prefix .. route.path
  if not collection then
    return { { path = base_path, template = controller.template, items = {}, page = 1, page_count = 1, page_urls = {} } }
  end
  local model = collection.model
  local items = collection.items
  local per_page = (model.per_page and model.per_page > 0) and model.per_page or 0
  local chunks = {}
  if per_page > 0 and #items > per_page then
    for index = 1, #items, per_page do
      local chunk = {}
      for offset = index, math.min(index + per_page - 1, #items) do
        chunk[#chunk + 1] = items[offset]
      end
      chunks[#chunks + 1] = chunk
    end
  else
    chunks[1] = items
  end
  local urls = {}
  for number = 1, #chunks do
    urls[number] = number == 1 and base_path or (base_path .. "/page/" .. number)
  end

  local pages = {}
  for number, chunk in ipairs(chunks) do
    pages[#pages + 1] = {
      path = urls[number], items = chunk, template = controller.template,
      page = number, page_count = #chunks, page_urls = urls,
      prev_url = number > 1 and urls[number - 1] or nil,
      next_url = number < #chunks and urls[number + 1] or nil,
    }
  end

  if model.tags and model.tags ~= "" then
    local groups = self:tag_groups(collection)
    if #groups > 0 then
      local tag_prefix = prefix .. model.tags
      pages[#pages + 1] = { path = tag_prefix, template = "pages/tags.html", items = {}, page = 1, page_count = 1, page_urls = {} }
      for _, group in ipairs(groups) do
        pages[#pages + 1] = {
          path = tag_prefix .. "/" .. group.slug, items = group.items,
          template = "pages/tag.html", tag = group.name,
          page = 1, page_count = 1, page_urls = {},
        }
      end
    end
  end
  return pages
end

function M:context(renderer, route, controller, collection, item, rendered_path, logical_path, lang, page_info)
  local base = renderer.base_url
  local title = (item and item_text(item, "title")) or route.title or self.config.title
  local description = route.description or (item and item_text(item, "summary")) or self.config.description
  local selected = page_info and page_info.items or (collection and collection.items or {})
  local items = {}
  if collection then
    for _, entry in ipairs(selected) do
      items[#items + 1] = self:item_json(entry, self:collection_item_path(collection, entry), lang)
    end
  end
  local prefix = self:prefix(lang)
  local tags = {}
  if collection and collection.model.tags and collection.model.tags ~= "" then
    for _, group in ipairs(self:tag_groups(collection)) do
      tags[#tags + 1] = {
        name = group.name, slug = group.slug,
        url = prefix .. collection.model.tags .. "/" .. group.slug,
        count = #group.items,
      }
    end
  end
  local pagination = nil
  if page_info then
    pagination = {
      page = page_info.page, count = page_info.page_count,
      paths = page_info.page_urls, prev = page_info.prev_url, next = page_info.next_url,
    }
  end
  local feed = self:feed_collection()
  local content_html = ""
  if controller.content then
    local path = self.root .. "/" .. controller.content
    if fs.exists(path) then content_html = markdown.render(fs.read(path) or "") end
  elseif item then
    content_html = item.html
  end
  local collection_json = nil
  if collection then
    collection_json = {
      name = collection.name,
      title = collection.model.title or titleize(collection.name),
      count = #collection.items,
    }
  end

  return {
    lang = lang, content_lang = self.config.content_language,
    translated = lang == self.config.content_language or (item ~= nil and item.languages[lang] == true),
    languages = self:languages_json(logical_path, lang),
    site = self:site_json(base, lang),
    page = {
      title = title, description = description, path = rendered_path,
      path_plain = logical_path, url = rendered_path,
    },
    nav = self:nav_json(route.path, prefix),
    items = items, item = item and self:item_json(item, rendered_path, lang) or nil,
    collection = collection_json, content_html = content_html,
    pagination = pagination, tags = tags,
    tag = page_info and page_info.tag or nil,
    feed_url = feed and (prefix .. "/feed.xml") or "",
  }
end

function M:render_route(renderer, route, controller, collection, item, rendered_path, logical_path, lang, page_info)
  local name = page_info and page_info.template or controller.template
  local context = self:context(renderer, route, controller, collection, item, rendered_path, logical_path, lang, page_info)
  return renderer:render(name, context)
end

function M:render_all(base_url)
  local base = urls.normalize_base(base_url)
  local warnings = {}
  local pages, seen = {}, {}
  for _, lang in ipairs(self:language_list()) do
    local collections, collection_warnings = self:collections(false, lang)
    if lang == self.config.default_language then
      for _, warning in ipairs(collection_warnings) do warnings[#warnings + 1] = warning end
    end
    local renderer = template.new({
      root = self.root .. "/app/views",
      globals = {
        url = function(target) return urls.join_url(base, target) end,
        link_to = function(label, target)
          return { __safe = true, __html = '<a href="' .. urls.join_url(base, target) ..
            '">' .. template.escape(label) .. "</a>" }
        end,
        t = function(key) return self:strings_for(lang)[key] or key end,
      },
    })
    renderer.base_url = base
    local prefix = self:prefix(lang)

    for _, route in ipairs(self.routes) do
      local controller = self.controllers[route.controller]
      local collection = controller and controller.collection and collections[controller.collection]
      if not controller then
        if lang == self.config.default_language then
          warnings[#warnings + 1] = "route `" .. route.path .. "` points to the missing controller `app/controllers/" ..
            route.controller .. ".toml` — skipped"
        end
      elseif controller.dynamic_only then
        if lang == self.config.default_language then
          warnings[#warnings + 1] = "route `" .. route.path ..
            "` is marked `dynamic_only = true`: it is NOT exported to dist/. A static host answers with 404.html for it; `moonstone serve` still renders it."
        end
      elseif #route_params(route.path) == 0 then
        for _, page_info in ipairs(self:list_pages(collection, route, controller, prefix)) do
          local out = page_info.path
          local logical = prefix ~= "" and out:sub(#prefix + 1) or out
          local ok, html = pcall(function()
            return self:render_route(renderer, route, controller, collection, nil, out, logical, lang, page_info)
          end)
          if ok then
            if seen[out] then
              if lang == self.config.default_language then warnings[#warnings + 1] = "duplicate output path `" .. out .. "` ignored" end
            else
              seen[out] = true
              pages[#pages + 1] = { path = out, html = html }
            end
          elseif lang == self.config.default_language then
            warnings[#warnings + 1] = tostring(html)
          end
        end
      elseif not collection then
        if lang == self.config.default_language then
          warnings[#warnings + 1] = "route `" .. route.path .. "` has parameters but controller `" ..
            route.controller .. "` has no `collection`, so it cannot be exported statically."
        end
      else
        for _, item in ipairs(collection.items) do
          local path, missing = bind_path(route.path, item)
          if not path then
            if lang == self.config.default_language then
              warnings[#warnings + 1] = "skipped `" .. route.path .. "`: entry `" ..
                item.slug .. "` has no `" .. tostring(missing) .. "` value in its front matter"
            end
          else
            local out = prefix .. path
            local ok, html = pcall(function()
              return self:render_route(renderer, route, controller, collection, item, out, path, lang)
            end)
            if ok then
              if seen[out] then
                if lang == self.config.default_language then warnings[#warnings + 1] = "duplicate output path `" .. out .. "` ignored" end
              else
                seen[out] = true
                pages[#pages + 1] = { path = out, html = html }
              end
            elseif lang == self.config.default_language then
              warnings[#warnings + 1] = tostring(html)
            end
          end
        end
      end
    end
  end
  return pages, warnings
end

function M:feed_collection()
  local collections = self:collections()
  for _, collection in pairs(collections) do
    if collection.model.feed and #collection.items > 0 then return collection end
  end
  return nil
end

function M:render_feed(absolute, collection)
  local items = {}
  for index = 1, math.min(20, #collection.items) do items[#items + 1] = collection.items[index] end
  local lines = {
    '<?xml version="1.0" encoding="utf-8"?>',
    '<feed xmlns="http://www.w3.org/2005/Atom">',
    "  <title>" .. template.escape(self.config.title) .. "</title>",
    '  <link href="' .. template.escape(absolute .. "/") .. '"/>',
    '  <link rel="self" href="' .. template.escape(absolute .. "/feed.xml") .. '"/>',
    "  <id>" .. template.escape(absolute .. "/") .. "</id>",
    "  <subtitle>" .. template.escape(self.config.description) .. "</subtitle>",
    "  <updated>" .. feed_timestamp(items[1] and item_text(items[1], "date")) .. "</updated>",
  }
  for _, item in ipairs(items) do
    local link = absolute .. self:collection_item_path(collection, item)
    lines[#lines + 1] = "  <entry>"
    lines[#lines + 1] = "    <title>" .. template.escape(item_text(item, "title") or titleize(item.slug)) .. "</title>"
    lines[#lines + 1] = '    <link href="' .. template.escape(link) .. '"/>'
    lines[#lines + 1] = "    <id>" .. template.escape(link) .. "</id>"
    lines[#lines + 1] = "    <updated>" .. feed_timestamp(item_text(item, "date")) .. "</updated>"
    lines[#lines + 1] = "    <summary>" .. template.escape(summary_of(item)) .. "</summary>"
    lines[#lines + 1] = "  </entry>"
  end
  lines[#lines + 1] = "</feed>"
  return table.concat(lines, "\n") .. "\n"
end

function M:render_sitemap(absolute, pages)
  local lines = {
    '<?xml version="1.0" encoding="UTF-8"?>',
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
  }
  local sorted = {}
  for _, page in ipairs(pages) do sorted[#sorted + 1] = page end
  table.sort(sorted, function(a, b) return a.path < b.path end)
  for _, page in ipairs(sorted) do
    lines[#lines + 1] = "  <url><loc>" .. template.escape(absolute .. page.path) .. "</loc></url>"
  end
  lines[#lines + 1] = "</urlset>"
  return table.concat(lines, "\n") .. "\n"
end

function M:render_404(base_url)
  local base = urls.normalize_base(base_url)
  local lang = self.config.default_language
  local renderer = template.new({
    root = self.root .. "/app/views",
    globals = {
      url = function(target) return urls.join_url(base, target) end,
      link_to = function(label, target)
        return { __safe = true, __html = '<a href="' .. urls.join_url(base, target) .. '">' .. template.escape(label) .. "</a>" }
      end,
      t = function(key) return self:strings_for(lang)[key] or key end,
    },
  })
  renderer.base_url = base
  local context = {
    lang = lang, content_lang = self.config.content_language, translated = lang == self.config.content_language,
    languages = self:languages_json("/404", lang), site = self:site_json(base, lang),
    page = { title = "Page not found", description = "", path = "/404", url = "/404" },
    nav = self:nav_json(nil, ""), items = {}, item = nil, collection = nil,
    content_html = "", pagination = nil, tags = {}, tag = nil, feed_url = "",
  }
  local ok, html = pcall(function() return renderer:render("pages/404.html", context) end)
  if ok then return html end
  return '<!doctype html><html lang="' .. self.config.lang .. '"><head><meta charset="utf-8">' ..
    '<meta name="viewport" content="width=device-width, initial-scale=1">' ..
    "<title>Page not found · " .. self.config.title .. "</title>" ..
    '<link rel="stylesheet" href="' .. urls.join_url(base, "/assets/style.css") .. '"></head>' ..
    '<body><main style="max-width:40rem;margin:4rem auto;font-family:system-ui,sans-serif;padding:0 1rem">' ..
    "<h1>Page not found</h1><p>The page you asked for does not exist.</p>" ..
    '<p><a href="' .. urls.join_url(base, "/") .. '">Go home</a></p></main></body></html>'
end

function M:build(base_url)
  local base = urls.normalize_base(base_url or self.config.base_url)
  local pages, warnings = self:render_all(base)
  local dist = self.root .. "/dist"
  fs.remove_tree(dist)
  fs.mkdir(dist)

  local files, written = {}, {}

  local function emit(relative, data)
    local target = dist .. "/" .. relative
    fs.write(target, data)
    written[relative] = true
  end

  local public = self.root .. "/public"
  for _, path in ipairs(fs.list_files(public)) do
    local relative = fs.relative(public, path)
    emit(relative, fs.read(path) or "")
  end

  for _, page in ipairs(pages) do
    local relative = output_path(page.path)
    emit(relative, page.html)
    files[#files + 1] = relative
  end

  emit("404.html", self:render_404(base))
  files[#files + 1] = "404.html"
  emit(".nojekyll", "")

  local absolute = self.config.url:gsub("/$", "")
  if absolute ~= "" then
    emit("sitemap.xml", self:render_sitemap(absolute, pages))
    emit("robots.txt", "User-agent: *\nAllow: /\n\nSitemap: " .. absolute .. "/sitemap.xml\n")
    files[#files + 1] = "robots.txt"
    files[#files + 1] = "sitemap.xml"
    local feed = self:feed_collection()
    if feed then
      emit("feed.xml", self:render_feed(absolute, feed))
      files[#files + 1] = "feed.xml"
    end
  end

  local rendered_paths = {}
  for _, page in ipairs(pages) do rendered_paths[page.path] = true end
  for _, route in ipairs(self.routes) do
    if route.nav and not rendered_paths[route.path] then
      warnings[#warnings + 1] = "navigation route `" .. route.path .. "` was not rendered; its link will 404"
    end
  end

  table.sort(files)
  local count = 0
  for _, name in ipairs(files) do if name:match("%.html$") then count = count + 1 end end
  return { base_url = base, files = files, warnings = warnings, pages = count }
end

function M:split_language(path)
  path = normalize_request(path)
  local first, rest = path:match("^/([^/]+)(/.*)$")
  if first and first ~= self.config.default_language then
    for _, code in ipairs(self:language_list()) do
      if code == first then return code, rest end
    end
  end
  return self.config.default_language, path
end

function M:render_page(request_path, base_url)
  local base = urls.normalize_base(base_url)
  local lang, requested = self:split_language(request_path)
  local renderer = template.new({
    root = self.root .. "/app/views",
    globals = {
      url = function(target) return urls.join_url(base, target) end,
      link_to = function(label, target)
        return { __safe = true, __html = '<a href="' .. urls.join_url(base, target) .. '">' .. template.escape(label) .. "</a>" }
      end,
      t = function(key) return self:strings_for(lang)[key] or key end,
    },
  })
  renderer.base_url = base
  local collections = self:collections(true, lang)
  local path = normalize_request(requested)

  for _, route in ipairs(self.routes) do
    local controller = self.controllers[route.controller]
    local collection = controller and controller.collection and collections[controller.collection]
    if controller then
      if #route_params(route.path) == 0 then
        local prefix = self:prefix(lang)
        for _, page_info in ipairs(self:list_pages(collection, route, controller, prefix)) do
          if normalize_request(page_info.path) == path then
            local logical = prefix ~= "" and page_info.path:sub(#prefix + 1) or page_info.path
            local ok, html = pcall(function()
              return self:render_route(renderer, route, controller, collection, nil,
                normalize_request(request_path), logical, lang, page_info)
            end)
            if ok then return { path = normalize_request(request_path), html = html } end
          end
        end
      else
        local captures = match_pattern(route.path, path)
        if captures and collection then
          for _, item in ipairs(collection.items) do
            local matches = true
            for _, capture in ipairs(captures) do
              if item_field(item, capture[1]) ~= capture[2] then matches = false; break end
            end
            if matches then
              local ok, html = pcall(function()
                return self:render_route(renderer, route, controller, collection, item,
                  normalize_request(request_path), path, lang)
              end)
              if ok then return { path = normalize_request(request_path), html = html } end
            end
          end
        end
      end
    end
  end
  return nil
end

M.titleize = titleize
M.tag_slug = tag_slug
M.normalize_request = normalize_request
M.match_pattern = match_pattern
M.output_path = output_path

return M
