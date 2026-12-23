# Google Drive | Setup and verification

The unbranded desktop hub includes a Drive tab and a Drive button on its compact status strip. There are two local account slots, Work and Personal. The app does not contain a Google account, OAuth client secret, token, real file list or user-specific work information.

## Recommended: mounted Google Drive

1. Install the official Google Drive for desktop from https://www.google.com/drive/download/ if permitted by your organization.
2. Sign in using Google's own app. Select stream or mirror as appropriate.
3. In the desktop hub, choose Drive, select Work or Personal, then Choose synced folder. Select the mounted or mirrored Google Drive directory. Open synced folder opens it in Windows File Explorer.
4. Drive handles sync, file hydration and Google authentication. AsterDock does not implement a separate sync engine, download all files, or claim to know Google's sync progress. Native Google documents open with the existing system/Google app association.

## Optional: direct, read-only metadata integration

Direct access provides file name search, recently viewed files, starred files, Shared with me, folder listing and open/pin links. Results are capped at 300 per request, and Google may return incomplete results. The scope is metadata-only; file contents are not fetched or uploaded.

1. In a Google Cloud project that you or your organization is authorized to use, enable the Google Drive API.
2. Configure the Google Auth Platform consent screen and data access for **https://www.googleapis.com/auth/drive.metadata.readonly**. This is a restricted scope; your employer may block it or require approval, and Google's verification requirements may apply. For an eligible testing project, add the authorized test user. Do not bypass an admin block or consent warning.
3. Create an OAuth client of type Desktop app. Download its JSON to a private folder on your Windows computer. **Do not upload this file, its client information or your tokens to ChatGPT, Claude, GitHub, or the source ZIP.** The same approved client can be used for both slots if permitted. Use distinct approved clients if company policy requires them.
4. In the Drive tab, select the intended account slot and click Choose OAuth client. Select that JSON file. Click Connect. The app opens Google's official consent page in your default browser and listens only on 127.0.0.1 on a random port. Select the correct Google account. Consent is explicit and may be cancelled; the browser redirects back to the local listener.
5. After connection, select Recent, Starred, Shared or enter a file name and Search. Select a result to Open in Google or Browse folder. Pin link keeps a shortcut local to that slot. Open Pins to find it again. Quick create opens Google's standard new-document pages using the browser's active account, not necessarily the selected API account. Verify the active Google account before creating a work document.
6. Status checks whether a stored local sign-in exists; loading files verifies access. Refresh tokens may expire or be revoked, especially on testing consent screens, requiring reconnect. Clicking Disconnect attempts provider revocation, removes local credentials and clears that slot's cached pins and client selection. If revocation failed, remove the app from Google Account → Third-party connections. Revoking the same client on the same Google account may also invalidate another slot.

## Security and storage

- OAuth uses system browser, PKCE S256, cryptographic state and loopback callback. No embedded sign-in, passwords or service-account impersonation.
- Token records saved in %LOCALAPPDATA%\AsterDock\drive-auth\work.bin or personal.bin, encrypted using Windows DPAPI CurrentUser. No plaintext token fallback. Tokens pass only through private helper IPC and requests to fixed Google endpoints.
- Portable data/desktop.json stores selected client file paths, local mount paths and explicitly pinned links/names. File content, search results and full metadata are not cached. This is not a password vault; anyone with access to the same Windows account could access these settings. Do not sync the portable config to a shared repository.
- No Google requests happen at startup. The user must click Connect, Status, Search, Recent, Starred, Shared or another explicit Drive action. A local status check only reads encrypted local storage.
- Provider sign-in, DPAPI, PowerShell/WPF and Rust must be exercised on Windows. Fixture tests cover query escaping, OAuth URL, callback checks, token validation, approved link destinations and metadata normalization.
- Official references: https://developers.google.com/identity/protocols/oauth2/native-app ; https://developers.google.com/workspace/drive/api/guides/api-specific-auth ; https://developers.google.com/drive/api/reference/rest/v3/files/list .

## UI scope and remaining work

The app displays generic section names, time, status, file labels, and functional icons. No product name or custom application logo is embedded/displayed in the native or companion UI; generic Windows icons are retained for controls, taskbar and tray recovery. Internal executable/package IDs and file paths preserve compatibility. Google may show the registered OAuth client's name in its own browser consent page; configure it appropriately rather than attempting to hide the consent identity.

Drive lives in the companion tab, not the native Rust island search yet. Pinned shortcuts live in the Drive panel, not the native Windows dock. Multiple accounts are separate slots, not a full account manager. Full-text search, custom sync progress, native Drive previews, direct API creation/editing/writes and automation of work data are deliberately deferred.
