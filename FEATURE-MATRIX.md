# Feature matrix

Audited 2026-12-23 against the brief and the eight reference screenshots, by reading the code.

| Status | Meaning |
|---|---|
| Implemented | Works, and was seen working in the running app or in its own drawn output |
| Requires testing | Code is complete, but nobody has confirmed it on a real desktop |
| Partially implemented | Some of it exists; the gap is named |
| Requires integration | Needs an outside account, provider or signed package |
| Missing | No usable code |

"WPF only" means it exists in the old PowerShell companion, which has not been run and is to be replaced.

## Dock (screenshots 2, 4, 7)
| Requirement | Status | Where / gap |
|---|---|---|
| Magnification including neighbours | Requires testing | `taskbar/lens.rs`: cosine falloff over two buttons, eased in and out |
| Adjustable magnification | Missing | Growth is fixed at 35% |
| Spring-based icon motion | Partially implemented | Dock resizing springs; icons ease in fixed steps |
| Native icons, running and active indicators | Requires testing | `taskbar/icons.rs`, `bar.rs` |
| Launch animation | Missing | Nothing happens between click and window |
| Window previews and switching | Requires testing | `taskbar/peek.rs`, live DWM thumbnails |
| Minimised window stack with count | Missing | |
| Drag to reorder, pin, unpin | Requires testing | `taskbar/drag.rs`, `pins.rs` |
| Context menus | Requires testing | `taskbar/buttons.rs`, `jumplist.rs` |
| Auto-hide | Requires testing | `taskbar/hide.rs` |
| Size, position | Requires testing | Settings > Taskbar |
| Opacity | Partially implemented | Shared with the island, not separate |
| Multi-monitor | Requires testing | Needs a second screen |
| Hide Windows taskbar, restore on exit or crash | Requires testing | `taskbar/explorer.rs`, `watchdog.rs` |
| Custom icon packs | Missing | |

## Robot
| Requirement | Status | Where / gap |
|---|---|---|
| Figure at its desk, on the ground, dragged along the bottom edge; its place is kept | Implemented | `src/robot/mod.rs`, `data/robot.json` |
| Meetings: 5 minutes before, at the start, once more when 5 minutes late; Join only from 5 minutes before to 10 after | Requires testing | `calendar/meeting.rs`, `robot/mind.rs`; the rules are tested, no real meeting yet |
| Coding agent waits for an OK or is done | Requires testing | From the hooks, or the Claude app's own notifications |
| Review opens the Claude session that asked | Partially implemented | `robot/claude.rs`; the notification names no session, so it is found by when it went still. With Allow and Deny on, the question names it |
| Allow and Deny on the message, off until turned on in Settings > Robot | Requires testing | `robot/hook.rs`, `robot/ask.rs`, `robot/pipe.rs`; both answers tried with the real Claude Code and a stand-in for its server, the click by hand not yet. Claude Code only || Types, blinks, has a coffee, stretches, walks, sleeps while you are away | Implemented | `robot/life.rs`, `robot/moves.rs` (getting up, a walk with swinging arms), `robot/walk.rs`; off with Settings > Robot > Moves about |
| Says something of its own now and then, with quick answers | Requires testing | `robot/chat.rs`; every 35 to 60 minutes at most, off with Talks to you |
| New mail | Requires testing | Mail apps' notifications only. A mail site in a browser tab can't be told from other sites; installed as an app it can |
| Due to-dos, low battery before a meeting | Requires testing | |
| Greeting, and what came while you were away | Requires testing | |
| Every other app's notifications in full, unless they are off in Windows or for that app in Settings > Robot (then a number on its desk); one conversation is one message, longer ones stay longer, of many the newest five | Implemented | `robot/notice.rs`, `robot/mind.rs`, `robot/card.rs` |
| Quiet for an hour; away while something fills the screen, told afterwards | Requires testing | |

## Island (screenshots 1, 7, 8)
| Requirement | Status | Where / gap |
|---|---|---|
| Collapsed, popup and expanded states | Requires testing | `layout.rs`, `render/island.rs` |
| Shortcut bar over the panel, as in the screenshots | Requires testing | A pill of its own above the panel (`ui/tabs.rs`, `render/island.rs`) |
| Frosted glass: light from above, fine bright edge | Implemented | `render/island.rs` (`Shine`), shared by the island, top bar and dock; the first two seen on the desktop |
| Volume, brightness, microphone, Bluetooth, Wi-Fi popups | Requires testing | `popups/` |
| Power connected and low battery | Missing | WPF only |

