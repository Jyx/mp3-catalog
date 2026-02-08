use crate::models::Track;
use anyhow::Result;
use std::fs::File;
use std::io::Write;
use std::path::Path;

pub fn generate_m3u(tracks: &[Track], output_path: &Path, base_path: &Path) -> Result<()> {
    let mut file = File::create(output_path)?;

    writeln!(file, "#EXTM3U")?;
    writeln!(file, "#PLAYLIST:Music Catalog")?;

    for track in tracks {
        let duration = track.duration.map(|d| d.as_secs()).unwrap_or(0);
        let display_title = track.display_title();
        let display_artist = track.display_artist();

        writeln!(
            file,
            "#EXTINF:{},{} - {}",
            duration, display_artist, display_title
        )?;

        let relative_path = track.relative_path(base_path);
        writeln!(file, "{}", relative_path)?;
    }

    Ok(())
}
