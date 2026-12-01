//! `cargo run -p lyrics --example fetch -- "Título" "Artista" [segundos]`
fn main() {
    let mut args = std::env::args().skip(1);
    let q = lyrics::Query {
        title: args.next().unwrap_or_default(),
        artist: args.next().unwrap_or_default(),
        album: String::new(),
        duration_ms: args.next().and_then(|s| s.parse::<u64>().ok()).unwrap_or(0) * 1000,
    };
    match lyrics::fetch(&q) {
        Ok(Some(l)) => {
            let synced = l.synced.as_ref().map_or(0, Vec::len);
            println!(
                "sincronizadas: {synced} líneas, instrumental: {}",
                l.instrumental
            );
            if let Some(lines) = l.synced {
                for line in lines.iter().take(5) {
                    println!("{:>7} {}", line.time_ms, line.text);
                }
            }
        }
        Ok(None) => println!("sin letra"),
        Err(e) => eprintln!("error: {e}"),
    }
}
