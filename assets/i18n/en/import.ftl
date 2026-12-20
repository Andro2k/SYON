# Import from MiniKick: the Settings group and button, and the dialog that opens with the backup (design 030).
import-group = Import from MiniKick
import-item-title = MiniKick backup
import-item-description = Choose the JSON file; a window opens where you see what comes in before importing.
import-dialog-title = Import from MiniKick
import-group-description = Brings rewards, commands and timers from a MiniKick JSON backup. Before anything is written you see what is added, what is replaced and what is skipped, and SYON keeps a copy of settings.toml.
import-choose = Choose backup…
import-reading = Reading the backup…
import-working = Working…
import-source = MiniKick backup { $version }
import-source-unknown = MiniKick backup
import-file = File: { $name }

import-category-rewards = Rewards
import-category-commands = Commands
import-category-builtins = Built-in commands
import-category-timers = Timers
import-tally = { $added } new, { $replaced } replaced, { $skipped } skipped (the backup has { $total })
import-tally-done = { $added } new, { $replaced } replaced, { $skipped } skipped

import-replace = Replace what already exists with the same key
import-replace-hint = Unchecked, what already exists is kept and repeated items are skipped.
import-missing-media = { $missing } of { $total } rewards point to a file that does not exist on this computer: they are imported anyway, but they will not play until you fix the path in Rewards.

import-issues-title = Not imported from the backup
import-issues-more = … and { $count } more
import-issue-line = { $category } “{ $item }”: { $reason }
import-issue-no-equivalent = it has no equivalent in SYON
import-issue-invalid-pattern = the pattern does not work in SYON: { $detail }
import-issue-repeated = it repeats another one in the backup

import-left-out-title = Not imported
import-left-settings = { $count } settings: everyone configures them in SYON
import-left-widgets = { $count } widgets: everyone configures them in SYON
import-left-playlists = { $count } playlists: everyone creates them in SYON
import-left-alerts = { $count } follow alerts: SYON has no such overlays
import-left-spam-filters = { $count } spam filters with penalties: SYON has no equivalent
import-left-schedules = { $count } title and category schedules: SYON has no equivalent
import-left-webhooks = { $count } webhooks: their addresses are encrypted for the Windows account that exported them; type them again in Connections

import-notes-title = Notices
import-nothing = With this selection nothing would change.
import-apply = Import
import-cancel = Cancel
import-done-title = Import finished
import-done-backup = Copy of the previous settings: { $path }
import-done-reload-failed = It was imported, but the changes could not be applied right away: { $error }. Close SYON and open it again.
import-close = Close
