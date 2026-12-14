//! `rush serve` — development server with live rendering.
//!
//! Every request renders through the same code path as `rush build`, so the
//! preview and the static output cannot drift apart. `--base-url` simulates the
//! subpath used by GitHub Pages and GitLab Pages.

use crate::site::Site;
use crate::url::{join_url, normalize_base};
use crate::{Error, Result};
use std::path::{Path, PathBuf};
use tiny_http::{Header, Method, Response, Server};

/// The development server listens on localhost only. These headers keep a page
/// opened from it from being framed, sniffed or cached, even if a template
/// forgets them. They are not needed in dist/: static hosts set their own.
const SECURITY_HEADERS: [(&str, &str); 4] = [
    ("X-Content-Type-Options", "nosniff"),
    ("Referrer-Policy", "no-referrer"),
    ("X-Frame-Options", "SAMEORIGIN"),
    ("Cache-Control", "no-store"),
];

fn security_headers<R: std::io::Read>(mut response: Response<R>) -> Response<R> {
    for (name, value) in SECURITY_HEADERS {
        if let Ok(header) = Header::from_bytes(name.as_bytes(), value.as_bytes()) {
            response = response.with_header(header);
        }
    }
    response
}

pub fn serve(root: &Path, port: u16, base_url: Option<&str>) -> Result<()> {
    let site = Site::load(root)?;
    let base = normalize_base(base_url.unwrap_or(&site.config.base_url));
    let address = format!("127.0.0.1:{port}");
    let server = Server::http(&address)
        .map_err(|e| Error::msg(format!("cannot listen on {address}: {e}")))?;

    println!(
        "rush serve — http://127.0.0.1:{port}{}/",
        if base == "/" { "" } else { &base }
    );
    println!("base_url = {base}");
    println!("live reload: on  (Ctrl+C to stop)");

    for request in server.incoming_requests() {
        let method = request.method().clone();
        let url = request.url().to_string();
        let path = url.split(['?', '#']).next().unwrap_or("/").to_string();

        let reply = dispatch(&site, &base, &path);

        let response = match reply {
            Reply::Redirect(location) => {
                println!("{method} {path} → 302 {location}");
                let header = Header::from_bytes("Location", location.as_str())
                    .map_err(|_| Error::msg("bad redirect header"))?;
                Response::from_data(Vec::new())
                    .with_header(header)
                    .with_status_code(302)
            }
            Reply::Found(content_type, body) => {
                println!("{method} {path} → 200");
                let header = Header::from_bytes("Content-Type", content_type.as_str())
                    .map_err(|_| Error::msg("bad content-type header"))?;
                Response::from_data(body).with_header(header)
            }
            Reply::Missing(body) => {
                println!("{method} {path} → 404");
                let header = Header::from_bytes("Content-Type", "text/html; charset=utf-8")
                    .map_err(|_| Error::msg("bad content-type header"))?;
                Response::from_data(body)
                    .with_header(header)
                    .with_status_code(404)
            }
            Reply::Failed(message) => {
                println!("{method} {path} → 500 {message}");
                let header = Header::from_bytes("Content-Type", "text/plain; charset=utf-8")
                    .map_err(|_| Error::msg("bad content-type header"))?;
                Response::from_data(message.into_bytes())
                    .with_header(header)
                    .with_status_code(500)
            }
        };

        if method == Method::Head {
            // Keep the status and the headers, drop the body.
            let status = response.status_code();
            let _ = request.respond(security_headers(Response::empty(status)));
        } else {
            let _ = request.respond(security_headers(response));
        }
    }
    Ok(())
}

/// Map a request path to a site path.
///
/// With a base of `/demo`, `/demo/about` becomes `/about`. The base is
/// optional, so plain local links keep working in the preview. The prefix only
/// matches whole segments: `/demolition` stays `/demolition`.
fn site_path(base: &str, path: &str) -> String {
    if base == "/" {
        return path.to_string();
    }
    match path.strip_prefix(base) {
        Some("") => "/".to_string(),
        Some(rest) if rest.starts_with('/') => rest.to_string(),
        _ => path.to_string(),
    }
}

enum Reply {
    Found(String, Vec<u8>),
    Missing(Vec<u8>),
    Redirect(String),
    Failed(String),
}

