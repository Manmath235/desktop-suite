//! The Tools tab: ChatGPT, Claude and Notion a click away, and whatever else
//! the user puts there (#27): any app on this PC, or a website. A tile only
//! opens the page or starts the app (the built-in ones: their app when it is
//! on this PC); nothing is sent to them.

pub mod panel;

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::config::{AiApp, AiCfg};
use crate::settings::edit::toml_string;
use crate::taskbar::pins::valid_app_id;
use crate::ui::brand::Brand;

#[derive(Clone, Copy)]
pub struct Link {
    /// How `ai.hidden` names it.
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    pub brand: Brand,
}

const fn link(id: &'static str, name: &'static str, brand: Brand, url: &'static str) -> Link {
    Link { id, name, url, brand }
}

pub const LINKS: [Link; 3] = [
    link("chatgpt", "ChatGPT", Brand::ChatGpt, "https://chatgpt.com/"),
    link("claude", "Claude", Brand::Claude, "https://claude.ai/"),
    link("notion", "Notion", Brand::Notion, "https://www.notion.so/"),
];

/// Sites whose name and logo are known, for when one is added.
const KNOWN: [(&str, &str, Brand); 16] = [
    ("chatgpt.com", "ChatGPT", Brand::ChatGpt),
    ("claude.ai", "Claude", Brand::Claude),
    ("notion.so", "Notion", Brand::Notion),
    ("notion.com", "Notion", Brand::Notion),
    ("gemini.google.com", "Gemini", Brand::Gemini),
    ("perplexity.ai", "Perplexity", Brand::Perplexity),
    ("copilot.microsoft.com", "Copilot", Brand::Copilot),
    ("grok.com", "Grok", Brand::Grok),
    ("chat.deepseek.com", "DeepSeek", Brand::DeepSeek),
    ("meta.ai", "Meta AI", Brand::MetaAi),
    ("chat.mistral.ai", "Mistral", Brand::Mistral),
    ("chat.qwen.ai", "Qwen", Brand::Qwen),
    ("kimi.com", "Kimi", Brand::Kimi),
    ("notebooklm.google.com", "NotebookLM", Brand::NotebookLm),
    ("poe.com", "Poe", Brand::Poe),
    ("huggingface.co", "Hugging Face", Brand::HuggingFace),
];

fn known(url: &str) -> Option<(&'static str, Brand)> {
    let host = site_host(url)?.to_ascii_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    KNOWN.iter().find(|k| k.0 == host).map(|k| (k.1, k.2))
}

/// The most tiles the tab has room for: three rows of seven.
pub const MAX_TILES: usize = 21;

/// The longest name an added tile keeps.
pub(crate) const MAX_NAME: usize = 24;

/// What a tile shows above its name.
#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    Brand(Brand),
    /// The app's own icon, read from this.
    App(String),
    /// A website the user added.
    Site,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    /// Stable key in `ai.order` (`Link::id` or `app:<target>`).
    pub key: String,
    pub name: String,
    pub target: String,
    pub face: Face,
}

/// Key used for something the user added in `ai.order`.
pub fn app_order_key(target: &str) -> String {
    format!("app:{}", target.trim().to_ascii_lowercase())
}

/// One of them in display order (built-in or user-added).
#[derive(Clone, Copy)]
pub enum Entry<'a> {
    BuiltIn(&'static Link),
    Own(usize, &'a AiApp),
}

impl Entry<'_> {
    pub fn order_key(&self) -> String {
        match self {
            Entry::BuiltIn(link) => link.id.to_string(),
            Entry::Own(_, app) => app_order_key(&app.target),
        }
    }
}

/// All built-in and user-added ones in `cfg.order`, with unlisted
/// built-in ones next and unlisted added ones last.
pub fn ordered_entries(cfg: &AiCfg) -> Vec<Entry<'_>> {
    let mut all: Vec<(usize, Entry<'_>)> = Vec::with_capacity(LINKS.len() + cfg.apps.len());
    for (index, link) in LINKS.iter().enumerate() {
        all.push((index, Entry::BuiltIn(link)));
    }
    for (index, app) in cfg.apps.iter().enumerate() {
        all.push((LINKS.len() + index, Entry::Own(index, app)));
    }
    all.sort_by_key(|(default_index, entry)| {
        let key = entry.order_key();
        let pos = cfg.order.iter().position(|saved| saved.eq_ignore_ascii_case(&key)).unwrap_or(usize::MAX);
        (pos, *default_index)
    });
    all.into_iter().map(|(_, entry)| entry).collect()
}

