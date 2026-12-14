-- Plain Lua test suite. Run with: lua tests/run.lua

local here = (debug.getinfo(1, "S").source:sub(2):match("^(.*)/[^/]+$") or ".")
package.path = here .. "/../src/?.lua;" .. here .. "/../src/?/init.lua;" .. package.path

local urls = require("moonstone.urls")
local toml = require("moonstone.toml")
local frontmatter = require("moonstone.frontmatter")
local template = require("moonstone.template")
local site = require("moonstone.site")
local scaffold = require("moonstone.scaffold")
local fs = require("moonstone.fs")

local passed, failed = 0, 0

local function check(name, condition, detail)
  if condition then
    passed = passed + 1
  else
    failed = failed + 1
    io.stderr:write("FAIL: " .. name .. (detail and (" — " .. tostring(detail)) or "") .. "\n")
  end
end

local function read(path) return fs.read(path) or "" end

-- urls ---------------------------------------------------------------
check("join_url root", urls.join_url("/", "/assets/style.css") == "/assets/style.css")
check("join_url subpath", urls.join_url("/repo/", "assets/x.css") == "/repo/assets/x.css")
check("join_url external", urls.join_url("/repo", "https://example.com") == "https://example.com")
check("normalize_base empty", urls.normalize_base("") == "/")
check("join_url home", urls.join_url("/repo", "/") == "/repo/")
check("join_url keeps query", urls.join_url("/repo", "/a?b=1#c") == "/repo/a?b=1#c")

-- toml ---------------------------------------------------------------
local parsed = toml.parse([=[
base_url = "/x"
languages = ["pt", "en"]
[[routes]]
path = "/"
controller = "home"
nav = true
[[routes]]
path = "/about"
controller = "about"
[theme]
mode = 'dark'
]=])
check("toml base", parsed.base_url == "/x")
check("toml languages", parsed.languages[1] == "pt" and parsed.languages[2] == "en")
check("toml array table count", #parsed.routes == 2)
check("toml bool", parsed.routes[1].nav == true)
check("toml table", parsed.theme.mode == "dark")

-- front matter -------------------------------------------------------
local data, body = frontmatter.split([[
---
title: "Hello: world"
date: "2026-01-02"
tags: [one, two]
draft: true
---
Body text.
]])
check("frontmatter title", data.title == "Hello: world")
check("frontmatter tags", #data.tags == 2 and data.tags[2] == "two")
check("frontmatter draft", data.draft == true)
check("frontmatter body", body:match("Body text") ~= nil)

-- template -----------------------------------------------------------
local views = os.tmpname()
fs.remove_tree(views)
fs.mkdir(views .. "/layouts")
fs.write(views .. "/layouts/base.html", [[<title>{% block title %}base{% endblock %}</title>{% block content %}{% endblock %}]])
fs.write(views .. "/page.html", [[{% extends "layouts/base.html" %}{% block title %}{{ page.title }}{% endblock %}{% block content %}{% for item in items %}[{{ item.name }}]{% else %}none{% endfor %}{% if show %}!{% endif %}{% endblock %}]])
local engine = template.new({ root = views, globals = { url = function(x) return "/base" .. x end } })
local html = engine:render("page.html", {
  page = { title = "Hi & bye" },
  items = { { name = "a" }, { name = "b" } },
  show = true,
})
check("template extends", html:match("^<title>Hi &amp; bye</title>") ~= nil, html)
check("template for", html:find("[a][b]", 1, true) ~= nil, html)
check("template if", html:sub(-1) == "!", html)
check("template empty for", engine:render("page.html", { page = { title = "x" }, items = {} }):find("none", 1, true) ~= nil)

-- scaffold + build ---------------------------------------------------
local temp = os.tmpname()
fs.remove_tree(temp)
fs.mkdir(temp)
local created = scaffold.init(temp, "demo-site", false)
check("init created files", #created > 10, #created)
local root = temp .. "/demo-site"
check("init title", read(root .. "/config/routes.toml"):find('title = "Demo Site"', 1, true) ~= nil)
check("init removed placeholders", not read(root .. "/app/views/pages/home.html"):find("__SITE_", 1, true))

local loaded = site.load(root)
local report = loaded:build("/demo-site")
check("build pages", report.pages >= 4, report.pages)
check("build index", fs.exists(root .. "/dist/index.html"))
check("build post", fs.exists(root .. "/dist/posts/welcome/index.html"))
check("build 404", fs.exists(root .. "/dist/404.html"))
check("build nojekyll", fs.exists(root .. "/dist/.nojekyll"))
check("build base url", read(root .. "/dist/index.html"):find("/demo-site/assets/style.css", 1, true) ~= nil)
check("build markdown", read(root .. "/dist/posts/welcome/index.html"):find("<h1>", 1, true) ~= nil)
check("build no warning", #report.warnings == 0, table.concat(report.warnings, " | "))

-- draft, feed, pagination and tags ----------------------------------
local model = read(root .. "/app/models/posts.toml")
model = model:gsub('title = "Posts"', 'title = "Posts"\nper_page = 1\ntags = "/tags"\nfeed = true')
fs.write(root .. "/app/models/posts.toml", model)
fs.write(root .. "/config/routes.toml", 'url = "https://example.com/demo"\n' ..
  read(root .. "/config/routes.toml"))
fs.write(root .. "/content/posts/second.md", [[
---
title: "Second"
date: "2026-02-02"
tags: [Notes]
draft: true
---
Draft body.
]])
fs.write(root .. "/app/views/pages/tags.html", "{% extends \"layouts/application.html\" %}{% block content %}<h1>Tags</h1>{% for tag in tags %}<a href=\"{{ url(tag.url) }}\">{{ tag.name }}</a>{% endfor %}{% endblock %}")
fs.write(root .. "/app/views/pages/tag.html", "{% extends \"layouts/application.html\" %}{% block content %}<h1>{{ tag }}</h1>{% for item in items %}{{ item.title }}{% endfor %}{% endblock %}")
local rebuilt = site.load(root)
local second = rebuilt:build("/demo-site")
check("draft warning", table.concat(second.warnings, " "):find("draft", 1, true) ~= nil, table.concat(second.warnings, " | "))
check("draft not built", not fs.exists(root .. "/dist/posts/second/index.html"))
check("feed written", fs.exists(root .. "/dist/feed.xml"))
check("sitemap written", fs.exists(root .. "/dist/sitemap.xml"))
check("feed has entry", read(root .. "/dist/feed.xml"):find("<entry>", 1, true) ~= nil)

-- generators ---------------------------------------------------------
scaffold.generate_page(root, "contact", false)
check("generate page", fs.exists(root .. "/app/views/pages/contact.html"))
local generated = scaffold.generate_collection(root, "notes", false)
check("generate collection", #generated >= 6)
check("generate collection route", read(root .. "/app/models/notes.toml"):find('source = "content/notes"', 1, true) ~= nil)
local final = site.load(root):build("/")
check("generated page builds", fs.exists(root .. "/dist/contact/index.html"))
check("generated collection builds", fs.exists(root .. "/dist/notes/first-notes/index.html"))

-- tag slug ------------------------------------------------------------
check("tag slug accent", site.tag_slug("Café & Pão") == "cafe-pao", site.tag_slug("Café & Pão"))
check("tag slug empty", site.tag_slug("!!!") == "tag")

fs.remove_tree(temp)
fs.remove_tree(views)

print(string.format("%d passed, %d failed", passed, failed))
os.exit(failed == 0 and 0 or 1)
