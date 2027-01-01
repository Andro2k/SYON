# Settings screen: pages, groups and options.
settings-page-connections = Connections
settings-page-appearance = Appearance
settings-page-general = General

settings-connections-group = Platforms
settings-connections-description = Connect each platform separately. Whatever stays connected reconnects by itself when SYON opens.
settings-connections-connect = Connect
settings-youtube-help = Paste the stream link, or @handle to follow the channel's streams. Read-only chat.
settings-youtube-placeholder = Stream link or @handle
settings-connections-disconnect = Disconnect

settings-webhooks-group = Outgoing webhooks
settings-webhooks-description = Announces subscriptions, followers, redemptions and more to Discord or to your own receiver, with a queue, retries and an HMAC signature.

settings-theme-group = Theme
settings-theme-description = Tap a theme to apply it. “System” follows the light or dark appearance of the system.
settings-theme-system = System
settings-theme-open-folder = Open the folder

settings-language-group = Language
settings-language-title = Interface language
settings-language-description = The languages that come with the application.
settings-language-system = System


settings-window-group = Window
settings-background-title = Keep running in the background
settings-background-description = When the window is closed, SYON minimizes and keeps working.
settings-quit-title = Quit SYON
settings-quit-description = Stops the platforms and closes the application.
settings-quit-button = Quit

settings-open = Open
settings-open-folder = Open folder
settings-show-file = Show file


settings-files-group = Files
settings-files-description = Where SYON keeps its configuration and its log.
settings-files-config-title = Configuration folder
settings-files-settings-title = Settings file
settings-files-log-title = Diagnostic log

settings-page-about = About
settings-about-description = The tools of a Kick and Twitch streamer in a single application: chat, commands, rewards, music, voice and widgets for OBS.
settings-about-version-title = Version
settings-update-title = Updates
settings-update-idle = Check whether there is a newer version of SYON.
settings-update-checking = Checking…
settings-update-current = You have the latest version.
settings-update-none = No version has been published yet.
settings-update-available = Version { $version } is available.
settings-update-failed = Could not check: { $error }
settings-update-check = Check
settings-update-download = Download
settings-about-links-group = Links
settings-about-repository-title = GitHub repository
settings-about-repository-description = Source code, issues and project news.
settings-about-docs-title = Documentation
settings-about-docs-description = The designs, the decisions and the state of the project.
settings-about-license-title = License
settings-about-license-description = GNU GPL v3 or later.
settings-about-credits-group = Credits
settings-about-ui-title = Interface
settings-about-ui-description = Drawn with GPUI and the GPUI Kit components.
settings-about-themes-title = Included themes
settings-about-themes-description = Catppuccin, Gruvbox, macOS Classic and Mellifluous, taken from gpui-kit, and Rosa Pastel, from SYON.
settings-log-group = Log
settings-log-description = How much is kept so you can send a report. It applies when SYON restarts.
settings-log-days-title = Keep for
settings-log-days-option = { $days ->
    [one] { $days } day
   *[other] { $days } days
}
settings-log-size-title = Maximum size
settings-update-install = Update
settings-update-downloading = Downloading and checking…
settings-update-installing = Opening the installer…
settings-check-updates-title = Check for updates on startup
settings-check-updates-description = When SYON opens, it checks whether there is a new version and lets you know. Installing it is always your decision.
settings-auto-install-title = Install updates automatically
settings-auto-install-description = When SYON opens, if there is a new version it is installed without asking and SYON restarts. Windows only, and with “Check for updates on startup” turned on.
settings-about-updates-group = Updates
settings-about-notes-group = What's new
settings-about-notes-new = What's new in version { $version }
settings-about-notes-current = Installed version ({ $version })
settings-about-notes-open = View what's new
settings-about-notes-loading = Loading the release notes…
settings-about-notes-empty = This version has no notes.
settings-about-notes-failed = Could not load the notes. Check your connection.
settings-about-contributors-group = Made with ♥ by
settings-about-contributors-loading = Loading…
settings-about-contributors-empty = There are no contributors to show yet.
settings-about-contributors-failed = Could not load who contributes. Check your connection.
settings-about-copyright = Copyright © 2026 SYON Contributors. SYON comes with no warranty of any kind. It is free software and you may redistribute it under the terms of the GNU General Public License, version 3 or later.

# Welcome
settings-welcome-group = Welcome
settings-welcome-title = See the welcome again
settings-welcome-description = Shows the getting-started menu again: theme, accounts and goals.
settings-welcome-button = Show now
overlay-server-group = Overlays
overlay-server-description = The local server used by OBS browser sources. Changes apply after restarting SYON.
overlay-server-item = Overlay server
overlay-server-port = Port
overlay-server-save = Save port
overlay-server-bad-port = The port must be a number from 1 to 65535.
overlay-server-restart = Restart SYON to apply it.
overlay-server-token-row = Address token
overlay-server-token-row-description = Changes the key included in the addresses pasted in OBS.
overlay-server-token = Regenerate token
overlay-server-token-title = Regenerate the token?
overlay-server-token-description = After restarting SYON, the addresses pasted in OBS will stop working and you will need to copy them again.
overlay-server-cancel = Cancel
obs-group = OBS
obs-description = Reloads the overlays when OBS or SYON opens, in any order.
obs-enabled = Connect to OBS
obs-port = WebSocket port
obs-password = WebSocket password
obs-password-description = In OBS: Tools → WebSocket Server Settings.
obs-status-off = Disconnected. The overlay server must be on.
obs-status-waiting = Waiting for OBS…
obs-status-bad-password = OBS rejected the password.
obs-status-connected = Connected. Overlays reloaded: { $count }.