fn dispatch(site: &Site, base: &str, path: &str) -> Reply {
    // Simulating a subpath: `/` moves to `/my-repo/`.
    if base != "/" && path == "/" {
        return Reply::Redirect(format!("{base}/"));
    }

    let relative = site_path(base, path);

    // Dev-only endpoints: the page asks for a token, and reloads when it
    // changes. They are never part of `rush build`.
    if relative == "/__rush/live.js" {
        return Reply::Found(
            "text/javascript; charset=utf-8".to_string(),
            LIVE_SCRIPT.as_bytes().to_vec(),
        );
    }
    if relative == "/__rush/version" {
        return Reply::Found(
            "text/plain; charset=utf-8".to_string(),
            format!("{}\n", site_version(site.root())).into_bytes(),
        );
    }

    // Static files from public/ always win, exactly like the build.
    if let Some(file) = public_file(&site.root().join("public"), &relative) {
        match std::fs::read(&file) {
            Ok(body) => {
                return Reply::Found(content_type(&file).to_string(), body);
            }
            Err(e) => return Reply::Failed(format!("cannot read {}: {e}", file.display())),
        }
    }

    match site.render_page(&relative, base) {
        Ok(Some(page)) => Reply::Found(
            "text/html; charset=utf-8".to_string(),
            inject_live_reload(&page.html, base).into_bytes(),
        ),
        Ok(None) => match site.render_404(base) {
            Ok(html) => Reply::Missing(html.into_bytes()),
            Err(e) => Reply::Failed(e.to_string()),
        },
        Err(e) => Reply::Failed(e.to_string()),
    }
}

const LIVE_SCRIPT: &str = "(() => {\n\
  const script = document.currentScript;\n\
  const url = script && script.src ? new URL('version', script.src) : null;\n\
  if (!url) return;\n\
  let token = null;\n\
  const tick = async () => {\n\
    try {\n\
      const response = await fetch(url, { cache: 'no-store' });\n\
      const next = (await response.text()).trim();\n\
      if (token === null) token = next;\n\
      else if (next !== token) { location.reload(); return; }\n\
    } catch (error) { /* server restarting: try again */ }\n\
    setTimeout(tick, 1000);\n\
  };\n\
  tick();\n\
})();\n";

/// Fingerprint of the files `serve` reads, so a change can trigger a reload.
fn site_version(root: &Path) -> String {
    let mut newest: u128 = 0;
    let mut count = 0usize;
    for folder in ["content", "app", "config", "public"] {
        let base = root.join(folder);
        if !base.is_dir() {
            continue;
        }
        for entry in walkdir::WalkDir::new(&base)
            .into_iter()
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.file_type().is_file())
        {
            if let Ok(meta) = entry.metadata() {
                if let Ok(modified) = meta.modified() {
                    if let Ok(stamp) = modified.duration_since(std::time::UNIX_EPOCH) {
                        newest = newest.max(stamp.as_nanos());
                    }
                }
            }
            count += 1;
        }
    }
    format!("{newest}-{count}")
}

/// Add the reload script to a rendered page, before its closing body tag.
fn inject_live_reload(html: &str, base: &str) -> String {
    let src = join_url(base, "/__rush/live.js");
    let tag = format!("<script src=\"{src}\" defer></script>");
    match html.rfind("</body>") {
        Some(index) => format!("{}{tag}\n{}", &html[..index], &html[index..]),
        None => format!("{html}{tag}"),
    }
}

fn public_file(public: &Path, path: &str) -> Option<PathBuf> {
    let relative = path.trim_start_matches('/');
    if relative.is_empty() {
        return None;
    }
    let candidate = public.join(relative);
    if !candidate.is_file() {
        return None;
    }
    let canonical_public = public.canonicalize().ok()?;
    let canonical_file = candidate.canonicalize().ok()?;
    if !canonical_file.starts_with(&canonical_public) {
        return None;
    }
    Some(canonical_file)
}

fn content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "html" | "htm" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "txt" => "text/plain; charset=utf-8",
        "xml" => "application/xml",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::site_path;

    #[test]
    fn strips_the_base_only_on_a_segment_boundary() {
        assert_eq!(site_path("/demo", "/demo/about"), "/about");
        assert_eq!(site_path("/demo", "/demo"), "/");
        assert_eq!(site_path("/demo", "/demo/"), "/");
        assert_eq!(site_path("/demo", "/demolition"), "/demolition");
        assert_eq!(site_path("/demo", "/about"), "/about");
        assert_eq!(site_path("/", "/about"), "/about");
    }
}
