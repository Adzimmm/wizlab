//! Videos of public posts on Threads, which yt-dlp does not know. The page of a post carries the addresses of its videos.

use crate::files::*;
use crate::proc::Halt;
#[cfg(not(target_os = "android"))]
use crate::proc::run;
use serde_json::Value;
#[cfg(not(target_os = "android"))]
use std::process::Command;

#[derive(Debug, PartialEq)]
pub struct Post {
    pub code: String,
    /// the first line of what was written, or whose post it is
    pub title: String,
    pub videos: Vec<String>,
    /// a picture of it
    pub still: Option<String>,
}

/// Only Meta's own servers are asked for what a page names.
fn theirs(u: &str) -> bool {
    u.starts_with("https://") && [".fbcdn.net", ".cdninstagram.com"].iter().any(|d| host(u).ends_with(d))
}
fn still(p: &Value) -> Option<String> {
    let of = |m: &Value| m["image_versions2"]["candidates"].as_array()?.iter().filter_map(|c| c["url"].as_str()).find(|u| theirs(u)).map(String::from);
    // of the part that has the video, if there are several
    let parts = || std::iter::once(p).chain(p["carousel_media"].as_array().into_iter().flatten());
    parts().filter(|m| m["video_versions"].is_array()).find_map(of).or_else(|| parts().find_map(of))
}
fn host(url: &str) -> &str {
    url.split_once("://").map_or("", |u| u.1).split(['/', '?', '#']).next().unwrap_or("")
}
pub fn is(url: &str) -> bool {
    let h = host(url).to_lowercase();
    matches!(h.strip_prefix("www.").unwrap_or(&h), "threads.com" | "threads.net")
}
/// The name of the post in `…/@someone/post/CODE` and `…/t/CODE`.
fn code(url: &str) -> Option<&str> {
    let path = url.split_once("://")?.1.split(['?', '#']).next()?;
    let mut p = path.split('/').skip(1);
    p.find(|s| matches!(*s, "post" | "t"))?;
    p.next().filter(|c| !c.is_empty() && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-'))
}

pub fn open(url: &str, halt: &Halt) -> Res<Post> {
    let wrong = |halted: bool, text: String| if halted { text } else if text.contains("error: 4") { "404 not found".into() } else { "The connection failed.".to_string() };
    #[cfg(not(target_os = "android"))]
    let page = {
        let curl = if cfg!(target_os = "macos") { "/usr/bin/curl" } else { "curl" };
        // asked as a browser opens a page; without this only an empty frame comes
        run(Command::new(curl).args(if cfg!(windows) { &[][..] } else { &["--compressed"] }).args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--max-redirs", "5", "--connect-timeout", "15", "--max-time", "40", "--max-filesize", "20000000",
        "-A", "Mozilla/5.0", "-H", "Accept: text/html", "-H", "Sec-Fetch-Mode: navigate", "-w", "\n%{url_effective}", "--", &url.replacen("http://", "https://", 1)]), halt)
        .map_err(|e| wrong(e.halted, e.text))?
    };
    #[cfg(target_os = "android")]
    let page = {
        let mut d = vec![];
        let at = crate::net::get(&url.replacen("http://", "https://", 1), "Mozilla/5.0", &[("Accept", "text/html"), ("Sec-Fetch-Mode", "navigate")], 40, 20_000_000, halt, &mut d).map_err(|e| wrong(e == crate::proc::HALTED, e))?;
        d.push(b'\n');
        d.extend(at.into_bytes());
        d
    };
    let page = String::from_utf8_lossy(&page);
    let (html, at) = page.rsplit_once('\n').unwrap_or((&page, ""));
    // a shared link leads to the post; one that is gone leads somewhere else
    let code = code(at).filter(|_| is(at)).ok_or(if code(url).is_some() { "404 not found" } else { "No video" })?;
    let post = read(html, code).ok_or("This needs a login")?;
    if post.videos.is_empty() { Err("No video".into()) } else { Ok(post) }
}