/// `saved` with the keys in `shown` placed in that order; keys not currently
/// shown (hidden or removed) stay where they were.
pub fn reordered(saved: &[String], shown: &[String]) -> Vec<String> {
    let mut next = shown.iter().cloned();
    let mut seen: Vec<String> = Vec::with_capacity(saved.len());
    let mut out = Vec::with_capacity(saved.len().max(shown.len()));
    for key in saved {
        if seen.iter().any(|prior| prior.eq_ignore_ascii_case(key)) {
            continue;
        }
        seen.push(key.clone());
        if shown.iter().any(|shown_key| shown_key.eq_ignore_ascii_case(key)) {
            out.extend(next.next());
        } else {
            out.push(key.clone());
        }
    }
    out.extend(next);
    out
}

fn link_tile(link: &Link) -> Tile {
    Tile { key: link.id.into(), name: link.name.into(), target: link.url.into(), face: Face::Brand(link.brand) }
}

fn app_tile(app: &AiApp) -> Tile {
    Tile {
        key: app_order_key(&app.target),
        name: app.name.chars().take(MAX_NAME).collect(),
        target: app.target.clone(),
        face: match known(&app.target) {
            Some((_, brand)) => Face::Brand(brand),
            None if is_site(&app.target) => Face::Site,
            None => Face::App(app.target.clone()),
        },
    }
}

/// The tiles the Tools tab shows: built-in ones not hidden and added ones that
/// can be opened, in `cfg.order`, as many as there is room for.
pub fn tiles(cfg: &AiCfg) -> Vec<Tile> {
    ordered_entries(cfg)
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::BuiltIn(link) if !is_hidden(cfg, link.id) => Some(link_tile(link)),
            Entry::Own(_, app) if opens(&app.target) => Some(app_tile(app)),
            _ => None,
        })
        .take(MAX_TILES)
        .collect()
}

pub fn is_hidden(cfg: &AiCfg, id: &str) -> bool {
    cfg.hidden.iter().any(|h| h == id)
}

/// Whether the tab has room for one more.
pub fn has_room(cfg: &AiCfg) -> bool {
    tiles(cfg).len() < MAX_TILES
}

pub fn is_site(target: &str) -> bool {
    let t = target.to_ascii_lowercase();
    (t.starts_with("https://") || t.starts_with("http://")) && site_host(target).is_some()
}

/// Whether `target` is something a tile may open: a web page, a Start app
/// or a program file. Anything else in the config is left out.
pub fn opens(target: &str) -> bool {
    if is_site(target) {
        return true;
    }
    if let Some(id) = target.strip_prefix(APPS_FOLDER) {
        return valid_app_id(id);
    }
    is_program_path(target)
}

const APPS_FOLDER: &str = r"shell:AppsFolder\";

/// A full path (`C:\…`) to a program or a shortcut.
fn is_program_path(t: &str) -> bool {
    let b = t.as_bytes();
    let lower = t.to_ascii_lowercase();
    b.len() > 3 && b[0].is_ascii_alphabetic() && &t[1..3] == ":\\" && (lower.ends_with(".exe") || lower.ends_with(".lnk")) && !t.contains('"')
}

/// The host of an `http(s)://` link, when it looks like one.
fn site_host(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next()?.split(':').next()?;
    let ok = host.contains('.') && !host.starts_with('.') && host.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-');
    ok.then_some(host)
}

