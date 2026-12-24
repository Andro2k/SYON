# Chat screen.
chat-target-all = Send to: all platforms
chat-target-one = Send to: { $platform }
chat-both-platforms = Both platforms
chat-send = Send
chat-choose-platform = Choose which platform to send to
chat-placeholder = Type a message…
chat-jump-to-latest = Jump to the latest message
chat-deleted-by-platform = The platform deleted this message

chat-role-broadcaster = Streamer
chat-role-moderator = Moderator
chat-role-vip = VIP
chat-role-subscriber = Subscriber

# Counters in the list bar.
chat-count =
{ $count ->
[one] { $count } message
*[other] { $count } messages
}
chat-count-with-evicted =
{ $shown ->
[one] { $shown } message
*[other] { $shown } messages
} · { $evicted ->
[one] { $evicted } old one discarded
*[other] { $evicted } old ones discarded
}

# Send errors.

# Chat side panel.
chat-panel-open = Panel
chat-panel-show = Show messages from
chat-tab-moderation = Moderation
chat-tab-spam = Antispam
chat-tab-overlay = Overlay
chat-tab-view = View

chat-add = Add
chat-remove = Remove
chat-mute-user = Mute user
chat-muted-already = User muted
chat-muted-title = Muted users
chat-muted-explain = Their messages are still shown, but they do not trigger commands or widgets.
chat-mute-hint = Username
chat-words-title = Banned words
chat-words-explain = A message containing any of them does not run commands or get read aloud. It is not deleted from the chat.
chat-word-hint = Word or phrase

chat-spam-explain = They limit how often SYON replies. They do not delete messages or punish anyone.

chat-overlay-explain = Add the chat to OBS as a browser source.
chat-overlay-commands = Also show commands
chat-overlay-alerts = Subscription and gift alerts
chat-overlay-roles = Role badges
chat-overlay-mark = Platform mark
chat-overlay-time = Time
chat-overlay-duration = Time on screen
chat-overlay-always = Always
chat-overlay-flow = Flow direction
chat-overlay-flow-up = Up
chat-overlay-flow-down = Down
chat-overlay-flow-row = Horizontal
chat-overlay-copy = Copy address
chat-overlay-copied = Address copied
chat-overlay-connected = Connected overlay screens: { $count }
chat-overlay-off = The overlay server is off. Turn it on in the [overlay] section of settings.toml and restart SYON.
chat-empty = There are no messages yet. They will appear here when someone writes.
chat-popout = Pop out
chat-popout-title = SYON chat
