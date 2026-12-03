//! Hilo dueño del `SessionManager` de GSMTC.
//!
//! Recibe órdenes por un canal y cada `POLL` lee el estado de la sesión activa.
//! v0.1 usa polling por simplicidad; el paso a eventos nativos
//! (`CurrentSessionChanged`, `MediaPropertiesChanged`, `PlaybackInfoChanged`)
//! está en el roadmap de `spec/spec.md`.

use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use windows::core::Result as WinResult;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as SessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
};
use windows::Media::MediaPlaybackAutoRepeatMode as RepeatMode;

use crate::{thumbnail, Command, MediaState, Repeat};

const POLL: Duration = Duration::from_millis(500);
/// Relecturas de la carátula tras cambiar de pista (desde el cambio): los navegadores
/// la publican tarde o dejan un rato la de la pista anterior.
const THUMB_REFRESH: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(3),
    Duration::from_secs(8),
];
/// Mientras no haya carátula se reintenta cada tanto.
const THUMB_RETRY: Duration = Duration::from_secs(2);

pub fn run<F>(rx: Receiver<Command>, mut on_change: F) -> WinResult<()>
where
    F: FnMut(&MediaState),
{
    let mut w = Worker {
        manager: SessionManager::RequestAsync()?.get()?,
        pinned: None,
        thumb_key: String::new(),
        thumb: None,
        thumb_since: Instant::now(),
        thumb_reads: 0,
        thumb_last: Instant::now(),
    };

    let mut last: Option<MediaState> = None;
    loop {
        match rx.recv_timeout(POLL) {
            Ok(cmd) => {
                if let Err(e) = w.handle(cmd) {
                    eprintln!("orden {cmd:?} falló: {e:?}");
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }

        let state = w.read_state().unwrap_or_default();
        if last.as_ref() != Some(&state) {
            on_change(&state);
            last = Some(state);
        }
    }
}

struct Worker {
    manager: SessionManager,
    /// Fuente fijada a mano con `CycleSource`. `None` = la que elija Windows.
    pinned: Option<String>,
    thumb_key: String,
    thumb: Option<String>,
    /// Cuándo cambió la pista, cuántas relecturas se hicieron y cuándo fue la última.
    thumb_since: Instant,
    thumb_reads: usize,
    thumb_last: Instant,
}

impl Worker {
    fn sessions(&self) -> Vec<Session> {
        self.manager
            .GetSessions()
            .map(|v| v.into_iter().collect())
            .unwrap_or_default()
    }

    fn active(&mut self) -> Option<Session> {
        if let Some(id) = self.pinned.clone() {
            let found = self
                .sessions()
                .into_iter()
                .find(|s| app_id(s).as_deref() == Some(id.as_str()));
            if found.is_some() {
                return found;
            }
            // La app fijada se cerró: volvemos a la sesión que elija Windows.
            self.pinned = None;
        }
        self.manager.GetCurrentSession().ok()
    }

    fn handle(&mut self, cmd: Command) -> WinResult<()> {
        if cmd == Command::CycleSource {
            self.cycle_source();
            return Ok(());
        }

        let Some(s) = self.active() else {
            return Ok(());
        };
        match cmd {
            Command::TogglePlayPause => s.TryTogglePlayPauseAsync()?.get()?,
            Command::Next => s.TrySkipNextAsync()?.get()?,
            Command::Previous => s.TrySkipPreviousAsync()?.get()?,
            Command::Seek { position_ms } => {
                // La posición que pide Windows es absoluta (en ticks), como StartTime.
                let start = s.GetTimelineProperties()?.StartTime()?.Duration;
                let ticks = start + position_ms as i64 * TICKS_PER_MS;
                s.TryChangePlaybackPositionAsync(ticks)?.get()?
            }
            Command::ToggleShuffle => {
                let on = s
                    .GetPlaybackInfo()?
                    .IsShuffleActive()
                    .and_then(|r| r.Value());
                s.TryChangeShuffleActiveAsync(!on.unwrap_or(false))?.get()?
            }
            Command::CycleRepeat => {
                let mode = s
                    .GetPlaybackInfo()?
                    .AutoRepeatMode()
                    .and_then(|r| r.Value());
                let next = match mode.unwrap_or(RepeatMode::None) {
                    RepeatMode::List => RepeatMode::Track,
                    RepeatMode::Track => RepeatMode::None,
                    _ => RepeatMode::List,
                };
                s.TryChangeAutoRepeatModeAsync(next)?.get()?
            }
            Command::CycleSource => unreachable!(),
        };
        Ok(())
    }

    fn cycle_source(&mut self) {
        let sessions = self.sessions();
        if sessions.is_empty() {
            return;
        }
        let current = self.active().and_then(|s| app_id(&s));
        let idx = sessions
            .iter()
            .position(|s| app_id(s) == current)
            .map(|i| (i + 1) % sessions.len())
            .unwrap_or(0);
        self.pinned = app_id(&sessions[idx]);
    }

    fn read_state(&mut self) -> WinResult<MediaState> {
        let session_count = self.sessions().len();
        let Some(s) = self.active() else {
            return Ok(MediaState {
                session_count,
                ..Default::default()
            });
        };

        let source = app_id(&s);
        let props = s.TryGetMediaPropertiesAsync()?.get()?;
        let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
        let artist = props.Artist().map(|h| h.to_string()).unwrap_or_default();
        let album = props
            .AlbumTitle()
            .map(|h| h.to_string())
            .unwrap_or_default();
        let info = s.GetPlaybackInfo().ok();
        let playing = info
            .as_ref()
            .and_then(|i| i.PlaybackStatus().ok())
            .is_some_and(|st| st == PlaybackStatus::Playing);
        let can_seek = info
            .as_ref()
            .and_then(|i| i.Controls().ok())
            .and_then(|c| c.IsPlaybackPositionEnabled().ok())
            .unwrap_or(false);
        let controls = info.as_ref().and_then(|i| i.Controls().ok());
        let shuffle = controls
            .as_ref()
            .and_then(|c| c.IsShuffleEnabled().ok())
            .unwrap_or(false)
            .then(|| {
                info.as_ref()
                    .and_then(|i| i.IsShuffleActive().ok())
                    .and_then(|r| r.Value().ok())
                    .unwrap_or(false)
            });
        let repeat = controls
            .as_ref()
            .and_then(|c| c.IsRepeatEnabled().ok())
            .unwrap_or(false)
            .then(|| {
                match info
                    .as_ref()
                    .and_then(|i| i.AutoRepeatMode().ok())
                    .and_then(|r| r.Value().ok())
                {
                    Some(RepeatMode::Track) => Repeat::Track,
                    Some(RepeatMode::List) => Repeat::List,
                    _ => Repeat::None,
                }
            });
        let timeline = read_timeline(&s).unwrap_or_default();

        // La carátula se lee al cambiar de pista, se relee unas pocas veces
        // después y, si sigue sin haber, se reintenta cada `THUMB_RETRY`.
        let key = format!("{source:?}|{title}|{artist}");
        let now = Instant::now();
        let reread = if key != self.thumb_key {
            self.thumb_key = key;
            self.thumb_since = now;
            self.thumb_reads = 0;
            true
        } else if let Some(at) = THUMB_REFRESH.get(self.thumb_reads) {
            now.duration_since(self.thumb_since) >= *at
        } else {
            self.thumb.is_none() && now.duration_since(self.thumb_last) >= THUMB_RETRY
        };
        if reread {
            if now != self.thumb_since {
                self.thumb_reads += 1;
            }
            self.thumb_last = now;
            match thumbnail::read(&props) {
                Ok(Some(t)) => self.thumb = Some(t),
                Ok(None) => {
                    // Al cambiar de pista no se conserva la carátula anterior.
                    if self.thumb_reads == 0 {
                        self.thumb = None;
                    }
                }
                Err(e) => {
                    eprintln!("carátula: {e:?}");
                    if self.thumb_reads == 0 {
                        self.thumb = None;
                    }
                }
            }
        }

        Ok(MediaState {
            source,
            title,
            artist,
            album,
            playing,
            thumbnail: self.thumb.clone(),
            session_count,
            position_ms: timeline.position_ms,
            duration_ms: timeline.duration_ms,
            updated_at_ms: timeline.updated_at_ms,
            can_seek,
            shuffle,
            repeat,
        })
    }
}

fn app_id(s: &Session) -> Option<String> {
    s.SourceAppUserModelId().ok().map(|h| h.to_string())
}

/// Un tick de WinRT son 100 ns.
const TICKS_PER_MS: i64 = 10_000;
/// Diferencia entre 1601-01-01 (época de `DateTime`) y 1970-01-01, en ticks.
const UNIX_EPOCH_TICKS: i64 = 116_444_736_000_000_000;

#[derive(Default)]
struct Timeline {
    position_ms: u64,
    duration_ms: u64,
    updated_at_ms: i64,
}

fn read_timeline(s: &Session) -> WinResult<Timeline> {
    let t = s.GetTimelineProperties()?;
    let start = t.StartTime()?.Duration;
    let end = t.EndTime()?.Duration;
    let position = t.Position()?.Duration;
    let updated = t.LastUpdatedTime()?.UniversalTime;

    let ms = |ticks: i64| (ticks.max(0) / TICKS_PER_MS) as u64;
    Ok(Timeline {
        position_ms: ms(position - start),
        duration_ms: ms(end - start),
        updated_at_ms: if updated > 0 {
            (updated - UNIX_EPOCH_TICKS) / TICKS_PER_MS
        } else {
            0
        },
    })
}