/// A site's name from its host: "chat.mistral.ai" is "Mistral".
fn site_name(host: &str) -> String {
    let labels: Vec<&str> = host.split('.').collect();
    let main = labels.len().checked_sub(2).map_or(labels[0], |i| labels[i]);
    let mut c = main.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// What "Paste link" adds: a web page's link, or the path of a program or
/// shortcut on this PC (Explorer's "Copy as path" puts quotes around it).
pub fn from_paste(text: &str) -> Option<AiApp> {
    let t = text.trim().trim_matches('"').trim();
    if t.contains(['\r', '\n']) {
        return None;
    }
    if is_site(t) {
        let name = known(t).map_or_else(|| site_name(site_host(t).unwrap_or_default()), |k| k.0.to_string());
        return Some(AiApp { name, target: t.to_string() });
    }
    if !is_program_path(t) || !std::path::Path::new(t).is_file() {
        return None;
    }
    let name = std::path::Path::new(t).file_stem()?.to_string_lossy().chars().take(MAX_NAME).collect();
    Some(AiApp { name, target: t.to_string() })
}

/// What is typed into the tab's own field: as pasted, and a site's address may
/// go without its "https://".
pub fn from_typed(text: &str) -> Option<AiApp> {
    let t = text.trim();
    from_paste(t).or_else(|| (!t.contains("://") && !t.contains(char::is_whitespace) && !t.contains('\\')).then(|| from_paste(&format!("https://{t}")))?)
}

/// The app on this PC (its id) that is the assistant `name`, among those Start
/// lists. A web page a browser keeps as an app counts, but after a real one.
pub fn installed<'a>(name: &str, apps: &'a [(String, String)]) -> Option<&'a str> {
    let web = |id: &str| id.contains("_crx_") || id.to_ascii_lowercase().starts_with("msedge");
    let mut same: Vec<&str> = apps.iter().filter(|(n, id)| n.trim().eq_ignore_ascii_case(name) && valid_app_id(id)).map(|(_, id)| id.as_str()).collect();
    same.sort_by_key(|id| web(id));
    same.first().copied()
}

/// The apps Start lists (name, AppUserModelID), and when they were read.
static APPS: Mutex<Option<(Instant, Vec<(String, String)>)>> = Mutex::new(None);
static READING: AtomicBool = AtomicBool::new(false);
/// Opening the tab again within this doesn't look again.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

fn read_apps() {
    let list = crate::search::shell::app_list();
    if let Ok(mut a) = APPS.lock() {
        *a = Some((Instant::now(), list));
    }
}

/// Runs `f` on what was read last; None before that.
fn with_apps<R>(f: impl FnOnce(&[(String, String)]) -> R) -> Option<R> {
    APPS.lock().ok()?.as_ref().map(|(_, list)| f(list))
}

/// Runs `f` in the background with COM: listing the apps takes Windows most
/// of a second.
fn aside(f: impl FnOnce() + Send + 'static) {
    crate::net::spawn("tools", move || {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        f();
        if com {
            unsafe { CoUninitialize() };
        }
    });
}

/// The tab or its settings open: reads the apps, so that neither a click nor
/// adding one waits for it. `done` runs on that thread, only when it had to.
pub fn look_ahead(done: impl FnOnce() + Send + 'static) {
    let fresh = APPS.lock().is_ok_and(|a| a.as_ref().is_some_and(|(at, _)| at.elapsed() < LOOK_AGAIN));
    if fresh || READING.swap(true, Ordering::SeqCst) {
        return;
    }
    aside(|| {
        read_apps();
        READING.store(false, Ordering::SeqCst);
        done();
    });
}

/// Whether the apps are being read just now.
pub fn looking() -> bool {
    READING.load(Ordering::SeqCst)
}

/// Opens a built-in one: its app when it is on this PC, else its page (also
/// when the app doesn't start: it may have been removed).
pub fn open_link(link: &'static Link) {
    aside(move || {
        let app = || with_apps(|apps| installed(link.name, apps).map(str::to_string));
        let app = app().unwrap_or_else(|| {
            read_apps();
            app().flatten()
        });
        if !app.is_some_and(|id| crate::taskbar::pins::launch_app(&id)) {
            crate::controls::system::open(link.url);
        }
    });
}

/// Apps people work with all day, as whole words in their names: these are
/// offered before the rest.
const LIKELY: [&str; 34] = [
    "chatgpt", "claude", "copilot", "gemini", "perplexity", "deepseek", "grok", "lm studio", "ollama", "cursor", "slack", "teams",
    "zoom", "whatsapp", "telegram", "discord", "outlook", "gmail", "word", "excel", "powerpoint", "onenote", "obsidian", "trello",
    "jira", "asana", "linear", "clickup", "figma", "canva", "visual studio code", "github desktop", "postman", "docker desktop",
];

fn is_likely(name: &str) -> bool {
    let n = name.to_lowercase();
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    LIKELY.iter().any(|w| {
        n.match_indices(w).any(|(i, _)| edge(n[..i].chars().next_back()) && edge(n[i + w.len()..].chars().next()))
    })
}

