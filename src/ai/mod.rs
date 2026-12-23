//! The AI tab: ChatGPT and Claude a click away, and the user's own (#27), apps
//! on this PC or websites. A tile only opens the page or starts the app (ChatGPT
//! and Claude: the app when it is on this PC); nothing is sent to them.

pub mod panel;

use std::sync::Mutex;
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

pub const LINKS: [Link; 2] = [
    link("chatgpt", "ChatGPT", Brand::ChatGpt, "https://chatgpt.com/"),
    link("claude", "Claude", Brand::Claude, "https://claude.ai/"),
];

/// Sites whose name and logo are known, for when one is added.
const KNOWN: [(&str, &str, Brand); 14] = [
    ("chatgpt.com", "ChatGPT", Brand::ChatGpt),
    ("claude.ai", "Claude", Brand::Claude),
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
const MAX_NAME: usize = 24;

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

/// Key used for a user-added assistant in `ai.order`.
pub fn app_order_key(target: &str) -> String {
    format!("app:{}", target.trim().to_ascii_lowercase())
}

/// One assistant in display order (built-in or user-added).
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

/// All built-in and user-added assistants in `cfg.order`, with unlisted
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

/// The tiles the AI tab shows: built-in ones not hidden and added ones that
/// can be opened, in `cfg.order`, as many as there is room for.
pub fn tiles(cfg: &AiCfg) -> Vec<Tile> {
    ordered_entries(cfg)
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::BuiltIn(link) if !is_hidden(cfg, link.id) => Some(Tile {
                key: link.id.into(),
                name: link.name.into(),
                target: link.url.into(),
                face: Face::Brand(link.brand),
            }),
            Entry::Own(_, app) if opens(&app.target) => Some(Tile {
                key: app_order_key(&app.target),
                name: app.name.chars().take(MAX_NAME).collect(),
                target: app.target.clone(),
                face: match known(&app.target) {
                    Some((_, brand)) => Face::Brand(brand),
                    None if is_site(&app.target) => Face::Site,
                    None => Face::App(app.target.clone()),
                },
            }),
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

/// Which app each of `LINKS` has, and when that was looked up.
static FOUND: Mutex<Option<(Instant, [Option<String>; LINKS.len()])>> = Mutex::new(None);
/// Opening the tab again within this doesn't look again.
const LOOK_AGAIN: Duration = Duration::from_secs(60);

fn look() -> [Option<String>; LINKS.len()] {
    let apps = crate::search::shell::app_list();
    let found = LINKS.map(|l| installed(l.name, &apps).map(str::to_string));
    if let Ok(mut f) = FOUND.lock() {
        *f = Some((Instant::now(), found.clone()));
    }
    found
}

/// Runs `f` in the background with COM: listing the apps takes Windows most
/// of a second.
fn aside(f: impl FnOnce() + Send + 'static) {
    crate::net::spawn("assistant", move || {
        use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok();
        f();
        if com {
            unsafe { CoUninitialize() };
        }
    });
}

/// The tab opens: looks for the apps, so that a click needn't wait.
pub fn look_ahead() {
    if FOUND.lock().is_ok_and(|f| f.as_ref().is_none_or(|(at, _)| at.elapsed() > LOOK_AGAIN)) {
        aside(|| {
            look();
        });
    }
}

/// Opens a built-in assistant: its app when it is on this PC, else its page
/// (also when the app doesn't start: it may have been removed).
pub fn open_link(link: &'static Link) {
    aside(move || {
        let known = FOUND.lock().ok().and_then(|f| f.as_ref().map(|(_, found)| found.clone()));
        let found = known.unwrap_or_else(look);
        let app = LINKS.iter().zip(found).find(|(l, _)| l.id == link.id).and_then(|(_, id)| id);
        if !app.is_some_and(|id| crate::taskbar::pins::launch_app(&id)) {
            crate::controls::system::open(link.url);
        }
    });
}

/// Names that tell an AI assistant among the apps on this PC, as whole words.
const ASSISTANTS: [&str; 22] = [
    "chatgpt", "claude", "copilot", "gemini", "perplexity", "deepseek", "grok", "mistral", "le chat", "qwen", "kimi", "poe",
    "lm studio", "ollama", "jan", "msty", "opencode", "gpt4all", "anythingllm", "chatbox", "cherry studio", "meta ai",
];

pub fn looks_like_assistant(name: &str) -> bool {
    let n = name.to_lowercase();
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    ASSISTANTS.iter().any(|w| {
        n.match_indices(w).any(|(i, _)| edge(n[..i].chars().next_back()) && edge(n[i + w.len()..].chars().next()))
    })
}

/// The assistants among the apps (name, AppUserModelID) Windows lists that
/// the tab doesn't have yet, by name.
pub fn found(apps: &[(String, String)], cfg: &AiCfg) -> Vec<AiApp> {
    let mut out: Vec<AiApp> = apps
        .iter()
        .filter(|(name, id)| looks_like_assistant(name) && valid_app_id(id))
        // Those tiles open these already.
        .filter(|(name, _)| !LINKS.iter().any(|l| l.name.eq_ignore_ascii_case(name)))
        .map(|(name, id)| AiApp { name: name.chars().take(MAX_NAME).collect(), target: format!("{APPS_FOLDER}{id}") })
        .filter(|a| !cfg.apps.iter().any(|b| b.target.eq_ignore_ascii_case(&a.target)))
        .collect();
    out.sort_by_key(|a| a.name.to_lowercase());
    out.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    out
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
    fn by_default_the_tab_shows_chatgpt_and_claude() {
        let t = tiles(&AiCfg::default());
        assert_eq!(t.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["ChatGPT", "Claude"]);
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
        assert_eq!(t.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["ChatGPT", "LM Studio", "Phind", "My Gemini"]);
        assert_eq!(t[1].face, Face::App(r"C:\Apps\LM Studio.exe".into()));
        assert_eq!(t[2].face, Face::Site);
        assert_eq!(t[3].face, Face::Brand(Brand::Gemini), "a known site has its logo");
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

    #[test]
    fn assistants_are_told_by_whole_words_in_their_names() {
        for yes in ["Claude", "ChatGPT", "LM Studio", "Jan", "Perplexity - Ask Anything", "Microsoft Copilot"] {
            assert!(looks_like_assistant(yes), "{yes}");
        }
        for no in ["Microsoft Edge", "Janitor", "Notepad", "Poetry", "Calculator"] {
            assert!(!looks_like_assistant(no), "{no}");
        }
    }

    #[test]
    fn found_lists_assistants_not_added_yet_once_each() {
        let apps = vec![
            ("Notepad".to_string(), "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App".to_string()),
            ("Claude".to_string(), "Claude_pzs8sxrjxfjjc!Claude".to_string()),
            ("Jan".to_string(), "Jan.ai!App".to_string()),
            ("Perplexity".to_string(), "Perplexity_1!App".to_string()),
            ("Perplexity".to_string(), "Perplexity_other!App".to_string()),
        ];
        let cfg = AiCfg { apps: vec![app("Jan", r"shell:AppsFolder\Jan.ai!App")], ..Default::default() };
        let f = found(&apps, &cfg);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].name, "Perplexity", "Claude has its tile already");
        assert!(f[0].target.starts_with(APPS_FOLDER));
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
        assert_eq!(tiles(&cfg).iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Phind", "Claude", "ChatGPT"]);
    }

    #[test]
    fn reordering_keeps_hidden_assistants_in_place() {
        let saved = ["chatgpt", "poe", "claude"].map(String::from);
        let shown = ["claude", "chatgpt", "gemini"].map(String::from);
        assert_eq!(reordered(&saved, &shown), ["claude", "poe", "chatgpt", "gemini"]);
    }
}
