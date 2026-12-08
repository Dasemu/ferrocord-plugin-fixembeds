//! Pure link rewriting: no host calls, unit-tested on the native target.
//!
//! Only the host of a recognised post URL is replaced; scheme, path, query
//! and fragment are kept byte for byte. URLs inside code spans / blocks and
//! inside `<...>` (Discord's no-embed syntax) are never touched.

/// A site whose links can be rewritten.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Twitter,
    Instagram,
    TikTok,
    Reddit,
    Bluesky,
    Pixiv,
}

const SITES: [Site; 6] = [
    Site::Twitter,
    Site::Instagram,
    Site::TikTok,
    Site::Reddit,
    Site::Bluesky,
    Site::Pixiv,
];

impl Site {
    fn index(self) -> usize {
        self as usize
    }

    /// Setting key of the on/off switch (also the key prefix of the choice).
    pub fn key(self) -> &'static str {
        match self {
            Site::Twitter => "twitter",
            Site::Instagram => "instagram",
            Site::TikTok => "tiktok",
            Site::Reddit => "reddit",
            Site::Bluesky => "bluesky",
            Site::Pixiv => "pixiv",
        }
    }

    /// The mirrors, the first one is the default.
    pub fn services(self) -> &'static [&'static str] {
        match self {
            Site::Twitter => &["fxtwitter.com", "fixupx.com", "vxtwitter.com"],
            Site::Instagram => &["ddinstagram.com", "instagramez.com"],
            Site::TikTok => &["tnktok.com", "vxtiktok.com"],
            Site::Reddit => &["rxddit.com", "vxreddit.com"],
            Site::Bluesky => &["fxbsky.app"],
            Site::Pixiv => &["phixiv.net"],
        }
    }

    /// Original hosts (lowercase) this site is recognised on.
    fn hosts(self) -> &'static [&'static str] {
        match self {
            Site::Twitter => &[
                "x.com",
                "www.x.com",
                "mobile.x.com",
                "twitter.com",
                "www.twitter.com",
                "mobile.twitter.com",
            ],
            Site::Instagram => &["instagram.com", "www.instagram.com"],
            Site::TikTok => &["tiktok.com", "www.tiktok.com", "m.tiktok.com"],
            Site::Reddit => &[
                "reddit.com",
                "www.reddit.com",
                "old.reddit.com",
                "new.reddit.com",
                "np.reddit.com",
                "m.reddit.com",
            ],
            Site::Bluesky => &["bsky.app", "www.bsky.app"],
            Site::Pixiv => &["pixiv.net", "www.pixiv.net"],
        }
    }

    /// Is `segs` (path split on `/`, empty segments dropped) a post path?
    fn path_ok(self, s: &[&str]) -> bool {
        let digits = |x: &str| x.starts_with(|c: char| c.is_ascii_digit());
        let named = |x: &str| !x.is_empty();
        match self {
            Site::Twitter => {
                (s.len() >= 3
                    && named(s[0])
                    && matches!(s[1], "status" | "statuses")
                    && digits(s[2]))
                    || (s.len() >= 4
                        && s[0] == "i"
                        && s[1] == "web"
                        && s[2] == "status"
                        && digits(s[3]))
            }
            Site::Instagram => {
                let kind = |x: &str| matches!(x, "p" | "reel" | "tv");
                (s.len() >= 2 && kind(s[0]) && named(s[1]))
                    || (s.len() >= 3 && kind(s[1]) && named(s[2]))
            }
            Site::TikTok => {
                s.len() >= 3
                    && s[0].starts_with('@')
                    && s[0].len() > 1
                    && matches!(s[1], "video" | "photo")
                    && digits(s[2])
            }
            Site::Reddit => {
                s.len() >= 4
                    && matches!(s[0], "r" | "user" | "u")
                    && named(s[1])
                    && matches!(s[2], "comments" | "s")
                    && named(s[3])
            }
            Site::Bluesky => {
                s.len() >= 4 && s[0] == "profile" && named(s[1]) && s[2] == "post" && named(s[3])
            }
            Site::Pixiv => {
                (s.len() >= 2 && s[0] == "artworks" && digits(s[1]))
                    || (s.len() >= 3
                        && (2..=5).contains(&s[0].len())
                        && s[0].chars().all(|c| c.is_ascii_lowercase() || c == '-')
                        && s[1] == "artworks"
                        && digits(s[2]))
            }
        }
    }
}

