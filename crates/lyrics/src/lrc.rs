use crate::Line;

/// Convierte texto LRC (`[mm:ss.xx]texto`) en líneas ordenadas por tiempo.
/// Una línea puede llevar varias marcas; las etiquetas sin tiempo se ignoran.
pub fn parse_lrc(src: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for raw in src.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else { break };
            match parse_time(&stripped[..end]) {
                Some(t) => times.push(t),
                None => break,
            }
            rest = stripped[end + 1..].trim_start();
        }
        let text = rest.trim().to_string();
        out.extend(times.into_iter().map(|time_ms| Line {
            time_ms,
            text: text.clone(),
        }));
    }
    out.sort_by_key(|l| l.time_ms);
    out
}

fn parse_time(tag: &str) -> Option<u64> {
    let (m, s) = tag.split_once(':')?;
    let m: u64 = m.trim().parse().ok()?;
    let s: f64 = s.trim().parse().ok()?;
    if !(0.0..60.0).contains(&s) {
        return None;
    }
    Some(m * 60_000 + (s * 1000.0).round() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lines_and_multiple_tags() {
        let l = parse_lrc("[ar:Toto]\n[00:01.50]Hola\n[00:10.00][00:03.25] Otra\n[00:12.00]");
        let got: Vec<_> = l.iter().map(|l| (l.time_ms, l.text.as_str())).collect();
        assert_eq!(
            got,
            vec![(1500, "Hola"), (3250, "Otra"), (10000, "Otra"), (12000, "")]
        );
    }
}
