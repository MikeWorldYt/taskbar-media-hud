//! Letras de canciones desde [LRCLIB](https://lrclib.net) (gratis, sin clave).
//!
//! `fetch` es bloqueante: llamarlo fuera del hilo de la UI.

mod clean;
mod lrc;

use serde::{Deserialize, Serialize};

pub use lrc::parse_lrc;

const API: &str = "https://lrclib.net/api";
const USER_AGENT: &str = concat!(
    "taskbar-media-hud/",
    env!("CARGO_PKG_VERSION"),
    " (https://github.com/MikeWorldYt/taskbar-media-hud)"
);

/// Qué está sonando, tal como lo informa la app.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    pub title: String,
    pub artist: String,
    #[serde(default)]
    pub album: String,
    /// 0 = desconocida.
    #[serde(default)]
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lyrics {
    /// Líneas con marca de tiempo, si LRCLIB las tiene.
    pub synced: Option<Vec<Line>>,
    /// Texto sin tiempos.
    pub plain: Option<String>,
    pub instrumental: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Record {
    #[serde(default)]
    duration: f64,
    #[serde(default)]
    instrumental: bool,
    plain_lyrics: Option<String>,
    synced_lyrics: Option<String>,
}

impl Record {
    fn into_lyrics(self) -> Option<Lyrics> {
        let synced = self
            .synced_lyrics
            .as_deref()
            .map(parse_lrc)
            .filter(|l| !l.is_empty());
        let plain = self.plain_lyrics.filter(|p| !p.trim().is_empty());
        if synced.is_none() && plain.is_none() && !self.instrumental {
            return None;
        }
        Some(Lyrics {
            synced,
            plain,
            instrumental: self.instrumental,
        })
    }
}

/// Busca la letra. `Ok(None)` = no hay; `Err` = fallo de red.
pub fn fetch(q: &Query) -> Result<Option<Lyrics>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .user_agent(USER_AGENT)
        .timeout_global(Some(std::time::Duration::from_secs(8)))
        .http_status_as_error(false)
        .build()
        .into();

    let title = clean::title(&q.title);
    let artist = clean::artist(&q.artist);
    let secs = q.duration_ms / 1000;

    // 1) Coincidencia exacta (la más fiable para Spotify y similares).
    if !title.is_empty() && !artist.is_empty() && secs > 0 {
        let mut req = agent
            .get(format!("{API}/get"))
            .query("track_name", &title)
            .query("artist_name", &artist)
            .query("duration", secs.to_string());
        if !q.album.trim().is_empty() {
            req = req.query("album_name", q.album.trim());
        }
        if let Some(rec) = get_json::<Record>(req)? {
            if let Some(l) = rec.into_lyrics() {
                return Ok(Some(l));
            }
        }
    }

    // 2) Búsqueda: primero título + artista; luego "Artista - Título" partido
    //    (vídeos de YouTube, donde el artista es el canal).
    let mut tries: Vec<(String, String)> = Vec::new();
    if !title.is_empty() {
        tries.push((title.clone(), artist.clone()));
    }
    if let Some((a, t)) = clean::split_artist_title(&title) {
        tries.push((t, a));
    }
    for (t, a) in tries {
        let mut req = agent.get(format!("{API}/search")).query("track_name", &t);
        if !a.is_empty() {
            req = req.query("artist_name", &a);
        }
        if let Some(list) = get_json::<Vec<Record>>(req)? {
            if let Some(l) = best(list, secs) {
                return Ok(Some(l));
            }
        }
    }
    Ok(None)
}

/// Elige el resultado más cercano en duración, prefiriendo los sincronizados.
fn best(list: Vec<Record>, secs: u64) -> Option<Lyrics> {
    let mut list: Vec<Record> = list
        .into_iter()
        .filter(|r| secs == 0 || r.duration <= 0.0 || (r.duration - secs as f64).abs() <= 8.0)
        .collect();
    list.sort_by_key(|r| {
        (
            r.synced_lyrics.is_none(),
            (r.duration - secs as f64).abs() as u64,
        )
    });
    list.into_iter().find_map(Record::into_lyrics)
}

fn get_json<T: serde::de::DeserializeOwned>(
    req: ureq::RequestBuilder<ureq::typestate::WithoutBody>,
) -> Result<Option<T>, String> {
    let mut res = req.call().map_err(|e| e.to_string())?;
    match res.status().as_u16() {
        200 => res
            .body_mut()
            .read_json::<T>()
            .map(Some)
            .map_err(|e| e.to_string()),
        404 => Ok(None),
        s => Err(format!("LRCLIB respondió {s}")),
    }
}
