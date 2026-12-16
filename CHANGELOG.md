# Changelog

Versions follow [semantic versioning](https://semver.org/) (0.x: minor = behaviour or format change, patch = fix).
The version is set in `Cargo.toml` only; the window title, `deermuda-client-launcher-cli --version` and the exe
manifest take it from there.

## 0.8.0 - 2026-12-15
- **Set**: wear a set (antlers, mask, pelt, shapeshift) on a Deermuda 0.8.0 server, from a set file
  (`SpellData.cgr`) on your PC.
  - **Choose file...** picks the file (or type its path; it is remembered).
  - Four lists show its spells, top first, with what the game shows preselected. Choose another one per list, or
    none.
  - **Use set** asks the server.
- The file is only read (at most 64 KB, only the four spell lists) and never changed, copied into the game or sent.
  The server gets four numbers in `POST /deermuda/set`, checks them, and its answer shows under the lists.
- An older server is reported as too old for sets.
- CLI: `read-set <file>` lists a set file's spells. `set-spells --server SERVER --file FILE [--layers A,M,P,S]` or
  `--values A,M,P,S` asks for a set.
- The window is a bit taller (the set row); the log is a little shorter.

## 0.7.0 - 2026-12-15
- **The launcher follows the Windows theme**: dark when Windows' app mode is dark, light otherwise, with the colours
  of Windows 11's own apps. The title bar, the log's scroll bar, the "?" tooltip and right-click menus follow too.
- **Your accent colour** (Settings > Personalization > Colors) where Windows 11 uses it: the Play button, the ticked
  "Start as fawn" box and the field you're typing in. Like Windows, a lighter shade of it in dark mode and a darker
  one in light mode, with black or white text, whichever reads better.
- Switching dark/light mode, the accent colour or high contrast while the launcher is open changes it at once.
  **High contrast** uses your high-contrast colours, and Windows draws the buttons itself.
- New look for the controls: text fields and buttons with rounded corners, the field you're typing in underlined in
  the accent colour, explanations in a softer text colour, a keyboard focus ring after you use Tab.
- `DEERMUDA_LAUNCHER_THEME=dark` or `light` overrides the Windows setting (for screenshots and tests).
- **Fix: the "?" tooltip was about twice as wide as meant on high-DPI screens** (Windows 11 scales the tooltip's
  wrapping width itself). The launcher now breaks the lines itself.
- Only reads the Windows settings (`AppsUseLightTheme`, `AccentPalette`); nothing is written.

## 0.6.0 - 2026-12-15
- **Start as fawn (new accounts only)**: a checkbox under the login, on by default and remembered, with a **?** that
  explains it in a tooltip. Ticked, a new account's deer starts as a fawn and grows into an adult after the server's
  fawn time (30 days by default); unticked, it starts as an adult. Sent with the password login (`fawn=1|0`, over the
  encrypted connection); the server uses it only when that login creates the account. Needs Deermuda 0.7.0 (older
  servers ignore it: everyone starts as an adult).
- The log says what the server did: "New account created: your deer starts as a fawn ... in 30 more days", "... as an
  adult", or "Your deer is a fawn for N more days" at later logins.
- CLI: `login ... --no-fawn`.
- **Fix: Play started the game without its project file** (`ForestViewer.exe` alone), so the viewer could show an
  "Open Quest3D file" dialog instead of the game. It now runs `ForestViewer.exe Q3DStart.q3d` from the game folder,
  like the game's own shortcut. Found while testing Play with the real game.

## 0.5.0 - 2026-12-02
Now **Deermuda-Client-Launcher** (was Deermuda-Client-Patcher): `deermuda-client-launcher.exe` and
`deermuda-client-launcher-cli.exe`, settings in `%APPDATA%\Deermuda-Client-Launcher` (the old settings are read once).
Needs Deermuda 0.6.0 or newer.
- **Log in** in the launcher, over TLS 1.3 to the server. The server's key (Ed25519, raw public key) is shown the
  first time and pinned after that; a changed key is refused with a warning, and nothing is sent. The launcher keeps a
  login token, never the password, encrypted for your Windows user (DPAPI). **Log out** ends it on the server.
- **Play** replaces Apply: it sets up the game for the server if needed, sets the game's saved login (account name,
  a placeholder password, log in directly, connect automatically) so the game logs in by itself, starts the bridge
  and the game, and stops the bridge when the game has closed.
