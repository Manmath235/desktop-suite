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

## Desktop pet (screenshots 2, 7, 8)
| Requirement | Status | Where / gap |
|---|---|---|
| Floating character, no window around it, smooth edges | Implemented | `src/pet`; seen on the desktop |
| Appearances: Planet, Comet, Cat, Sprout | Implemented | Planet and Cat seen on the desktop, all four in drawn pictures |
| Size, change while running | Implemented | 60% to 300%; 100% is half the first version's size |
| Reacts to an agent waiting or finishing | Implemented | Seen with a made-up session file; not yet with a real agent |
| Petting, dragging, hiding | Requires testing | Pass in a live window test with simulated mouse messages; not tried by hand |
| Rests only at a side of the screen, on the ground; the side is kept between runs | Implemented | Measured on the desktop; `data/pet.json` |
| Walks along the bottom of the screen with stops, and returns to its side; falls when dropped in the air | Requires testing | Never floats across the screen |
| Dances, spins, bounces, hearts, peeks round the edge, runs after the pointer | Requires testing | Behaviour and pictures tested; motion not watched |
| Breathing, blinking, looking, sitting, yawning, stretching, napping | Requires testing | Behaviour tested; motion not watched |
| On/off button on the dock, in the dock's menu, Quick Controls and the tray menu; stays off after a restart | Requires testing | Switching the setting seen on the running app, dock button included; not yet clicked with a real mouse |
| Sleeps after 3 minutes idle | Implemented | Seen on the desktop |
| Charger and low battery | Requires testing | Needs the charger plugged and unplugged |
| Celebrates a finished focus timer | Requires testing | Uses the timer in the Widgets tab |
| Hides for full screen, games and presentations | Requires testing | |
| Click-through, liveliness, roaming and reactions switches | Requires testing | Settings > Desktop pet |
| Still when Windows' animations are off, slower on battery saver | Requires testing | |

## Island (screenshots 1, 7, 8)
| Requirement | Status | Where / gap |
|---|---|---|
| Collapsed, popup and expanded states | Requires testing | `layout.rs`, `render/island.rs` |
| Shortcut bar over the panel, as in the screenshots | Requires testing | A pill of its own above the panel (`ui/tabs.rs`, `render/island.rs`) |
| Music with title, controls, progress | Requires testing | `music/panel.rs`; the closed island has the song, its time and previous, play and next. Not yet tried with real music |
| Frosted glass: light from above, fine bright edge | Implemented | `render/island.rs` (`Shine`), shared by the island, top bar and dock; the first two seen on the desktop |
| Visualiser | Partially implemented | Moving bars, not driven by the real sound |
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

## AI (screenshot 1)
| Requirement | Status | Where / gap |
|---|---|---|
| ChatGPT and Claude open their app, or their page without one | Requires testing | `ai/mod.rs`; both apps are found on this PC |
| Own bookmarks: add, reorder, remove | Requires testing | `ai/panel.rs`, the Add tile |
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
| Notifications from other apps | Requires integration | Windows allows this only for a signed package |

## Across the app
| Requirement | Status | Where / gap |
|---|---|---|
| Reduced motion | Partially implemented | Follows Windows' animation setting in some places |
| Battery-saving mode | Missing | |
| Low use of the processor | Implemented | Measured: about 3% of one core while the pet roams, about 1% while it naps |
| No product name in the dock and island | Partially implemented | The logo is on the program, shortcuts, installer, tray and Settings window |
| Installer, certificate, signing | Missing | An installer exists in `setup/` but is switched off |
