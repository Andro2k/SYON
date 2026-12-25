use syon_app::{MediaCommand, MediaSession, NowPlaying};
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Media::Playback::MediaPlayer;
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
};
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::core::{HSTRING, Result};

use crate::CommandHandler;

pub(crate) struct Smtc {
    // Los controles se piden a un reproductor de Windows que no reproduce nada: así no hace falta una ventana.
    _player: MediaPlayer,
    controls: SystemMediaTransportControls,
}

impl Smtc {
    pub(crate) fn new(on_command: CommandHandler) -> Result<Self> {
        let player = MediaPlayer::new()?;
        player.CommandManager()?.SetIsEnabled(false)?;
        let controls = player.SystemMediaTransportControls()?;
        controls.SetIsEnabled(false)?;
        controls.SetIsPlayEnabled(true)?;
        controls.SetIsPauseEnabled(true)?;
        controls.SetIsNextEnabled(true)?;
        controls.SetIsPreviousEnabled(true)?;
        controls.ButtonPressed(&TypedEventHandler::<
            SystemMediaTransportControls,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_, args| {
            let Some(args) = args.as_ref() else {
                return Ok(());
            };
            let command = match args.Button()? {
                SystemMediaTransportControlsButton::Play => MediaCommand::Play,
                SystemMediaTransportControlsButton::Pause => MediaCommand::Pause,
                SystemMediaTransportControlsButton::Next => MediaCommand::Next,
                SystemMediaTransportControlsButton::Previous => MediaCommand::Previous,
                _ => return Ok(()),
            };
            on_command(command);
            Ok(())
        }))?;
        Ok(Self {
            _player: player,
            controls,
        })
    }

    fn show(&self, playing: Option<&NowPlaying>) -> Result<()> {
        let updater = self.controls.DisplayUpdater()?;
        updater.ClearAll()?;
        let Some(playing) = playing else {
            updater.Update()?;
            self.controls
                .SetPlaybackStatus(MediaPlaybackStatus::Closed)?;
            return self.controls.SetIsEnabled(false);
        };
        self.controls.SetIsEnabled(true)?;
        updater.SetType(MediaPlaybackType::Music)?;
        let music = updater.MusicProperties()?;
        music.SetTitle(&HSTRING::from(playing.title.as_str()))?;
        music.SetArtist(&HSTRING::from(playing.artist.as_str()))?;
        if let Some(thumbnail) = &playing.thumbnail {
            let uri = Uri::CreateUri(&HSTRING::from(thumbnail.as_str()))?;
            updater.SetThumbnail(&RandomAccessStreamReference::CreateFromUri(&uri)?)?;
        }
        updater.Update()?;
        self.controls.SetPlaybackStatus(if playing.paused {
            MediaPlaybackStatus::Paused
        } else {
            MediaPlaybackStatus::Playing
        })
    }
}

impl MediaSession for Smtc {
    fn update(&self, playing: Option<&NowPlaying>) {
        if let Err(error) = self.show(playing) {
            log::warn!("música: no se pudieron actualizar los controles multimedia: {error}");
        }
    }
}
