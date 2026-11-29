//! Per-site profiles in web browsers: the page shown in the browser's front
//! tab decides which profile applies (a "next" button designated on one
//! site must not be looked for on another).
//!
//! Reading the address takes an accessibility query, so it runs on its own
//! thread, once per second, and only while a known browser is in front.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::platform;
use crate::state::lock;

/// Prefix of the profile id of a website (`site:example.org`).
pub const SITE_PREFIX: &str = "site:";

/// Bundle identifiers (macOS), executable names (Windows) and window classes
/// (Linux) of common browsers.
const BROWSERS: &[&str] = &[
    "com.google.Chrome",
    "com.apple.Safari",
    "org.mozilla.firefox",
    "com.microsoft.edgemac",
    "com.brave.Browser",
    "company.thebrowser.Browser",
    "com.operasoftware.Opera",
    "com.vivaldi.Vivaldi",
    "chrome",
    "msedge",
    "firefox",
    "brave",
    "opera",
    "vivaldi",
];

/// Whether an app id is a web browser's.
pub fn is_browser(app_id: &str) -> bool {
    BROWSERS.iter().any(|b| b.eq_ignore_ascii_case(app_id))
}

/// The site of a web address: its host without `www.`, for http(s) pages.
pub fn site_of(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    // No user name or port.
    let host = host.rsplit('@').next()?.split(':').next()?;
    let host = host.strip_prefix("www.").unwrap_or(host).to_lowercase();
    (!host.is_empty()).then_some(host)
}

/// The profile id of a site.
pub fn profile_id(site: &str) -> String {
    format!("{SITE_PREFIX}{site}")
}

/// Follows the site shown by the browser in front.
pub struct SiteWatcher {
    /// Process id of the browser to watch, 0 to stay idle.
    pid: Arc<AtomicI32>,
    site: Arc<Mutex<Option<String>>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl SiteWatcher {
    pub fn new() -> Self {
        let pid = Arc::new(AtomicI32::new(0));
        let site = Arc::new(Mutex::new(None));
        let running = Arc::new(AtomicBool::new(true));
        let (p, s, r) = (pid.clone(), site.clone(), running.clone());
        let thread = std::thread::Builder::new()
            .name("site".into())
            .spawn(move || {
                while r.load(Ordering::Relaxed) {
                    let target = p.load(Ordering::Relaxed);
                    let found = (target != 0)
                        .then(|| platform::web_page_url(target))
                        .flatten()
                        .and_then(|url| site_of(&url));
                    *lock(&s) = found;
                    std::thread::sleep(Duration::from_secs(1));
                }
            })
            .ok();
        Self {
            pid,
            site,
            running,
            thread,
        }
    }

    /// Watches the browser `pid` (or nothing with `None`).
    pub fn watch(&self, pid: Option<i32>) {
        let pid = pid.unwrap_or(0);
        if self.pid.swap(pid, Ordering::Relaxed) != pid {
            *lock(&self.site) = None;
        }
    }

    /// The site shown in front, if known.
    pub fn current(&self) -> Option<String> {
        lock(&self.site).clone()
    }
}

impl Drop for SiteWatcher {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_site_is_the_host_without_www() {
        assert_eq!(
            site_of("https://www.MangaDex.org/chapter/12?page=3").as_deref(),
            Some("mangadex.org")
        );
        assert_eq!(
            site_of("http://user@reader.example.com:8080/a").as_deref(),
            Some("reader.example.com")
        );
        assert_eq!(site_of("file:///Users/me/book.html"), None);
        assert_eq!(site_of("chrome://newtab/"), None);
    }

    #[test]
    fn browsers_are_recognised() {
        assert!(is_browser("com.google.Chrome"));
        assert!(is_browser("Firefox"));
        assert!(!is_browser("com.apple.Preview"));
    }
}
