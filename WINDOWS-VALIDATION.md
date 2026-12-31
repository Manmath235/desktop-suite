# Claude handoff | Windows build and validation

You are working on AsterDock 0.5.1, a native Rust island/dock with an optional WPF companion. Read AGENTS.md, CLAUDE.md, README.md and FEATURE-MATRIX.md before editing. Goal: compile and refine the original Midnight Glass Windows enhancement suite, retaining safe opt-in features.

## First build
1. Inspect Windows version, architecture, installed Rust/MSVC/SDK and Node 22+. Keep the original source ZIP intact.
2. Run node --test tests/*.test.cjs. Expected: 27 tests passing. Do not read real agent transcripts in test runs; fixtures only.
3. Use Windows PowerShell 5.1 to parse desktop/*.ps1, Start-AsterDock.ps1 and scripts/build-windows.ps1 with System.Management.Automation.Language.Parser. Compile desktop/Native.cs with Add-Type. Fix errors before launch.
4. Run cargo test --locked --target x86_64-pc-windows-msvc agents::tests, config::tests and i18n::keys (separately). Run cargo build --locked --release --target x86_64-pc-windows-msvc. Use scripts/build-windows.ps1 to produce dist/AsterDock.
5. Launch portable app with Start-AsterDock.ps1. If execution policy blocks a script, inspect it and use normal local trusted script policy; do not bypass policy or alter enterprise policy. Native exe can run alone.

## Manual Windows QA
- [ ] Native island shows, expands, moves, renders text at 100/125/150% DPI and closes.
- [ ] Dock opt-in, zoom, auto-hide, click, drag pins, restore taskbar after quit and crash. No changes until explicitly enabled.
- [ ] Companion top strip and hub launch; settings buttons, tray, hide/reopen, quit. Reopen with saved settings.
- [ ] Robot: stands on the taskbar or dock at 100/125/150% DPI, drag, both sides, second screen; a meeting, a mail, a coding agent waiting and a due to-do each get it up; its card's buttons; quiet for an hour; full screen. Getting up and sitting down without a jump. At rest: typing, coffee, stretching, a walk to both sides (clicks go through it), asleep after 3 minutes and awake again; its small talk and the answers. A short and a long message, three in one conversation, seven at once, one that was read in its app while it waited; an app turned off in Windows says nothing.
- [ ] Robot, Allow and Deny: turn the switch on and off, look at Claude Code's settings.json and its copy; Allow, Deny and Review by hand, in the Claude app and in a terminal; an answer given in Claude takes the message away; quit AsterDock while something is asked. Without a hand: `live_answers` and `live_hook` in src/robot/pipe.rs.
- [ ] Alt+Tab wheel (Settings > Taskbar, off by default): a quick press goes to the window before without showing it; held, Tab and Shift+Tab, arrows, pointer, mouse wheel, click, Enter and Esc; the live picture outside the wheel beside the chosen app, never over it or off the screen, with a browser its open tab, none for a minimised window, a click on it switches; minimised, always-on-top and administrator windows; letting go opens no menu and doesn't change the keyboard language; second screen, 100/125/150% DPI, a fullscreen game; switched off or paused, Windows' own Alt+Tab is back.
- [ ] Real plug/unplug triggers an accurate power overlay once, correct actual percentage. No alert on launch or desktop without battery.
- [ ] Search installed shortcuts and launch selected. Verify native search and file shelf.
- [ ] Window list and snap on normal non-elevated windows; test multiple monitors and DPI. Verify minimized/elevated windows are not inadvertently manipulated. Reduced motion should skip animation. Fix focus conflicts.
- [ ] Check four companion palettes, Windows system theme on restart, opacity, quick profiles and matching native themes. Improve live theme synchronization and top-bar responsive layout if needed.
- [ ] AI metric loader disabled by default. Use fixture then actual user-authorized local logs. Stale/absent metrics explicit; no tokens/credentials or provider network calls.
- [ ] Verify hooks install/remove and backups on temporary configs before enabling on real user profile. Update providers if event schemas differ.
- [ ] Opt-in one-time permission review in disposable project: allow, deny, terminal fallback, insufficient/incomplete input, oversized input, unsupported tool, closing window, expiration, parallel requests, disabled marker, and missing PowerShell. Confirm output exactly matches supported provider schema. No automatic or permanent permissions.
- [ ] Notifications: the robot and the tab hear them with Windows' permission, and nothing breaks without it. Open or OK on the robot's message also takes it from the island's count and from Windows; Later leaves it. A new one is told alone, not with old ones. Never reuse upstream certificates or suppress system notifications.
- [ ] Signing in starts it once (Run key); turning Start with Windows off, and uninstalling, removes the entry.
- [ ] Measure idle CPU, memory, battery use; avoid polling improvements that increase wakeups. Test restart, Explorer restart, suspend, fullscreen and quitting both tray processes.
- [ ] Record genuine test results; fix defects rather than label untested features complete. Final installer/signing is outside this phase.

## Known follow-ups
Claude plan quotas need a supported provider integration, full active-app menu extraction/custom graphical workspace overview/custom icon pack manager/global system effects are deferred. Keep Windows shell intact and do not implement invasive injection as a quick fix. Single settings UI and one binary are follow-on refactors; source prototype uses a launcher and two processes.

## Google Drive regression tests (0.4.1)
Read GOOGLE-DRIVE.md. Use a non-production test Google account first; never request the user's password or move OAuth client JSON or tokens to the project. Test mount access, Google consent in system browser, denied/cancelled/expired state, refresh, account switching, disconnect/revocation, named search containing apostrophes, folder browsing, result bounds, pinned links, quick-create browser account selection, protected token storage and corporate policy errors. Confirm no token or client secret appears in UI, logs, ZIP or metadata output. No Google connection has been executed in this build environment.
Confirm all native and companion windows contain generic task labels and no product wordmark (the logo is only the icon of the program, the tray and the Settings window); the executable and data filenames remain stable for recovery.
