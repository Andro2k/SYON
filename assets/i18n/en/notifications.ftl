# Alerts that appear at the top right when a channel event happens (follower, subscription, gift, redemption and stream).
toast-followed-title = New follower
toast-followed-message = { $user } started following you on { $platform }.

toast-subscription-title = Subscription
toast-subscription-message = { $months ->
[one] { $user } subscribed on { $platform }.
*[other] { $user } subscribed on { $platform }: { $months } months.
}

toast-gifted-title = Gifted subscriptions
toast-gifted-message = { $gifter } gifted { $count ->
[one] a subscription
*[other] { $count } subscriptions
} on { $platform }.

toast-reward-title = Reward redeemed
toast-reward-message = { $user } redeemed “{ $title }” on { $platform }.

toast-stream-started-title = Stream started
toast-stream-started-message = The stream started on { $platform }.
toast-stream-started-titled = The stream started on { $platform }: { $title }

toast-stream-ended-title = Stream ended
toast-stream-ended-message = The { $platform } stream ended.

toast-connected-title = Platform connected
toast-connected-message = { $platform } is connected.

toast-command-created-title = Command created
toast-command-created-message = { $name } was created.
toast-command-edited-title = Command edited
toast-command-edited-message = The changes to { $name } were saved.
toast-command-deleted-title = Command deleted
toast-command-deleted-message = { $name } was deleted.
toast-command-enabled-title = Command enabled
toast-command-enabled-message = { $name } now replies in the chat.
toast-command-disabled-title = Command disabled
toast-command-disabled-message = { $name } stopped replying in the chat.

toast-mapping-created-title = Reward created
toast-mapping-created-message = “{ $title }” from { $platform } was linked to a media file.
toast-mapping-edited-title = Reward edited
toast-mapping-edited-message = The changes to “{ $title }” on { $platform } were saved.
toast-mapping-deleted-title = Reward removed
toast-mapping-deleted-message = The link for “{ $title }” on { $platform } was removed.

toast-update-title = A new version is available
toast-update-message = SYON { $version } is available. Install it from Settings → About.
toast-updating-title = Updating SYON
toast-updating-message = Downloading the new version. SYON will close and reopen when it finishes.
toast-update-failed-title = Could not update
toast-update-failed-message = { $error }

toast-webhook-created-title = Webhook created
toast-webhook-created-message = The destination “{ $name }” was added.
toast-webhook-edited-title = Webhook edited
toast-webhook-edited-message = The changes to “{ $name }” were saved.
toast-webhook-deleted-title = Webhook deleted
toast-webhook-deleted-message = The destination “{ $name }” was removed.
toast-webhook-enabled-title = Webhook enabled
toast-webhook-enabled-message = “{ $name }” receives events again.
toast-webhook-disabled-title = Webhook disabled
toast-webhook-disabled-message = “{ $name }” stopped receiving events.
toast-webhook-test-ok-title = Test sent
toast-webhook-test-ok-message = “{ $name }” answered the test correctly.
toast-webhook-test-failed-title = The test failed
toast-webhook-test-failed-message = “{ $name }” did not answer the test correctly. The details are in Webhooks.

toast-timer-created-title = Timer created
toast-timer-created-message = { $name } was created.
toast-timer-edited-title = Timer edited
toast-timer-edited-message = The changes to { $name } were saved.
toast-timer-deleted-title = Timer deleted
toast-timer-deleted-message = { $name } was deleted.
toast-timer-enabled-title = Timer enabled
toast-timer-enabled-message = { $name } sends messages to the chat again.
toast-timer-disabled-title = Timer disabled
toast-timer-disabled-message = { $name } stopped sending messages to the chat.

toast-music-title = Music
toast-music-failed-title = Music problem

toast-voice-downloaded-title = Voice downloaded
toast-voice-downloaded-message = The voice { $name } is ready to use.
toast-voice-removed-title = Voice removed
toast-voice-removed-message = The voice { $name } was deleted from this computer.
toast-voice-failed-title = Voice error
toast-voice-failed-message = { $error }

toast-disconnected-title = Platform disconnected
toast-disconnected-message = { $platform } was disconnected.

toast-reward-save-failed-title = Could not save the reward
toast-reward-save-failed-message = { $error }

toast-chat-not-sent-title = Message not sent
toast-chat-not-sent-message = It was not sent to { $platform }: { $reason }
toast-chat-no-platform-title = No platforms connected
toast-chat-no-platform-message = Connect Kick or Twitch in Settings → Connections to send messages.
toast-chat-send-failed-title = Could not send
toast-chat-send-failed-message = Could not launch the send: { $error }

toast-settings-failed-title = Settings were not saved
toast-settings-failed-message = { $error }
toast-import-failed-title = Could not import the backup
toast-import-failed-message = { $error }
toast-rewards-failed-title = Rewards error
toast-rewards-failed-message = { $error }
toast-webhook-failed-title = Webhooks error
toast-webhook-failed-message = { $error }

toast-log-copied-title = Line copied
toast-log-copied-message = The log line is on the clipboard.

toast-report-sent-title = Report sent
toast-report-sent-message = Thank you: the report reached the people who maintain SYON.
toast-report-saved-title = Report saved
toast-report-saved-message = { $name } was saved.
toast-report-failed-title = The report failed
toast-report-failed-message = { $error }

# Notifications screen: the history of this session's alerts.
notifications-title = Notifications
notifications-lead = Here you will find this session's alerts in case you did not get to see them. They are cleared when you close SYON.
notifications-count = Saved alerts: { $count }
notifications-clear = Clear all
notifications-dismiss = Remove
notifications-empty-title = There are no notifications
notifications-empty-lead = When an alert arrives (followers, subscriptions, redemptions…) you will see it here even if it closed by itself.
notifications-age-now = Just now
notifications-age-minutes = { $count } min ago
notifications-age-hours = { $count } h ago
notifications-age-days = { $count } d ago