/// The apps (name, AppUserModelID) Windows lists that the tab doesn't have
/// yet: the likely ones first, then the rest, each by name.
fn found(apps: &[(String, String)], cfg: &AiCfg) -> Vec<AiApp> {
    let mut out: Vec<AiApp> = apps
        .iter()
        .filter(|(name, id)| !name.trim().is_empty() && valid_app_id(id) && !name.to_lowercase().contains("uninstall"))
        // Those tiles open these already.
        .filter(|(name, _)| !LINKS.iter().any(|l| l.name.eq_ignore_ascii_case(name.trim())))
        .map(|(name, id)| AiApp { name: name.trim().chars().take(MAX_NAME).collect(), target: format!("{APPS_FOLDER}{id}") })
        .filter(|a| !cfg.apps.iter().any(|b| b.target.eq_ignore_ascii_case(&a.target)))
        .collect();
    out.sort_by_cached_key(|a| (!is_likely(&a.name), a.name.to_lowercase()));
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
}

/// The apps on this PC that can be added; None until they were read.
pub fn to_add(cfg: &AiCfg) -> Option<Vec<AiApp>> {
    with_apps(|apps| found(apps, cfg))
}

/// What fits the words typed so far, at most `most`: names that start with
/// them, then those with a word that does. Built-in ones taken away are found
/// again like this.
pub fn matching(cfg: &AiCfg, apps: &[AiApp], typed: &str, most: usize) -> Vec<Tile> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return Vec::new();
    }
    let gone = LINKS.iter().filter(|l| is_hidden(cfg, l.id)).map(link_tile);
    let mut out: Vec<(bool, Tile)> = gone
        .chain(apps.iter().map(app_tile))
        .filter_map(|t| {
            let name = t.name.to_lowercase();
            let first = name.starts_with(&typed);
            (first || name.split(|c: char| !c.is_alphanumeric()).any(|w| w.starts_with(&typed)) || name.contains(&format!(" {typed}"))).then_some((!first, t))
        })
        .collect();
    out.sort_by_key(|(later, _)| *later);
    out.into_iter().map(|(_, t)| t).take(most).collect()
}

/// `ai.hidden` after showing or hiding the built-in one `id`; None when that
/// would leave the tab with nothing in it.
pub fn hidden_after(cfg: &AiCfg, id: &str, show: bool) -> Option<Vec<String>> {
    let list: Vec<String> = if show {
        cfg.hidden.iter().filter(|h| *h != id).cloned().collect()
    } else {
        cfg.hidden.iter().cloned().chain([id.to_string()]).collect()
    };
    let left = AiCfg { hidden: list.clone(), apps: cfg.apps.clone(), ..Default::default() };
    (show || !tiles(&left).is_empty()).then_some(list)
}

/// `apps` with `one` in it under its name: a new one at the end, one that is
/// there already where it was.
pub fn named(apps: &[AiApp], one: AiApp) -> Vec<AiApp> {
    let mut list = apps.to_vec();
    match list.iter_mut().find(|a| a.target.eq_ignore_ascii_case(&one.target)) {
        Some(a) => a.name = one.name,
        None => list.push(one),
    }
    list
}

