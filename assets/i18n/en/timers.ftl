# Timers screen (design 031).
timers-count = { $total } of { $max } timers
timers-new = New timer
timers-empty = There are no timers yet. Create one so SYON sends a message to the chat every so often.
timers-launch-failed = Could not launch the command: { $error }

timers-status-active = Active
timers-status-off = Off
timers-every = Every { $minutes } min
timers-every-lines = Every { $minutes } min and at least { $lines } chat lines
timers-messages = Messages: { $count }
timers-next-off = It does not send while it is off
timers-next-in = Next send in { $minutes } min { $seconds } s
timers-next-in-seconds = Next send in { $seconds } s
timers-next-lines = Waiting for { $lines } more chat lines
timers-next-soon = It is due to send in a few seconds
timers-next-unknown = It will be shown once the timer starts counting

timers-edit = Edit
timers-remove = Remove
timers-remove-title = Remove “{ $name }”?
timers-remove-description = SYON will stop sending this message. This cannot be undone.
timers-cancel = Cancel
timers-save = Save

timers-form-new-title = New timer
timers-form-edit-title = Edit “{ $name }”
timers-form-name = Name
timers-form-name-hint = For example: Socials
timers-form-messages = Messages
timers-form-messages-hint = One per line, up to { $max }. With several, SYON sends one at a time, in order.
timers-form-interval = Minutes between sends
timers-form-interval-hint = Between { $min } and { $max } minutes.
timers-form-lines = Minimum chat lines
timers-form-lines-hint = Messages from people that must arrive between one send and the next. With 0, none are required.
timers-form-platforms = Platforms
timers-form-enabled = Active

timers-interval-invalid = The interval must be a whole number of minutes.
timers-lines-invalid = The chat lines must be a whole number.