/// Settings of the rewriter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub enabled: bool,
    pub only_link: bool,
    /// Show a toast after a send that rewrote links.
    pub notice: bool,
    on: [bool; 6],
    service: [usize; 6],
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            only_link: false,
            notice: true,
            on: [true; 6],
            service: [0; 6],
        }
    }
}

impl Config {
    /// Applies a boolean setting by key; unknown keys are ignored.
    pub fn set_bool(&mut self, key: &str, v: bool) {
        match key {
            "enabled" => self.enabled = v,
            "only_link" => self.only_link = v,
            "notice" => self.notice = v,
            _ => {
                if let Some(s) = SITES.iter().find(|s| s.key() == key) {
                    self.on[s.index()] = v;
                }
            }
        }
    }

    /// Applies a choice setting (`<site>_service`); unknown values fall
    /// back to the site's default mirror.
    pub fn set_str(&mut self, key: &str, v: &str) {
        let Some(base) = key.strip_suffix("_service") else {
            return;
        };
        if let Some(s) = SITES.iter().find(|s| s.key() == base) {
            self.service[s.index()] = s.services().iter().position(|x| *x == v).unwrap_or(0);
        }
    }

    fn target(&self, s: Site) -> &'static str {
        s.services()[self.service[s.index()]]
    }

    fn site_on(&self, s: Site) -> bool {
        self.on[s.index()]
    }
}

/// One rewritable link found in a text (byte offsets).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Hit {
    /// Start of the URL (`http`).
    start: usize,
    host: (usize, usize),
    /// End of the URL, without trailing punctuation.
    end: usize,
    new_host: &'static str,
}

fn starts_with_ci(b: &[u8], i: usize, pat: &str) -> bool {
    b.len() >= i + pat.len() && b[i..i + pat.len()].eq_ignore_ascii_case(pat.as_bytes())
}

/// Length of the scheme prefix (`http://` / `https://`) at `i`, if any.
fn scheme_len(b: &[u8], i: usize) -> Option<usize> {
    if starts_with_ci(b, i, "https://") {
        Some(8)
    } else if starts_with_ci(b, i, "http://") {
        Some(7)
    } else {
        None
    }
}

/// Where a raw URL token that begins at `start` ends (whitespace, `<`, `>`),
/// then trailing punctuation is trimmed.
fn url_end(text: &str, start: usize) -> usize {
    let b = text.as_bytes();
    let mut e = start;
    while e < b.len() && !b[e].is_ascii_whitespace() && b[e] != b'<' && b[e] != b'>' {
        e += 1;
    }
    loop {
        let t = &text[start..e];
        let Some(c) = t.chars().next_back() else {
            break;
        };
        let strip = match c {
            '.' | ',' | ';' | ':' | '!' | '?' | '*' | '_' | '~' | '|' | '\'' | '"' | ']' | '`' => {
                true
            }
            ')' => t.matches(')').count() > t.matches('(').count(),
            _ => false,
        };
        if !strip {
            break;
        }
        e -= c.len_utf8();
    }
    e
}

/// Classifies `url` (a whole URL, no trailing junk) against the sites.
fn classify(url: &str, scheme: usize, cfg: &Config) -> Option<(Site, (usize, usize))> {
    let rest = &url[scheme..];
    let auth_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..auth_end];
    if authority.contains(['@', ':']) {
        return None;
    }
    let host = authority.to_ascii_lowercase();
    let site = SITES
        .iter()
        .copied()
        .find(|s| s.hosts().contains(&host.as_str()))?;
    if !cfg.site_on(site) {
        return None;
    }
    let after = &rest[auth_end..];
    let path_end = after.find(['?', '#']).unwrap_or(after.len());
    let path = &after[..path_end];
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    site.path_ok(&segs)
        .then_some((site, (scheme, scheme + auth_end)))
}