/// Looks the post up in the data that the page carries. None when it is not in there.
fn read(html: &str, code: &str) -> Option<Post> {
    let mut rest = html;
    while let Some(i) = rest.find("<script type=\"application/json\"") {
        rest = &rest[i..];
        let from = rest.find('>')? + 1;
        let to = from + rest[from..].find("</script>")?;
        let s = &rest[from..to];
        rest = &rest[to..];
        if s.contains(code) && s.contains("video_versions") && let Ok(v) = serde_json::from_str::<Value>(s) && let Some(p) = find(&v, code) {
            let text = p["caption"]["text"].as_str().and_then(|t| t.lines().map(str::trim).find(|l| !l.is_empty()));
            let who = p["user"]["username"].as_str().unwrap_or("someone");
            let mut videos = vec![];
            own(p, &mut videos);
            if videos.is_empty() {
                // the video may belong to the post that this one quotes
                deep(p, &mut videos);
            }
            return Some(Post { code: code.into(), title: text.map_or_else(|| format!("Threads by {who}"), String::from), videos, still: still(p) });
        }
    }
    None
}
fn find<'a>(v: &'a Value, code: &str) -> Option<&'a Value> {
    match v {
        Value::Object(m) => {
            if m.get("code").and_then(Value::as_str) == Some(code) && m.contains_key("video_versions") {
                return Some(v);
            }
            m.values().find_map(|v| find(v, code))
        }
        Value::Array(a) => a.iter().find_map(|v| find(v, code)),
        _ => None,
    }
}
fn own(p: &Value, out: &mut Vec<String>) {
    for m in std::iter::once(p).chain(p["carousel_media"].as_array().into_iter().flatten()) {
        // the same video stands there several times
        let url = m["video_versions"].as_array().and_then(|v| v.iter().max_by_key(|v| (v["width"].as_u64().unwrap_or(0), std::cmp::Reverse(v["type"].as_u64().unwrap_or(0))))).and_then(|v| v["url"].as_str());
        if let Some(u) = url && theirs(u) && !out.iter().any(|o| o == u) {
            out.push(u.into());
        }
    }
}
fn deep(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(m) => {
            if m.contains_key("video_versions") {
                own(v, out);
            }
            m.iter().filter(|(k, _)| *k != "carousel_media").for_each(|(_, v)| deep(v, out));
        }
        Value::Array(a) => a.iter().for_each(|v| deep(v, out)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn which_links() {
        for (u, c) in [("https://www.threads.com/@zuck/post/Dh_Bo-9?x=1", Some("Dh_Bo-9")), ("https://www.threads.net/t/DhBo9/", Some("DhBo9")), ("https://threads.com/@zuck", None), ("https://threads.com/@a/post/", None)] {
            assert!(is(u) && code(u) == c, "{u}");
        }
        assert!(!is("https://threads.com.evil.org/t/a") && !is("https://notthreads.com/t/a") && !is("https://evil.org/?u=https://threads.com/t/a"));
    }

    #[test]
    fn videos_of_a_page() {
        let v = |n: &str| format!(r#"[{{"type":101,"width":720,"url":"https://a.fna.fbcdn.net/{n}.mp4"}},{{"type":102,"width":720,"url":"https://a.fna.fbcdn.net/{n}b.mp4"}}]"#);
        let page = |post: &str| format!(r#"<html><script type="application/json">{{"AAA":1}}</script><script type="application/json" data-x>{{"d":[{{"code":"BBB","video_versions":{},"caption":null}},{post}]}}</script>"#, v("other"));
        let one = read(&page(&format!(r#"{{"code":"AAA","video_versions":{},"image_versions2":{{"candidates":[{{"url":"https://evil.org/a.jpg"}},{{"url":"https://s.cdninstagram.com/a.jpg"}}]}},"caption":{{"text":"\n Raya dah dekat \nlagi"}}}}"#, v("one"))), "AAA").unwrap();
        assert_eq!(one, Post { code: "AAA".into(), title: "Raya dah dekat".into(), videos: vec!["https://a.fna.fbcdn.net/one.mp4".into()], still: Some("https://s.cdninstagram.com/a.jpg".into()) });
        let many = read(&page(&format!(r#"{{"code":"AAA","user":{{"username":"adzim"}},"video_versions":null,"carousel_media":[{{"video_versions":null}},{{"video_versions":{}}},{{"video_versions":{}}}]}}"#, v("x"), v("y"))), "AAA").unwrap();
        assert!(many.videos.len() == 2 && many.title == "Threads by adzim");
        let quote = read(&page(&format!(r#"{{"code":"AAA","video_versions":null,"info":{{"quoted":{{"code":"Q","video_versions":{}}}}}}}"#, v("q"))), "AAA").unwrap();
        assert_eq!(quote.videos, ["https://a.fna.fbcdn.net/q.mp4"]);
        let bad = read(&page(r#"{"code":"AAA","video_versions":[{"url":"https://evil.org/a.mp4"},{"url":"file:///etc/hosts"}]}"#), "AAA").unwrap();
        assert!(bad.videos.is_empty());
        assert!(read(&page("{}"), "AAA").is_none() && read("<script type=\"application/json\">", "AAA").is_none());
    }
}
