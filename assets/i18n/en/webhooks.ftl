# Outgoing webhooks: Settings → Connections panel and the form for a new destination.
webhooks-loading = Reading the destinations…
webhooks-read-failed = Could not read the destinations: { $reason }
webhooks-empty = There are no destinations yet. Add one so SYON notifies Discord or your own receiver.
webhooks-launch-failed = Could not launch the command: { $error }
webhooks-error-not-found = That destination no longer exists.

webhooks-add = Add webhook
webhooks-refresh = Refresh
webhooks-test = Test
webhooks-remove = Remove
webhooks-remove-title = Remove the destination { $name }?
webhooks-remove-description = SYON will stop sending it events. The address and the secret are deleted from webhooks.toml.
webhooks-cancel = Cancel
webhooks-save = Save

webhooks-status-active = Active
webhooks-status-disabled = Disabled
webhooks-signed = signed with a secret
webhooks-unsigned = unsigned

webhooks-test-sending = Sending the test…
webhooks-test-ok = Test passed: the destination answered { $status } in { $millis } ms.
webhooks-test-failed = Test failed ({ $millis } ms): { $reason }
webhooks-test-status = the destination answered { $status }

webhooks-format-generic = Generic
webhooks-platform-app = SYON

webhooks-event-subscription = Subscription
webhooks-event-sub-gift = Gifted subscriptions
webhooks-event-follow = New follower
webhooks-event-followers = Total followers
webhooks-event-reward = Reward redeemed
webhooks-event-stream-started = Stream started
webhooks-event-stream-ended = Stream ended
webhooks-event-chat = Chat message
webhooks-event-music = Song
webhooks-event-test = Test

webhooks-form-title = New webhook
webhooks-form-name = Name
webhooks-form-name-hint = For example, the channel's Discord
webhooks-form-url = Address
webhooks-form-url-hint = An http or https address. For a saved destination only the host is shown; Discord requires https.
webhooks-form-format = Payload format
webhooks-form-secret = Signing secret
webhooks-form-secret-hint = A new one was generated: copy it into your receiver now, because it is not shown again. Leave it empty to not sign.
webhooks-form-events = Events it receives
webhooks-form-platforms = Sources

webhooks-edit = Edit
webhooks-edit-title = Edit { $name }
webhooks-form-url-keep = Unchanged ({ $host })
webhooks-form-url-edit-hint = Leave it empty to keep the saved address; type a new one to change it. For security it is not shown again.
webhooks-form-secret-keep = Unchanged (signed with a secret)
webhooks-form-secret-none = Unchanged (unsigned)
webhooks-form-secret-edit-hint = Leave it empty to keep the current secret. Type one or generate a new one to change it; it is not shown again.
webhooks-form-secret-generate = Generate
webhooks-form-secret-remove = Remove the signature
