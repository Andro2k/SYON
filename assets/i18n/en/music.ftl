# Music screen: what is playing, requesting a track, the queue and the playlists.
music-enabled = Enable music
music-overlay-copy = Copy overlay
music-overlay-copied = Overlay copied
music-overlay-size = Overlay size
music-overlay-layout-wide = Wide
music-overlay-layout-square = Square
music-overlay-layout-compact = Compact
music-overlay-layout-bar = Bar
music-disabled = Music is turned off. Turn it on with the switch below or from Settings.
music-loading = Reading the playlists…
music-launch-failed = Could not launch the command: { $error }
music-streamer = Streamer
music-cancel = Cancel
music-delete = Delete

music-nothing-playing = Nothing is playing. Request a track or send a playlist to the queue.
music-paused = Paused
music-requested-by = Requested by { $name }
music-pause = Pause
music-resume = Resume
music-skip = Skip
music-previous = Previous
music-shuffle = Shuffle
music-repeat-off = Repeat: off
music-repeat-all = Repeat the queue
music-repeat-one = Repeat this track
music-last-failure = The last track failed: { $reason }

music-request-title = Request a track
music-request-hint = Search for a song or paste a YouTube link
music-request = Add to the queue

music-queue-title = Queue ({ $count })
music-queue-empty = No tracks are waiting.

music-playlists-title = Playlists
music-playlists-empty = There are no playlists yet. Create one with any name you like.
music-playlists-read-failed = Could not read the playlists: { $reason }
music-playlist-name-hint = Name of the new playlist
music-playlist-create = Create
music-playlist-add-hint = Search for a song or paste a link to add it
music-playlist-add = Add
music-playlist-play = Play
music-playlist-play-first = Play first
music-playlist-remove = Remove
music-playlist-empty = This playlist has no tracks.
music-delete-title = Delete the playlist { $name }?
music-delete-description = It is deleted with all its tracks. The queue does not change.

music-feedback-disabled = Music is turned off.
music-feedback-queued = “{ $title }” joins the queue at position { $position }.
music-feedback-created = Playlist { $name } created.
music-feedback-deleted = Playlist { $name } deleted.
music-feedback-added = “{ $title }” added to { $name }.
music-feedback-removed = “{ $title }” removed from { $name }.
music-feedback-playlist-queued = { $name }: { $queued } in the queue, { $skipped } not added.

music-now-title = Now playing
music-recent-title = Recently played
music-recent-empty = Nothing has played yet. What plays will appear here.
music-trending-title = Trending
music-trending-empty = There are not enough plays yet for a ranking.
music-plays = { $count } plays
music-queue-remove = Remove from the queue
music-queue-save = Add to a playlist
music-queue-no-playlists = Create a playlist first
music-playlist-count = { $count ->
    [one] { $count } song
   *[other] { $count } songs
}
music-limits = Request limits
music-limit-queue = Maximum songs in the queue
music-limit-user = Waiting songs per person
music-limit-cooldown = Seconds between requests from one person
music-limit-duration = Maximum minutes per song
music-limit-size = Maximum size per song (MB)
music-limit-persist = Keep the queue after closing SYON
