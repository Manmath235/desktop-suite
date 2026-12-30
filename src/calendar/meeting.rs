//! The link that joins an event's video meeting. Anyone can send an
//! invitation, so only the known services' own meeting pages count: a button
//! that says Join never opens anything else.

const LONGEST: usize = 2048;

/// From this long before its start until this long after it (minutes) a
/// meeting can be joined with one click; the rest of the day no button is
/// in the way.
pub const JOIN_BEFORE: i64 = 5;
pub const JOIN_AFTER: i64 = 10;
/// Whoever isn't there this long after the start (minutes) is told once more.
const LATE: i64 = 5;

/// How far a meeting is that can be joined now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    Soon,
    Now,
    Late,
}

/// `start`, `now`: local minutes. `None`: too early, or too late.
pub fn step(start: i64, now: i64) -> Option<Step> {
    match now - start {
        since if since < -JOIN_BEFORE || since >= JOIN_AFTER => None,
        ..0 => Some(Step::Soon),
        0..LATE => Some(Step::Now),
        _ => Some(Step::Late),
    }
}

/// The first meeting link in `text` (a link, or a description with one).
pub fn link_in(text: &str) -> Option<String> {
    text.match_indices("https://").find_map(|(at, _)| {
        let rest = &text[at..];
        let end = rest.find(|c: char| c.is_whitespace() || c.is_control() || "<>\"'\\()[]{}|".contains(c)).unwrap_or(rest.len());
        let link = rest[..end].trim_end_matches(['.', ',', ';', ':', '!']).replace("&amp;", "&");
        is_meeting(&link).then_some(link)
    })
}

/// Whether `link` is a page of a meeting service that joins a meeting.
pub fn is_meeting(link: &str) -> bool {
    if link.len() > LONGEST || link.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"') {
        return false;
    }
    let Some(rest) = link.strip_prefix("https://") else { return false };
    let host_end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    // A name or a port in it is no part of an invitation ("zoom.us@evil.com").
    let host = rest[..host_end].to_ascii_lowercase();
    let path = rest[host_end..].split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    let of = |name: &str| host == name || host.strip_suffix(name).is_some_and(|h| h.ends_with('.'));
    let begins = |with: &[&str]| with.iter().any(|w| path.len() > w.len() && path.starts_with(w));
    match () {
        _ if host == "meet.google.com" => path.len() > 1,
        _ if of("zoom.us") || of("zoomgov.com") => begins(&["/j/", "/my/", "/w/", "/s/", "/wc/"]),
        _ if host == "teams.microsoft.com" => begins(&["/l/meetup-join/", "/meet/"]),
        _ if host == "teams.live.com" => begins(&["/meet/"]),
        _ if of("webex.com") => begins(&["/meet/", "/join/"]) || path.ends_with("/j.php"),
        _ if host == "whereby.com" || host == "meet.jit.si" => path.len() > 1,
        _ => false,
    }
}

/// Opens the meeting, in its app or the browser.
pub fn join(link: &str) {
    if is_meeting(link) {
        crate::controls::system::open(link);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_can_be_joined_from_five_minutes_before_until_ten_after() {
        let at = |since: i64| step(1000, 1000 + since);
        assert_eq!([-6, -5, -1, 0, 4, 5, 9, 10].map(at), [None, Some(Step::Soon), Some(Step::Soon), Some(Step::Now), Some(Step::Now), Some(Step::Late), Some(Step::Late), None]);
    }

    #[test]
    fn the_usual_invitations_have_a_link() {
        for good in [
            "https://meet.google.com/abc-defg-hij",
            "https://us02web.zoom.us/j/8123?pwd=aB.1",
            "https://zoom.us/my/sam",
            "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x%40thread.v2/0?context=%7b%7d",
            "https://teams.live.com/meet/93?p=x",
            "https://acme.webex.com/acme/j.php?MTID=m1",
        ] {
            assert_eq!(link_in(good).as_deref(), Some(good));
            assert_eq!(link_in(&format!("Hello, join <{good}> or call.")).as_deref(), Some(good));
        }
        assert_eq!(link_in(r#"<a href="https://zoom.us/j/1?a=b&amp;c=d">x</a>"#).as_deref(), Some("https://zoom.us/j/1?a=b&c=d"));
    }

    #[test]
    fn help_pages_and_other_sites_are_passed_over() {
        assert_eq!(link_in("https://support.google.com/a https://zoom.us/u/abc then https://zoom.us/j/5.").as_deref(), Some("https://zoom.us/j/5"));
        for bad in [
            "http://zoom.us/j/1",
            "https://zoom.us@evil.example/j/1",
            "https://zoom.us.evil.example/j/1",
            "https://evilzoom.us/j/1",
            "https://evil.example/?u=zoom.us/j/1",
            "https://meet.google.com/",
            "https://teams.microsoft.com/meetingOptions/?x=1",
            "file:///C:/x.exe",
            "",
        ] {
            assert_eq!(link_in(bad), None, "{bad}");
        }
    }
}