/// `ai.apps` as a one-line TOML array of tables.
pub fn apps_toml(list: &[AiApp]) -> String {
    let items: Vec<String> = list.iter().map(|a| format!("{{ name = {}, target = {} }}", toml_string(&a.name), toml_string(&a.target))).collect();
    format!("[{}]", items.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, target: &str) -> AiApp {
        AiApp { name: name.into(), target: target.into() }
    }

    #[test]
    fn a_name_goes_to_the_one_that_is_there_or_to_a_new_one() {
        let have = [app("Drive", "https://drive.google.com/"), app("Slack", r"C:\Slack\slack.exe")];
        let again = named(&have, app("Work files", "https://DRIVE.google.com/"));
        assert_eq!(again.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Work files", "Slack"]);
        assert_eq!(again[0].target, have[0].target);
        assert_eq!(named(&have, app("Tracker", "https://t.example.com/")).last().unwrap().name, "Tracker");
    }

    #[test]
    fn by_default_the_tab_shows_chatgpt_claude_and_notion() {
        let t = tiles(&AiCfg::default());
        assert_eq!(t.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["ChatGPT", "Claude", "Notion"]);
        assert!(t.iter().all(|t| matches!(t.face, Face::Brand(_))));
    }

    #[test]
    fn hidden_ones_go_and_added_ones_come_after_the_rest() {
        let cfg = AiCfg {
            hidden: vec!["claude".into(), "grok".into()],
            apps: vec![app("LM Studio", r"C:\Apps\LM Studio.exe"), app("Phind", "https://www.phind.com/"), app("My Gemini", "https://gemini.google.com/app")],
            ..Default::default()
        };
        let t = tiles(&cfg);
        assert_eq!(t.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["ChatGPT", "Notion", "LM Studio", "Phind", "My Gemini"]);
        assert_eq!(t[2].face, Face::App(r"C:\Apps\LM Studio.exe".into()));
        assert_eq!(t[3].face, Face::Site);
        assert_eq!(t[4].face, Face::Brand(Brand::Gemini), "a known site has its logo");
    }

    #[test]
    fn a_typed_address_may_go_without_https() {
        assert_eq!(from_typed(" gemini.google.com "), Some(app("Gemini", "https://gemini.google.com")));
        assert_eq!(from_typed("https://chat.deepseek.com/"), Some(app("DeepSeek", "https://chat.deepseek.com/")));
        for no in ["", "hello", "two words.com", "javascript:alert(1)", "ftp://a.com", r"C:\nowhere\one.exe", "file:///C:/x.exe"] {
            assert_eq!(from_typed(no), None, "{no}");
        }
    }

    #[test]
    fn the_app_on_this_pc_is_found_by_its_name() {
        let apps: Vec<(String, String)> = [("Claude Code", "A!B"), ("ChatGPT", "Chrome._crx_abc"), ("ChatGPT", "OpenAI.Codex_2p2nqsd0c76g0!App"), ("Notepad", "N!A")].map(|(a, b)| (a.into(), b.into())).into();
        assert_eq!(installed("ChatGPT", &apps), Some("OpenAI.Codex_2p2nqsd0c76g0!App"));
        assert_eq!(installed("ChatGPT", &apps[..2]), Some("Chrome._crx_abc"));
        assert_eq!(installed("Claude", &apps), None, "its page opens");
    }

    /// Which of them this PC has.
    #[test]
    #[ignore = "asks Windows for its apps"]
    fn live_installed() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let start = std::time::Instant::now();
        let apps = crate::search::shell::app_list();
        println!("{:?}: {:?}", start.elapsed(), LINKS.map(|l| installed(l.name, &apps)));
    }

    #[test]
    fn targets_that_are_not_a_page_an_app_or_a_program_are_left_out() {
        for bad in ["javascript:alert(1)", "file:///C:/x.exe", "cmd /c del", r"C:\x.bat", "https://", "notepad.exe", r#"C:\a".exe"#] {
            assert!(!opens(bad), "{bad}");
        }
        for good in ["https://claude.ai/", "http://localhost.test:8080/x", r"shell:AppsFolder\Microsoft.Copilot_8wekyb3d8bbwe!App", r"C:\Apps\LM Studio\LM Studio.exe", r"D:\x\Jan.lnk"] {
            assert!(opens(good), "{good}");
        }
    }

    #[test]
    fn the_tab_never_has_more_tiles_than_it_has_room_for() {
        let cfg = AiCfg { apps: (0..20).map(|i| app(&format!("S{i}"), &format!("https://s{i}.example.com/"))).collect(), ..Default::default() };
        assert_eq!(tiles(&cfg).len(), MAX_TILES);
        assert!(!has_room(&cfg));
        assert!(has_room(&AiCfg::default()));
    }

    #[test]
    fn a_pasted_link_is_named_after_its_site() {
        assert_eq!(from_paste("  https://chat.mistral.ai/chat \n"), Some(app("Mistral", "https://chat.mistral.ai/chat")));
        assert_eq!(from_paste("https://www.phind.com").map(|a| a.name), Some("Phind".into()));
        assert_eq!(from_paste("https://claude.ai/new").map(|a| a.name), Some("Claude".into()));
        assert_eq!(from_paste("just some words"), None);
        assert_eq!(from_paste("javascript:alert(1)"), None);
        assert_eq!(from_paste("https://a.com/\nhttps://b.com/"), None);
    }

    #[test]
    fn a_pasted_program_path_is_kept_only_when_the_file_is_there() {
        let exe = std::env::current_exe().unwrap().to_string_lossy().to_string();
        let got = from_paste(&format!("\"{exe}\"")).expect("this test's own program");
        assert_eq!(got.target, exe);
        assert!(!got.name.is_empty());
        assert_eq!(from_paste(r"C:\nowhere\none.exe"), None);
    }

    fn on_this_pc() -> Vec<(String, String)> {
        [
            ("Notepad", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"),
            ("Claude", "Claude_pzs8sxrjxfjjc!Claude"),
            ("Jan", "Jan.ai!App"),
            ("Slack", "Slack_1!App"),
            ("Slack", "Slack_other!App"),
            ("Uninstall Jan", "Jan.ai!Un"),
            ("Jan's page", "https://jan.ai/"),
            ("Microsoft Excel", "Microsoft.Office.EXCEL.EXE.15"),
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .into()
    }

    #[test]
    fn likely_ones_are_told_by_whole_words_in_their_names() {
        for yes in ["Claude", "ChatGPT", "LM Studio", "Microsoft Excel", "Perplexity - Ask Anything", "Microsoft Teams"] {
            assert!(is_likely(yes), "{yes}");
        }
        for no in ["Microsoft Edge", "WordPad", "Notepad", "Linearity", "Calculator"] {
            assert!(!is_likely(no), "{no}");
        }
    }

    #[test]
    fn any_app_on_the_pc_can_be_added_once_each() {
        let cfg = AiCfg { apps: vec![app("Jan", r"shell:AppsFolder\Jan.ai!App")], ..Default::default() };
        let f = found(&on_this_pc(), &cfg);
        assert_eq!(f.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Microsoft Excel", "Slack", "Notepad"], "Claude has its tile already");
        assert!(f.iter().all(|a| a.target.starts_with(APPS_FOLDER) && opens(&a.target)));
    }

    #[test]
    fn typing_finds_apps_by_the_start_of_a_word_and_built_in_ones_taken_away() {
        let cfg = AiCfg { hidden: vec!["notion".into()], ..Default::default() };
        let apps = found(&on_this_pc(), &cfg);
        let names = |typed: &str| matching(&cfg, &apps, typed, 7).into_iter().map(|t| t.name).collect::<Vec<_>>();
        assert_eq!(names("not"), ["Notion", "Notepad"]);
        assert_eq!(names(" EXC"), ["Microsoft Excel"]);
        assert_eq!(names("microsoft ex"), ["Microsoft Excel"]);
        assert!(names("lack").is_empty() && names("  ").is_empty() && names("claude").is_empty());
        assert_eq!(matching(&cfg, &apps, "n", 1).len(), 1);
    }

    #[test]
    fn built_in_ones_come_and_go_and_the_last_one_stays() {
        let mut cfg = AiCfg::default();
        cfg.hidden = hidden_after(&cfg, "claude", false).expect("hidden");
        assert_eq!(cfg.hidden, ["claude"]);
        assert_eq!(hidden_after(&cfg, "claude", true), Some(vec![]));
        cfg.hidden = LINKS.iter().skip(1).map(|l| l.id.to_string()).collect();
        assert_eq!(hidden_after(&cfg, LINKS[0].id, false), None);
        cfg.apps = vec![app("Phind", "https://www.phind.com/")];
        assert!(hidden_after(&cfg, LINKS[0].id, false).is_some(), "the user's own is left");
    }

    #[test]
    fn added_ones_are_written_so_the_config_reads_them_back() {
        let list = vec![app("Say \"hi\"", r"C:\Apps\x.exe"), app("Phind", "https://www.phind.com/")];
        let text = crate::settings::edit::set_value("", "ai", "apps", &apps_toml(&list));
        let cfg = crate::config::parse(&text).expect("parses");
        assert_eq!(cfg.ai.apps, list);
        assert_eq!(apps_toml(&[]), "[]");
    }
    #[test]
    fn custom_order_mixes_built_in_and_added_assistants() {
        let phind = app("Phind", "https://www.phind.com/");
        let cfg = AiCfg {
            order: vec![app_order_key(&phind.target), "kimi".into(), "claude".into()],
            apps: vec![phind],
            ..Default::default()
        };
        assert_eq!(tiles(&cfg).iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Phind", "Claude", "ChatGPT", "Notion"]);
    }

    #[test]
    fn reordering_keeps_hidden_assistants_in_place() {
        let saved = ["chatgpt", "poe", "claude"].map(String::from);
        let shown = ["claude", "chatgpt", "gemini"].map(String::from);
        assert_eq!(reordered(&saved, &shown), ["claude", "poe", "chatgpt", "gemini"]);
    }
}
