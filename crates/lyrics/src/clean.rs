//! Limpia títulos y artistas como los publican YouTube y compañía.

/// Quita "(Official Video)", "[4K]", "ft. …" y similares.
pub fn title(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;
    for c in s.chars() {
        match c {
            '(' | '[' | '【' => depth += 1,
            ')' | ']' | '】' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let lower = out.to_lowercase();
    let cut = [" ft.", " feat.", " ft ", " feat ", " | "]
        .iter()
        .filter_map(|p| lower.find(p))
        .min();
    if let Some(i) = cut {
        out.truncate(i);
    }
    squash(&out)
}

/// Quita "VEVO", " - Topic" y "Official" de los nombres de canal.
pub fn artist(s: &str) -> String {
    let mut a = s.trim().to_string();
    for suffix in [" - Topic", "VEVO", " Official", "Official"] {
        if let Some(stripped) = a.strip_suffix(suffix) {
            a = stripped.to_string();
        }
    }
    squash(&a)
}

/// "Artista - Título" → (artista, título).
pub fn split_artist_title(s: &str) -> Option<(String, String)> {
    let (a, t) = s.split_once(" - ").or_else(|| s.split_once(" – "))?;
    let (a, t) = (squash(a), squash(t));
    (!a.is_empty() && !t.is_empty()).then_some((a, t))
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_youtube_titles() {
        assert_eq!(
            title("Toto - Hold The Line (Official Video) [HD]"),
            "Toto - Hold The Line"
        );
        assert_eq!(title("Song ft. Someone"), "Song");
        assert_eq!(artist("TotoVEVO"), "Toto");
        assert_eq!(artist("Toto - Topic"), "Toto");
        assert_eq!(
            split_artist_title("Toto - Hold The Line"),
            Some(("Toto".into(), "Hold The Line".into()))
        );
    }
}