- The **bridge**: the game's web requests now go to `127.0.0.77` (loopback), where the launcher forwards them to the
  server over the pinned TLS connection, with the token in place of the password. Only the game's own requests are
  forwarded; requests that look like a web page's are refused. Its log shows paths only.
- Because of the bridge, the server may use any port (`host:port`); the Network page line shows it.
- **Set symbol** uses the login (no password field for it) over the encrypted connection. The old Set symbol, which
  sent the password in plain text, is gone.
- Games set up by 0.4 and older (requests straight to the server) show as "by an older version": Play updates them.
- CLI: `trust`, `login`, `logout`, `whoami`, `set-symbol`, `play`, `bridge`; developer `prefs`.

## 0.4.0 - 2026-12-02
- **Set symbol**: choose your own symbol (pictogram) on the server you entered, with your account name and password.
  The window shows the server's answer (changed, already yours, taken, not drawable, wrong login, or "this server
  doesn't let players choose their own symbol"). Needs Deermuda 0.5.0 or newer. CLI: `set-symbol` (password on
  standard input). This is the patcher's only network use, and only when you click it.
- The symbol field checks the format the game can draw: one character each from `A-O`, `P-Z`/`a-d`, `e-s`,
  `t-z`/`0-7`, optionally the glyph set `1`-`4` in front, and says which character is wrong.
- The account name is saved with the settings; the password never is.

## 0.3.0 - 2026-12-01
Now **Deermuda-Client-Patcher** (was tef-modder): `deermuda-client-patcher.exe` and
`deermuda-client-patcher-cli.exe`; its folder in the game is `deermuda\`, settings in
`%APPDATA%\Deermuda-Client-Patcher`.
- Text the player reads (menus, credits, the news) is no longer changed. The only addition is one line on the
  Network page in the game's menu: `Deermuda patch active - server: <host>`.
- Local copies are always used: the "Use local copies" switch and the "bootstrap from your server" mode are gone,
  and so is `export-serve`.
- No network code: "Fetch from web" is gone. On a fresh install, start the game once online so it caches its
  startup files, or pick a source folder.
- Verify counts only the original hosts the game uses (text the player reads is left alone and not counted).
- Installs patched by tef-modder 0.2 and older are recognised: Apply updates them (moving the old backups from
  `tefmod\` and removing that folder, and putting the changed texts back); Restore works on them directly.
- The zero-contact test script was removed.

## 0.2.0 - 2026-11-30
Fixes for "the server address changed but Connect does nothing" on other PCs.
- Server field: ports other than 80 are refused. The game names its download cache folder after the server, and
  Windows does not allow `:` in folder names, so `host:port` broke login.
- Game folders whose path has non-English characters: the graphs now refer to the local copies by the folder's 8.3
  short name (plain ASCII), because the 2012 engine reads paths in the old Windows code page. If the drive has no
  short names, Apply refuses with an explanation instead of writing a path the game cannot open.
- Missing originals (normal on a fresh install) now open a dialog pointing to Fetch from web / Source folder.
- Applying with "Use local copies" off asks for confirmation: the server must then provide the startup files.
- Patch table: login/save URLs are stored as `http://host` prefix + SHA-256 (no developer test credentials in the
  source). Patching results are byte-identical to 0.1.0; installs patched by 0.1.0 are recognised and restorable.
- Version shown in the window title and `tef-modder-cli --version`; manifest version generated from `Cargo.toml`.
- README: troubleshooting section for "Connect does nothing".

Re-apply after upgrading if the game folder path has non-English characters.

## 0.1.0 - 2026-11-29
First release: custom server, local copies of the startup files (offline bootstrap), Restore default, Verify,
symbol placeholder; GUI and CLI.