## Status strip and side widgets (screenshots 1, 6, 7)
| Requirement | Status | Where / gap |
|---|---|---|
| Strip: date, time, Wi-Fi, Bluetooth, battery, CPU, RAM | Implemented | `topbar/`; seen with this PC's real values. Each part can be switched off in Settings > Top bar |
| Strip keeps clear of the desktop's icons | Requires testing | `topbar/icons.rs` asks Explorer where they are |
| Weather and next event pills | Requires testing | `topbar/`; they hide while a window is over them |
| Weather for where the PC is, without typing a town | Requires testing | Windows' location, rounded to about 10 km, goes to Open-Meteo only. Position and weather fetched in a live test. A typed town still wins |
| Focus timer pill and ring | Partially implemented | A plain timer in the Widgets tab |
| Calendar, to-do, clipboard, shelf as desktop widgets | Partially implemented | They exist only as island tabs |

## Tools and coding agents (screenshot 1)
| Requirement | Status | Where / gap |
|---|---|---|
| ChatGPT, Claude and Notion open their app, or their page without one | Requires testing | `tools/mod.rs`; the Claude and Notion apps are found on this PC |
| Add any app on the PC or a website under a name of your own, rename, reorder, remove any tile | Requires testing | `tools/panel.rs`, the Add tile: type an app's name or paste a link, then its name |
| Sessions and states | Requires testing | `agents.rs`; hooks are opt-in |
| Activity timeline | Missing | |
| Codex limits and reset | Partially implemented | `hooks/usage-snapshot.cjs`; WPF only |
| Claude 5-hour and weekly limits | Missing | Claude Code gives these to its status line for Pro, Max and Ultra plans, after the first reply in a session |
| Claude context use | Partially implemented | Read from logs, WPF only; the status line gives it exactly |
| Permission review | Partially implemented | `hooks/permission.cjs` works; its window is WPF only |

## Google Drive (screenshots 3, 6)
| Requirement | Status | Where / gap |
|---|---|---|
| Sign-in, encrypted tokens, Work and Personal | Requires integration | `hooks/drive.cjs`; needs your own Google OAuth client |
| Recent, starred, shared, pinned, details pane, new files | Partially implemented | WPF only |
| Drive results in search | Missing | |

## Windows and desktops (screenshot 2)
| Requirement | Status | Where / gap |
|---|---|---|
| Window overview with live previews | Missing | |
| Alt+Tab as a wheel of open apps | Requires testing | `src/switcher`; Settings > Taskbar, off by default |
| Left, right, centre, fill | Partially implemented | WPF only |
| Virtual desktops: switch, add | Missing | |

## Control centre and settings (screenshots 5, 8)
| Requirement | Status | Where / gap |
|---|---|---|
| Volume, brightness, mic, Wi-Fi, Bluetooth, battery | Requires testing | `controls/`; every switch on one page |
| Focus mode | Missing | |
| Settings window | Partially implemented | Native, but laid out differently from screenshot 5 |
| Themes | Partially implemented | Midnight, Aurora, Frost, Ember exist; no System theme |
| Accent swatches, blur, motion, profiles | Missing | Opacity exists |
| One settings window for everything | Partially implemented | The companion has its own |

## Productivity (screenshot 6)
| Requirement | Status | Where / gap |
|---|---|---|
| App and file search | Requires testing | `search/` |
| Calendar, reminders, to-do | Requires testing | `calendar/`, `todo/`. The Notes tab is gone: To-do does its work. Old `notes.json` files are kept |
| Clipboard history, file shelf | Requires testing | `clipboard/`, `shelf/` |
| Notifications from other apps | Requires testing | `notifications/listener.rs`; read on this PC without a signed package |

## Across the app
| Requirement | Status | Where / gap |
|---|---|---|
| Reduced motion | Partially implemented | Follows Windows' animation setting in some places |
| Battery-saving mode | Missing | |
| Low use of the processor | Implemented | 28 s at rest on Windows 11, robot showing, portable settings: 0.3 % of one core, 48 MB private memory; the version before this one 2.4 % and 69 MB |
| No product name in the dock and island | Partially implemented | The logo is on the program, shortcuts, installer, tray and Settings window |
| Installer, certificate, signing | Partially implemented | `installer/dock.iss` (Inno Setup), unsigned; not run on this PC |