/// Finds every rewritable link outside code and `<...>`.
fn scan(text: &str, cfg: &Config) -> Vec<Hit> {
    let b = text.as_bytes();
    let mut hits = Vec::new();
    let mut i = 0;
    let mut fence = false;
    while i < b.len() {
        match b[i] {
            b'\\' => {
                i += 2;
                continue;
            }
            b'`' => {
                let mut n = 0;
                while i + n < b.len() && b[i + n] == b'`' {
                    n += 1;
                }
                if fence {
                    if n >= 3 {
                        fence = false;
                    }
                    i += n;
                } else if n >= 3 {
                    fence = true;
                    i += n;
                } else {
                    // Inline span: closes at the next run of the same length.
                    let mut j = i + n;
                    let mut close = None;
                    while j < b.len() {
                        if b[j] == b'`' {
                            let mut m = 0;
                            while j + m < b.len() && b[j + m] == b'`' {
                                m += 1;
                            }
                            if m == n {
                                close = Some(j + m);
                                break;
                            }
                            j += m;
                        } else {
                            j += 1;
                        }
                    }
                    // An unclosed backtick is plain text.
                    i = close.unwrap_or(i + n);
                }
                continue;
            }
            _ if fence => {}
            b'<' if scheme_len(b, i + 1).is_some() => {
                // `<url>`: Discord's no-embed form, leave it alone.
                let mut j = i + 1;
                while j < b.len() && !b[j].is_ascii_whitespace() && b[j] != b'>' {
                    j += 1;
                }
                if j < b.len() && b[j] == b'>' {
                    i = j + 1;
                    continue;
                }
            }
            b'h' | b'H' => {
                let boundary = i == 0 || !b[i - 1].is_ascii_alphanumeric();
                if let (true, Some(sl)) = (boundary, scheme_len(b, i)) {
                    let end = url_end(text, i);
                    if let Some((site, (hs, he))) = classify(&text[i..end], sl, cfg) {
                        hits.push(Hit {
                            start: i,
                            host: (i + hs, i + he),
                            end,
                            new_host: cfg.target(site),
                        });
                    }
                    i = end.max(i + 1);
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }
    hits
}

/// True when the text is nothing but whitespace-separated http(s) links.
fn only_links(text: &str) -> bool {
    let mut any = false;
    for tok in text.split_whitespace() {
        if scheme_len(tok.as_bytes(), 0).is_none() {
            return false;
        }
        any = true;
    }
    any
}

/// Rewrites outgoing `text`; `None` when nothing changes.
pub fn rewrite(text: &str, cfg: &Config) -> Option<String> {
    rewrite_counted(text, cfg).map(|(t, _)| t)
}

/// Like [`rewrite`], also returning how many links were rewritten.
pub fn rewrite_counted(text: &str, cfg: &Config) -> Option<(String, usize)> {
    if !cfg.enabled || (cfg.only_link && !only_links(text)) {
        return None;
    }
    let hits = scan(text, cfg);
    let n = hits.len();
    splice(text, &hits).map(|t| (t, n))
}

fn splice(text: &str, hits: &[Hit]) -> Option<String> {
    if hits.is_empty() {
        return None;
    }
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for h in hits {
        out.push_str(&text[last..h.host.0]);
        out.push_str(h.new_host);
        last = h.host.1;
    }
    out.push_str(&text[last..]);
    Some(out)
}

/// The fixed form of every rewritable link of a received message, in
/// order (the master switch and "only link" do not apply: the user asked).
pub fn fixed_links(text: &str, cfg: &Config) -> Vec<String> {
    scan(text, cfg)
        .into_iter()
        .map(|h| {
            format!(
                "{}{}{}",
                &text[h.start..h.host.0],
                h.new_host,
                &text[h.host.1..h.end]
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(t: &str) -> Option<String> {
        rewrite(t, &Config::default())
    }

    #[test]
    fn twitter_x_and_twitter_hosts() {
        assert_eq!(
            fx("https://x.com/u/status/123").as_deref(),
            Some("https://fxtwitter.com/u/status/123")
        );
        assert_eq!(
            fx("https://twitter.com/u/status/123").as_deref(),
            Some("https://fxtwitter.com/u/status/123")
        );
        assert_eq!(
            fx("https://www.twitter.com/u/status/123").as_deref(),
            Some("https://fxtwitter.com/u/status/123")
        );
        assert_eq!(
            fx("https://mobile.twitter.com/u/status/1").as_deref(),
            Some("https://fxtwitter.com/u/status/1")
        );
    }

    #[test]
    fn twitter_keeps_query_and_fragment() {
        assert_eq!(
            fx("https://x.com/u/status/1?s=20&t=abc#frag").as_deref(),
            Some("https://fxtwitter.com/u/status/1?s=20&t=abc#frag")
        );
    }

    #[test]
    fn twitter_i_status_and_web_status() {
        assert_eq!(
            fx("https://x.com/i/status/55").as_deref(),
            Some("https://fxtwitter.com/i/status/55")
        );
        assert_eq!(
            fx("https://x.com/i/web/status/55").as_deref(),
            Some("https://fxtwitter.com/i/web/status/55")
        );
    }

    #[test]
    fn twitter_non_status_untouched() {
        assert_eq!(fx("https://x.com/u"), None);
        assert_eq!(fx("https://x.com/home"), None);
        assert_eq!(fx("https://x.com/u/status/"), None);
        assert_eq!(fx("https://x.com/u/likes"), None);
    }

    #[test]
    fn twitter_services() {
        let mut c = Config::default();
        c.set_str("twitter_service", "fixupx.com");
        assert_eq!(
            rewrite("https://x.com/u/status/1", &c).as_deref(),
            Some("https://fixupx.com/u/status/1")
        );
        c.set_str("twitter_service", "vxtwitter.com");
        assert_eq!(
            rewrite("https://x.com/u/status/1", &c).as_deref(),
            Some("https://vxtwitter.com/u/status/1")
        );
        c.set_str("twitter_service", "bogus.example");
        assert_eq!(
            rewrite("https://x.com/u/status/1", &c).as_deref(),
            Some("https://fxtwitter.com/u/status/1")
        );
    }

    #[test]
    fn instagram_paths() {
        assert_eq!(
            fx("https://www.instagram.com/p/Cxyz/").as_deref(),
            Some("https://ddinstagram.com/p/Cxyz/")
        );
        assert_eq!(
            fx("https://instagram.com/reel/Cxyz/?igsh=1").as_deref(),
            Some("https://ddinstagram.com/reel/Cxyz/?igsh=1")
        );
        assert_eq!(
            fx("https://instagram.com/tv/Cxyz").as_deref(),
            Some("https://ddinstagram.com/tv/Cxyz")
        );
        assert_eq!(
            fx("https://instagram.com/someone/p/Cxyz").as_deref(),
            Some("https://ddinstagram.com/someone/p/Cxyz")
        );
        assert_eq!(fx("https://instagram.com/someone"), None);
        assert_eq!(fx("https://instagram.com/reels/"), None);
    }

    #[test]
    fn instagram_alt_service() {
        let mut c = Config::default();
        c.set_str("instagram_service", "instagramez.com");
        assert_eq!(
            rewrite("https://instagram.com/p/A", &c).as_deref(),
            Some("https://instagramez.com/p/A")
        );
    }

    #[test]
    fn tiktok_video_and_photo() {
        assert_eq!(
            fx("https://www.tiktok.com/@user/video/7123456").as_deref(),
            Some("https://tnktok.com/@user/video/7123456")
        );
        assert_eq!(
            fx("https://tiktok.com/@user/photo/7123456?lang=en").as_deref(),
            Some("https://tnktok.com/@user/photo/7123456?lang=en")
        );
        assert_eq!(fx("https://tiktok.com/@user"), None);
        assert_eq!(fx("https://tiktok.com/@/video/1"), None);
        let mut c = Config::default();
        c.set_str("tiktok_service", "vxtiktok.com");
        assert_eq!(
            rewrite("https://tiktok.com/@u/video/1", &c).as_deref(),
            Some("https://vxtiktok.com/@u/video/1")
        );
    }

    #[test]
    fn reddit_posts() {
        assert_eq!(
            fx("https://www.reddit.com/r/rust/comments/abc/title/").as_deref(),
            Some("https://rxddit.com/r/rust/comments/abc/title/")
        );
        assert_eq!(
            fx("https://old.reddit.com/r/rust/comments/abc").as_deref(),
            Some("https://rxddit.com/r/rust/comments/abc")
        );
        assert_eq!(
            fx("https://reddit.com/r/rust/s/AbCd").as_deref(),
            Some("https://rxddit.com/r/rust/s/AbCd")
        );
        assert_eq!(
            fx("https://reddit.com/user/me/comments/abc/t").as_deref(),
            Some("https://rxddit.com/user/me/comments/abc/t")
        );
        assert_eq!(fx("https://reddit.com/r/rust"), None);
        assert_eq!(fx("https://reddit.com/r/rust/"), None);
        let mut c = Config::default();
        c.set_str("reddit_service", "vxreddit.com");
        assert_eq!(
            rewrite("https://reddit.com/r/a/comments/b", &c).as_deref(),
            Some("https://vxreddit.com/r/a/comments/b")
        );
    }

    #[test]
    fn bluesky_and_pixiv() {
        assert_eq!(
            fx("https://bsky.app/profile/a.bsky.social/post/3k").as_deref(),
            Some("https://fxbsky.app/profile/a.bsky.social/post/3k")
        );
        assert_eq!(fx("https://bsky.app/profile/a.bsky.social"), None);
        assert_eq!(
            fx("https://www.pixiv.net/artworks/123456").as_deref(),
            Some("https://phixiv.net/artworks/123456")
        );
        assert_eq!(
            fx("https://www.pixiv.net/en/artworks/123456").as_deref(),
            Some("https://phixiv.net/en/artworks/123456")
        );
        assert_eq!(fx("https://www.pixiv.net/users/1"), None);
    }

    #[test]
    fn surrounding_text_is_kept() {
        assert_eq!(
            fx("look at this https://x.com/u/status/1 wow, and https://instagram.com/p/A!")
                .as_deref(),
            Some(
                "look at this https://fxtwitter.com/u/status/1 wow, and https://ddinstagram.com/p/A!"
            )
        );
    }

    #[test]
    fn multiple_links_and_lines() {
        assert_eq!(
            fx("https://x.com/a/status/1\nhttps://x.com/b/status/2").as_deref(),
            Some("https://fxtwitter.com/a/status/1\nhttps://fxtwitter.com/b/status/2")
        );
    }

    #[test]
    fn skips_inline_code() {
        assert_eq!(fx("`https://x.com/u/status/1`"), None);
        assert_eq!(fx("use ``https://x.com/u/status/1`` here"), None);
        assert_eq!(
            fx("`code` https://x.com/u/status/1").as_deref(),
            Some("`code` https://fxtwitter.com/u/status/1")
        );
    }

    #[test]
    fn skips_code_blocks() {
        assert_eq!(fx("```\nhttps://x.com/u/status/1\n```"), None);
        assert_eq!(
            fx("```\nhttps://x.com/u/status/1\n```\nhttps://x.com/u/status/2").as_deref(),
            Some("```\nhttps://x.com/u/status/1\n```\nhttps://fxtwitter.com/u/status/2")
        );
    }

    #[test]
    fn unclosed_backtick_is_plain_text() {
        assert_eq!(
            fx("it` https://x.com/u/status/1").as_deref(),
            Some("it` https://fxtwitter.com/u/status/1")
        );
    }

    #[test]
    fn skips_no_embed_brackets() {
        assert_eq!(fx("<https://x.com/u/status/1>"), None);
        assert_eq!(
            fx("<https://x.com/u/status/1> https://x.com/u/status/2").as_deref(),
            Some("<https://x.com/u/status/1> https://fxtwitter.com/u/status/2")
        );
        assert_eq!(fx("[post](<https://x.com/u/status/1>)"), None);
    }

    #[test]
    fn markdown_link_target_is_rewritten() {
        assert_eq!(
            fx("[post](https://x.com/u/status/1)").as_deref(),
            Some("[post](https://fxtwitter.com/u/status/1)")
        );
    }

    #[test]
    fn spoilers_and_emphasis() {
        assert_eq!(
            fx("||https://x.com/u/status/1||").as_deref(),
            Some("||https://fxtwitter.com/u/status/1||")
        );
    }

    #[test]
    fn already_fixed_domains_are_skipped() {
        for u in [
            "https://fxtwitter.com/u/status/1",
            "https://fixupx.com/u/status/1",
            "https://vxtwitter.com/u/status/1",
            "https://ddinstagram.com/p/A",
            "https://tnktok.com/@u/video/1",
            "https://rxddit.com/r/a/comments/b",
            "https://fxbsky.app/profile/a/post/b",
            "https://phixiv.net/artworks/1",
        ] {
            assert_eq!(fx(u), None, "{u}");
        }
    }

    #[test]
    fn lookalike_hosts_are_skipped() {
        assert_eq!(fx("https://notx.com/u/status/1"), None);
        assert_eq!(fx("https://x.com.evil.example/u/status/1"), None);
        assert_eq!(
            fx("https://evil.example/https://x.com/u/status/1").as_deref(),
            None
        );
        assert_eq!(fx("https://user@x.com/u/status/1"), None);
        assert_eq!(fx("https://x.com:8080/u/status/1"), None);
    }

    #[test]
    fn scheme_and_host_case() {
        assert_eq!(
            fx("HTTPS://X.COM/u/status/1").as_deref(),
            Some("HTTPS://fxtwitter.com/u/status/1")
        );
        assert_eq!(
            fx("http://twitter.com/u/status/1").as_deref(),
            Some("http://fxtwitter.com/u/status/1")
        );
    }

    #[test]
    fn word_before_scheme_is_not_a_link() {
        assert_eq!(fx("xhttps://x.com/u/status/1"), None);
    }

    #[test]
    fn master_switch() {
        let mut c = Config::default();
        c.set_bool("enabled", false);
        assert_eq!(rewrite("https://x.com/u/status/1", &c), None);
    }

    #[test]
    fn per_site_switch() {
        let mut c = Config::default();
        c.set_bool("twitter", false);
        assert_eq!(rewrite("https://x.com/u/status/1", &c), None);
        assert_eq!(
            rewrite(
                "https://x.com/u/status/1 https://bsky.app/profile/a/post/b",
                &c
            )
            .as_deref(),
            Some("https://x.com/u/status/1 https://fxbsky.app/profile/a/post/b")
        );
    }

    #[test]
    fn only_link_mode() {
        let mut c = Config::default();
        c.set_bool("only_link", true);
        assert_eq!(
            rewrite("https://x.com/u/status/1", &c).as_deref(),
            Some("https://fxtwitter.com/u/status/1")
        );
        assert_eq!(
            rewrite("  https://x.com/u/status/1\n", &c).as_deref(),
            Some("  https://fxtwitter.com/u/status/1\n")
        );
        assert_eq!(rewrite("look https://x.com/u/status/1", &c), None);
        assert_eq!(rewrite("https://x.com/u/status/1 lol", &c), None);
        assert_eq!(
            rewrite("https://x.com/a/status/1 https://x.com/b/status/2", &c).as_deref(),
            Some("https://fxtwitter.com/a/status/1 https://fxtwitter.com/b/status/2")
        );
    }

    #[test]
    fn plain_text_and_empty() {
        assert_eq!(fx(""), None);
        assert_eq!(fx("hello world"), None);
        assert_eq!(fx("https://example.com/a"), None);
    }

    #[test]
    fn unicode_text_is_safe() {
        assert_eq!(
            fx("mira 😀 https://x.com/u/status/1 ñandú").as_deref(),
            Some("mira 😀 https://fxtwitter.com/u/status/1 ñandú")
        );
        assert_eq!(
            fx("`😀` https://x.com/ü/status/1").as_deref(),
            Some("`😀` https://fxtwitter.com/ü/status/1")
        );
    }

    #[test]
    fn escaped_backtick_does_not_open_code() {
        assert_eq!(
            fx("\\`https://x.com/u/status/1").as_deref(),
            Some("\\`https://fxtwitter.com/u/status/1")
        );
    }

    #[test]
    fn fixed_links_for_the_menu_action() {
        let c = Config::default();
        assert_eq!(
            fixed_links(
                "a https://x.com/u/status/1. b <https://x.com/u/status/2> `https://x.com/u/status/3`",
                &c
            ),
            vec!["https://fxtwitter.com/u/status/1".to_string()]
        );
        assert!(fixed_links("no links", &c).is_empty());
    }

    #[test]
    fn fixed_links_ignore_master_and_only_link() {
        let mut c = Config::default();
        c.set_bool("enabled", false);
        c.set_bool("only_link", true);
        assert_eq!(
            fixed_links("see https://x.com/u/status/1", &c),
            vec!["https://fxtwitter.com/u/status/1".to_string()]
        );
    }

    #[test]
    fn trailing_paren_balance() {
        let c = Config::default();
        assert_eq!(
            fixed_links("(https://x.com/u/status/1)", &c),
            vec!["https://fxtwitter.com/u/status/1".to_string()]
        );
    }

    #[test]
    fn manifest_lists_every_mirror_and_key() {
        let m = include_str!("../plugin.toml");
        for s in SITES {
            assert!(m.contains(&format!("key = \"{}\"", s.key())), "{:?}", s);
            if s.services().len() > 1 {
                for svc in s.services() {
                    assert!(m.contains(&format!("\"{svc}\"")), "{svc}");
                }
                assert!(m.contains(&format!("key = \"{}_service\"", s.key())));
            }
        }
    }
}
