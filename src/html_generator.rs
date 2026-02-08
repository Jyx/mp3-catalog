use crate::models::Track;
use anyhow::Result;
use std::path::Path;

pub fn generate_html(
    tracks: &[Track],
    output_path: &Path,
    _cover_dir: &Path,
    _base_dir: &Path,
) -> Result<()> {
    let total_duration_secs: u64 = tracks
        .iter()
        .filter_map(|t| t.duration.map(|d| d.as_secs()))
        .sum();
    let total_mins = total_duration_secs / 60;
    let total_hours = total_mins / 60;
    let total_duration = if total_hours > 0 {
        format!("{}h {}m", total_hours, total_mins % 60)
    } else {
        format!("{}m", total_mins)
    };

    let html = format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>Music Catalog</title>
    <style>
        * {{ margin: 0; padding: 0; box-sizing: border-box; }}
        body {{
            font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Oxygen, Ubuntu, Cantarell, sans-serif;
            background: linear-gradient(135deg, #0f0f0f 0%, #1a1a2e 100%);
            color: #e0e0e0;
            min-height: 100vh;
            padding-bottom: 120px;
        }}
        /* Scanning Banner */
        .scanning-banner {{
            position: fixed;
            top: 0;
            left: 0;
            right: 0;
            background: linear-gradient(90deg, #ff6b6b, #4ecdc4, #45b7d1, #96c93d, #ff6b6b);
            background-size: 400% 100%;
            animation: gradient-shift 8s ease infinite;
            padding: 12px 20px;
            text-align: center;
            z-index: 10000;
            display: none;
            align-items: center;
            justify-content: center;
            gap: 12px;
            font-weight: 500;
            box-shadow: 0 4px 20px rgba(0, 0, 0, 0.3);
        }}
        .scanning-banner.visible {{
            display: flex;
        }}
        .scanning-banner .pulse {{
            width: 10px;
            height: 10px;
            background: white;
            border-radius: 50%;
            animation: pulse 1.5s ease-in-out infinite;
            box-shadow: 0 0 10px rgba(255, 255, 255, 0.5);
        }}
        @keyframes gradient-shift {{
            0%, 100% {{ background-position: 0% 50%; }}
            50% {{ background-position: 100% 50%; }}
        }}
        @keyframes pulse {{
            0%, 100% {{ transform: scale(1); opacity: 1; }}
            50% {{ transform: scale(1.2); opacity: 0.7; }}
        }}
        /* Adjust body padding when banner is visible */
        body.has-scanning-banner {{
            padding-top: 44px;
        }}
        body.has-scanning-banner .scanning-banner + * {{
            margin-top: 0;
        }}
        .header {{
            background: linear-gradient(135deg, #1a1a2e 0%, #16213e 100%);
            padding: 2rem;
            border-bottom: 1px solid #2a2a4a;
            box-shadow: 0 4px 20px rgba(0, 0, 0, 0.5);
        }}
        .header h1 {{
            font-size: 2.5rem;
            font-weight: 700;
            background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
            -webkit-background-clip: text;
            -webkit-text-fill-color: transparent;
            background-clip: text;
            margin-bottom: 0.5rem;
        }}
        .stats {{
            display: flex;
            gap: 2rem;
            margin-top: 1rem;
            flex-wrap: wrap;
        }}
        .stat {{ display: flex; flex-direction: column; }}
        .stat-value {{
            font-size: 1.5rem;
            font-weight: 700;
            color: #667eea;
        }}
        .stat-label {{
            font-size: 0.875rem;
            color: #888;
            text-transform: uppercase;
            letter-spacing: 0.05em;
        }}
        .controls {{
            padding: 1.5rem 2rem;
            background: rgba(22, 33, 62, 0.8);
            border-bottom: 1px solid #2a2a4a;
            display: flex;
            gap: 1rem;
            align-items: center;
        }}
        .search-box {{ flex: 2; min-width: 250px; }}
        #artistFilterContainer {{ flex: 1; min-width: 150px; }}
        #genreFilterContainer {{ flex: 1; min-width: 150px; margin-right: 1rem; }}
        .search-box input {{
            width: 100%;
            padding: 0.75rem 1rem;
            border: 1px solid #2a2a4a;
            border-radius: 8px;
            background: #0f0f0f;
            color: #e0e0e0;
            font-size: 1rem;
            transition: all 0.3s ease;
        }}
        .search-box input:focus {{
            outline: none;
            border-color: #667eea;
            box-shadow: 0 0 0 3px rgba(102, 126, 234, 0.1);
        }}
        .filter-select {{
            padding: 0.75rem 1rem;
            border: 1px solid #2a2a4a;
            border-radius: 8px;
            background: #0f0f0f;
            color: #e0e0e0;
            font-size: 1rem;
            cursor: pointer;
            min-width: 150px;
        }}
        .container {{
            padding: 2rem;
            max-width: 1600px;
            margin: 0 auto;
        }}
        .track-grid {{
            display: grid;
            grid-template-columns: repeat(auto-fill, minmax(280px, 1fr));
            gap: 1.5rem;
        }}
        .track-card {{
            background: linear-gradient(145deg, #1a1a2e 0%, #16213e 100%);
            border-radius: 16px;
            overflow: hidden;
            border: 1px solid #2a2a4a;
            transition: all 0.3s ease;
            cursor: pointer;
            position: relative;
        }}
        .track-card:hover {{
            transform: translateY(-5px);
            box-shadow: 0 20px 40px rgba(0, 0, 0, 0.4), 0 0 0 1px rgba(102, 126, 234, 0.3);
        }}
        .track-card.playing {{
            border-color: #667eea;
            box-shadow: 0 0 20px rgba(102, 126, 234, 0.5);
        }}
        .cover-container {{
            position: relative;
            width: 100%;
            aspect-ratio: 1;
            background: linear-gradient(135deg, #0f0f0f 0%, #1a1a2e 100%);
            overflow: hidden;
        }}
        .cover-image {{
            width: 100%;
            height: 100%;
            object-fit: cover;
            transition: transform 0.3s ease;
        }}
        .track-card:hover .cover-image {{ transform: scale(1.05); }}
        .cover-placeholder {{
            width: 100%;
            height: 100%;
            display: flex;
            align-items: center;
            justify-content: center;
            background: linear-gradient(135deg, #1a1a2e 0%, #16213e 100%);
        }}
        .play-overlay {{
            position: absolute;
            top: 0; left: 0; width: 100%; height: 100%;
            background: rgba(0, 0, 0, 0.6);
            display: flex;
            align-items: center;
            justify-content: center;
            opacity: 0;
            transition: opacity 0.3s ease;
        }}
        .track-card:hover .play-overlay {{ opacity: 1; }}
        .play-button {{
            width: 64px; height: 64px;
            border-radius: 50%;
            background: rgba(102, 126, 234, 0.9);
            border: none;
            cursor: pointer;
            display: flex;
            align-items: center;
            justify-content: center;
            transition: all 0.3s ease;
        }}
        .play-button:hover {{ background: #667eea; transform: scale(1.1); }}
        .duration-badge {{
            position: absolute;
            bottom: 8px; left: 8px;
            background: rgba(0, 0, 0, 0.8);
            padding: 0.25rem 0.5rem;
            border-radius: 4px;
            font-size: 0.75rem;
            font-weight: 600;
            color: #e0e0e0;
        }}
        .add-to-playlist-btn {{
            position: absolute;
            bottom: 8px; right: 8px;
            width: 32px; height: 32px;
            border-radius: 50%;
            background: rgba(0, 0, 0, 0.8);
            border: none;
            cursor: pointer;
            display: flex;
            align-items: center;
            justify-content: center;
            opacity: 0;
            transition: all 0.3s ease;
        }}
        .track-card:hover .add-to-playlist-btn {{ opacity: 1; }}
        .add-to-playlist-btn:hover {{ background: #667eea; }}
        .track-info {{ padding: 1.25rem; }}
        .track-title {{
            font-size: 1.1rem;
            font-weight: 600;
            color: #fff;
            margin-bottom: 0.5rem;
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}
        .track-artist {{
            font-size: 0.95rem;
            color: #667eea;
            margin-bottom: 0.25rem;
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}
        .track-album {{
            font-size: 0.875rem;
            color: #888;
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}
        .track-meta {{
            display: flex;
            gap: 0.75rem;
            font-size: 0.75rem;
            color: #666;
            margin-top: 0.5rem;
        }}
        .loading {{
            text-align: center;
            padding: 4rem 2rem;
            color: #666;
        }}
        .no-results {{
            text-align: center;
            padding: 4rem 2rem;
            color: #666;
        }}
        .pagination {{
            display: flex;
            justify-content: center;
            gap: 0.5rem;
            margin-top: 2rem;
            flex-wrap: wrap;
        }}
        .page-btn {{
            padding: 0.5rem 1rem;
            border: 1px solid #2a2a4a;
            background: #1a1a2e;
            color: #e0e0e0;
            cursor: pointer;
            border-radius: 6px;
            transition: all 0.3s ease;
        }}
        .page-btn:hover {{ background: #2a2a4a; }}
        .page-btn.active {{
            background: #667eea;
            border-color: #667eea;
        }}
        .page-btn:disabled {{
            opacity: 0.5;
            cursor: not-allowed;
        }}
        /* Playlist Panel */
        .playlist-panel {{
            position: fixed;
            top: 0;
            right: -400px;
            width: 400px;
            height: 100vh;
            background: linear-gradient(135deg, #1a1a2e 0%, #0f0f0f 100%);
            border-left: 1px solid #2a2a4a;
            box-shadow: -4px 0 20px rgba(0, 0, 0, 0.5);
            z-index: 1001;
            transition: right 0.3s ease;
            display: flex;
            flex-direction: column;
        }}
        .playlist-panel.open {{ right: 0; }}
        .playlist-header {{
            padding: 1.5rem;
            border-bottom: 1px solid #2a2a4a;
            display: flex;
            justify-content: space-between;
            align-items: center;
        }}
        .playlist-title {{ font-size: 1.25rem; font-weight: 600; }}
        .playlist-close {{
            background: none;
            border: none;
            color: #888;
            font-size: 1.5rem;
            cursor: pointer;
            padding: 0.5rem;
        }}
        .playlist-close:hover {{ color: #fff; }}
        .playlist-items {{
            flex: 1;
            overflow-y: auto;
            padding: 1rem;
        }}
        .playlist-item {{
            display: flex;
            align-items: center;
            gap: 0.75rem;
            padding: 0.75rem;
            border-radius: 8px;
            cursor: pointer;
            transition: background 0.2s;
            margin-bottom: 0.5rem;
        }}
        .playlist-item:hover {{ background: rgba(102, 126, 234, 0.2); }}
        .playlist-item.active {{ background: rgba(102, 126, 234, 0.3); }}
        .playlist-item-number {{
            width: 24px;
            text-align: center;
            color: #666;
            font-size: 0.875rem;
        }}
        .playlist-item-info {{ flex: 1; min-width: 0; }}
        .playlist-item-title {{
            font-weight: 500;
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}
        .playlist-item-artist {{
            font-size: 0.875rem;
            color: #888;
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}
        .playlist-item-remove {{
            background: none;
            border: none;
            color: #666;
            font-size: 1.25rem;
            cursor: pointer;
            padding: 0.25rem;
        }}
        .playlist-item-remove:hover {{ color: #ff4444; }}
        .playlist-empty {{
            text-align: center;
            padding: 3rem 1rem;
            color: #666;
        }}
        .playlist-actions {{
            padding: 1rem;
            border-top: 1px solid #2a2a4a;
            display: flex;
            gap: 0.5rem;
        }}
        .playlist-btn {{
            flex: 1;
            padding: 0.75rem;
            border: 1px solid #2a2a4a;
            background: #0f0f0f;
            color: #e0e0e0;
            border-radius: 6px;
            cursor: pointer;
            font-size: 0.875rem;
            transition: all 0.2s;
        }}
        .playlist-btn:hover {{ background: #2a2a4a; }}
        .playlist-overlay {{
            position: fixed;
            top: 0; left: 0; right: 0; bottom: 0;
            background: rgba(0, 0, 0, 0.5);
            z-index: 1000;
            display: none;
        }}
        .playlist-overlay.open {{ display: block; }}
        .track-card.in-playlist {{ border-color: #667eea; }}
        /* Toast Notification */
        .toast-container {{
            position: fixed;
            bottom: 120px;
            left: 50%;
            transform: translateX(-50%);
            z-index: 2000;
            pointer-events: none;
        }}
        .toast {{
            background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
            color: white;
            padding: 0.75rem 1.5rem;
            border-radius: 8px;
            box-shadow: 0 4px 20px rgba(102, 126, 234, 0.4);
            font-size: 0.9rem;
            font-weight: 500;
            opacity: 0;
            transform: translateY(20px);
            transition: all 0.3s ease;
            margin-bottom: 0.5rem;
            white-space: nowrap;
        }}
        .toast.show {{
            opacity: 1;
            transform: translateY(0);
        }}
        .track-card.in-playlist::after {{
            content: '♪';
            position: absolute;
            top: 8px;
            left: 8px;
            background: #667eea;
            color: white;
            width: 24px;
            height: 24px;
            border-radius: 50%;
            display: flex;
            align-items: center;
            justify-content: center;
            font-size: 0.75rem;
        }}
        /* Album Overlay Modal */
        .track-album {{
            cursor: pointer;
            transition: color 0.2s ease;
        }}
        .track-album:hover {{
            color: #667eea;
        }}
        .album-overlay {{
            position: fixed;
            top: 0; left: 0; right: 0; bottom: 0;
            background: rgba(0, 0, 0, 0.8);
            z-index: 2000;
            display: none;
            align-items: center;
            justify-content: center;
            backdrop-filter: blur(4px);
        }}
        .album-overlay.open {{ display: flex; }}
        .album-modal {{
            background: linear-gradient(135deg, #1a1a2e 0%, #16213e 100%);
            border-radius: 16px;
            border: 1px solid #2a2a4a;
            box-shadow: 0 20px 60px rgba(0, 0, 0, 0.6);
            max-width: 800px;
            width: 90%;
            max-height: 80vh;
            display: flex;
            flex-direction: column;
            overflow: hidden;
        }}
        .album-header {{
            padding: 2rem;
            border-bottom: 1px solid #2a2a4a;
            display: flex;
            justify-content: space-between;
            align-items: center;
        }}
        .album-title {{
            font-size: 1.5rem;
            font-weight: 600;
            color: #fff;
        }}
        .album-artist {{
            font-size: 1rem;
            color: #667eea;
            margin-top: 0.25rem;
        }}
        .album-close {{
            background: none;
            border: none;
            color: #888;
            font-size: 2rem;
            cursor: pointer;
            padding: 0.5rem;
            line-height: 1;
            transition: color 0.2s ease;
        }}
        .album-close:hover {{ color: #fff; }}
        .album-tracks {{
            flex: 1;
            overflow-y: auto;
            padding: 1rem;
        }}
        .album-track-item {{
            display: flex;
            align-items: center;
            gap: 1rem;
            padding: 1rem;
            border-radius: 8px;
            cursor: pointer;
            transition: background 0.2s ease;
            margin-bottom: 0.5rem;
        }}
        .album-track-item:hover {{ background: rgba(102, 126, 234, 0.2); }}
        .album-track-item.playing {{ background: rgba(102, 126, 234, 0.3); }}
        .album-track-item {{
            position: relative;
            transition: all 0.3s ease;
        }}
        .album-track-number {{
            width: 32px;
            text-align: center;
            color: #666;
            font-size: 0.875rem;
            font-weight: 500;
        }}
        .album-track-info {{ flex: 1; min-width: 0; }}
        .album-track-title {{
            font-weight: 500;
            color: #fff;
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}
        .album-track-artist {{
            font-size: 0.875rem;
            color: #888;
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}
        .album-track-duration {{
            color: #666;
            font-size: 0.875rem;
        }}
        .album-track-actions {{
            display: flex;
            gap: 0.5rem;
            opacity: 0;
            transition: opacity 0.3s ease;
            margin-left: 0.5rem;
        }}
        .album-track-item:hover .album-track-actions {{
            opacity: 1;
        }}
        .album-play-btn, .album-add-btn {{
            width: 32px;
            height: 32px;
            border-radius: 50%;
            border: none;
            cursor: pointer;
            display: flex;
            align-items: center;
            justify-content: center;
            transition: all 0.3s ease;
        }}
        .album-play-btn {{
            background: rgba(102, 126, 234, 0.9);
        }}
        .album-play-btn:hover {{
            background: #667eea;
            transform: scale(1.1);
        }}
        .album-add-btn {{
            background: rgba(0, 0, 0, 0.8);
        }}
        .album-add-btn:hover {{
            background: #667eea;
        }}
        .album-loading {{
            text-align: center;
            padding: 3rem;
            color: #666;
        }}
        .album-empty {{
            text-align: center;
            padding: 3rem;
            color: #666;
        }}
        /* Searchable Dropdown */
        .searchable-select {{
            position: relative;
            min-width: 180px;
            font-size: 1rem;
        }}
        .select-trigger {{
            padding: 0.75rem 1rem;
            border: 1px solid #2a2a4a;
            border-radius: 8px;
            background: #0f0f0f;
            color: #e0e0e0;
            cursor: pointer;
            display: flex;
            justify-content: space-between;
            align-items: center;
            transition: all 0.3s ease;
        }}
        .select-trigger:hover {{
            border-color: #667eea;
        }}
        .select-trigger.active {{
            border-color: #667eea;
            box-shadow: 0 0 0 3px rgba(102, 126, 234, 0.1);
        }}
        .select-text {{
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
            flex: 1;
        }}
        .select-arrow {{
            width: 20px;
            height: 20px;
            fill: #888;
            transition: transform 0.2s ease;
            flex-shrink: 0;
        }}
        .select-trigger.active .select-arrow {{
            transform: rotate(180deg);
        }}
        .select-dropdown {{
            position: absolute;
            top: calc(100% + 4px);
            left: 0;
            right: 0;
            background: #1a1a2e;
            border: 1px solid #2a2a4a;
            border-radius: 8px;
            box-shadow: 0 10px 40px rgba(0, 0, 0, 0.5);
            max-height: 300px;
            display: none;
            z-index: 100;
            overflow: hidden;
        }}
        .select-dropdown.open {{
            display: block;
        }}
        .select-search-wrapper {{
            padding: 0.75rem;
            border-bottom: 1px solid #2a2a4a;
            position: relative;
        }}
        .select-search-input {{
            width: 100%;
            padding: 0.5rem 0.5rem 0.5rem 2rem;
            border: 1px solid #2a2a4a;
            border-radius: 6px;
            background: #0f0f0f;
            color: #e0e0e0;
            font-size: 0.9rem;
        }}
        .select-search-input:focus {{
            outline: none;
            border-color: #667eea;
        }}
        .select-search-icon {{
            position: absolute;
            left: 1.25rem;
            top: 50%;
            transform: translateY(-50%);
            width: 16px;
            height: 16px;
            fill: #888;
            pointer-events: none;
        }}
        .select-options {{
            max-height: 220px;
            overflow-y: auto;
        }}
        .select-option {{
            padding: 0.6rem 1rem;
            cursor: pointer;
            color: #e0e0e0;
            transition: background 0.15s ease;
        }}
        .select-option:hover,
        .select-option.highlighted {{
            background: rgba(102, 126, 234, 0.2);
        }}
        .select-option.selected {{
            background: rgba(102, 126, 234, 0.3);
            color: #667eea;
        }}
        .select-option.hidden {{
            display: none;
        }}
        .select-options::-webkit-scrollbar {{
            width: 6px;
        }}
        .select-options::-webkit-scrollbar-track {{
            background: #0f0f0f;
        }}
        .select-options::-webkit-scrollbar-thumb {{
            background: #2a2a4a;
            border-radius: 3px;
        }}
        .select-no-results {{
            padding: 1rem;
            text-align: center;
            color: #666;
            font-size: 0.875rem;
        }}
        /* Player Bar */
        .player-bar {{
            position: fixed;
            bottom: 0; left: 0; right: 0;
            height: 100px;
            background: linear-gradient(135deg, #1a1a2e 0%, #0f0f0f 100%);
            border-top: 1px solid #2a2a4a;
            box-shadow: 0 -4px 20px rgba(0, 0, 0, 0.5);
            display: flex;
            align-items: center;
            padding: 0 2rem;
            gap: 1.5rem;
            z-index: 1000;
        }}
        .player-controls {{ display: flex; align-items: center; gap: 1rem; }}
        .player-btn {{
            width: 44px; height: 44px;
            border-radius: 50%;
            background: transparent;
            border: 2px solid #667eea;
            color: #667eea;
            cursor: pointer;
            display: flex;
            align-items: center;
            justify-content: center;
            transition: all 0.3s ease;
        }}
        .player-btn:hover {{ background: #667eea; color: white; }}
        .player-btn.play-pause {{
            width: 56px; height: 56px;
            background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
            border: none;
            color: white;
        }}
        .player-info {{
            flex: 1;
            display: flex;
            flex-direction: column;
            gap: 0.5rem;
            min-width: 0;
        }}
        .player-track {{
            font-size: 1rem;
            font-weight: 600;
            color: white;
            white-space: nowrap;
            overflow: hidden;
            text-overflow: ellipsis;
        }}
        .player-artist {{ font-size: 0.875rem; color: #888; }}
        .progress-container {{
            display: flex;
            align-items: center;
            gap: 0.75rem;
        }}
        .time-display {{
            font-size: 0.75rem;
            color: #888;
            min-width: 40px;
            text-align: center;
        }}
        .progress-bar {{
            flex: 1;
            height: 6px;
            background: #2a2a4a;
            border-radius: 3px;
            cursor: pointer;
            position: relative;
        }}
        .progress-fill {{
            height: 100%;
            background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
            border-radius: 3px;
            transition: width 0.1s linear;
        }}
        .volume-container {{
            display: flex;
            align-items: center;
            gap: 0.75rem;
            width: 150px;
        }}
        .volume-slider {{
            flex: 1;
            height: 4px;
            background: #2a2a4a;
            border-radius: 2px;
            cursor: pointer;
            position: relative;
        }}
        .volume-fill {{
            height: 100%;
            background: #667eea;
            border-radius: 2px;
        }}
        /* Tablet: Stack search, side-by-side filters */
        @media (max-width: 1024px) {{
            .controls {{ flex-wrap: wrap; }}
            .search-box {{ flex: 0 0 100%; }}
            #artistFilterContainer {{ flex: 1; }}
            #genreFilterContainer {{ flex: 1; }}
        }}
        /* Mobile: Stack all controls */
        @media (max-width: 768px) {{
            .header h1 {{ font-size: 1.75rem; }}
            .controls {{ padding: 1rem; flex-direction: column; }}
            .search-box, #artistFilterContainer, #genreFilterContainer {{ flex: none; width: 100%; }}
            .container {{ padding: 1rem; }}
            .player-info {{ display: none; }}
            .volume-container {{ display: none; }}
            .playlist-panel {{ width: 100%; right: -100%; }}
        }}
    </style>
</head>
<body>
    <!-- Scanning Banner -->
    <div id="scanningBanner" class="scanning-banner">
        <span class="pulse"></span>
        <span id="scanningText">Scanning library...</span>
    </div>

    <header class="header">
        <h1>Music Catalog</h1>
        <div class="stats">
            <div class="stat">
                <span class="stat-value" id="stat-tracks">-</span>
                <span class="stat-label">Tracks</span>
            </div>
            <div class="stat">
                <span class="stat-value" id="stat-duration">{}</span>
                <span class="stat-label">Total Duration</span>
            </div>
            <div class="stat">
                <span class="stat-value" id="stat-artists">-</span>
                <span class="stat-label">Artists</span>
            </div>
            <div class="stat">
                <span class="stat-value" id="stat-albums">-</span>
                <span class="stat-label">Albums</span>
            </div>
        </div>
    </header>

    <div class="controls">
        <div class="search-box">
            <input type="text" id="searchInput" placeholder="Search tracks, artists, or albums...">
        </div>
        <div class="searchable-select" id="artistFilterContainer">
            <div class="select-trigger" tabindex="0">
                <span class="select-text">All Artists</span>
                <svg class="select-arrow" viewBox="0 0 24 24"><path d="M7 10l5 5 5-5z"/></svg>
            </div>
            <div class="select-dropdown">
                <div class="select-search-wrapper">
                    <input type="text" class="select-search-input" placeholder="Filter artists...">
                    <svg class="select-search-icon" viewBox="0 0 24 24"><path d="M15.5 14h-.79l-.28-.27A6.471 6.471 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z"/></svg>
                </div>
                <div class="select-options">
                    <div class="select-option selected" data-value="">All Artists</div>
                </div>
            </div>
        </div>
        <div class="searchable-select" id="genreFilterContainer">
            <div class="select-trigger" tabindex="0">
                <span class="select-text">All Genres</span>
                <svg class="select-arrow" viewBox="0 0 24 24"><path d="M7 10l5 5 5-5z"/></svg>
            </div>
            <div class="select-dropdown">
                <div class="select-search-wrapper">
                    <input type="text" class="select-search-input" placeholder="Filter genres...">
                    <svg class="select-search-icon" viewBox="0 0 24 24"><path d="M15.5 14h-.79l-.28-.27A6.471 6.471 0 0 0 16 9.5 6.5 6.5 0 1 0 9.5 16c1.61 0 3.09-.59 4.23-1.57l.27.28v.79l5 4.99L20.49 19l-4.99-5zm-6 0C7.01 14 5 11.99 5 9.5S7.01 5 9.5 5 14 7.01 14 9.5 11.99 14 9.5 14z"/></svg>
                </div>
                <div class="select-options">
                    <div class="select-option selected" data-value="">All Genres</div>
                </div>
            </div>
        </div>
    </div>

    <div class="container">
        <div class="loading" id="loading">Loading tracks...</div>
        <div class="track-grid" id="trackGrid" style="display: none;"></div>
        <div class="no-results" id="noResults" style="display: none;">
            <h2>No tracks found</h2>
            <p>Try adjusting your search or filters</p>
        </div>
        <div class="pagination" id="pagination"></div>
    </div>

    <!-- Player Bar -->
    <div class="player-bar" id="playerBar">
        <div class="player-controls">
            <button class="player-btn" onclick="player.previous()" title="Previous">&#9664;</button>
            <button class="player-btn play-pause" id="playPauseBtn" onclick="player.togglePlay()" title="Play/Pause">
                <span id="playIcon">&#9654;</span>
                <span id="pauseIcon" style="display: none;">&#10074;&#10074;</span>
            </button>
            <button class="player-btn" onclick="player.next()" title="Next">&#9654;</button>
        </div>

        <div class="player-info">
            <div class="player-track" id="playerTrack">Select a track to play</div>
            <div class="player-artist" id="playerArtist">-</div>
            <div class="progress-container">
                <span class="time-display" id="currentTime">0:00</span>
                <div class="progress-bar" id="progressBar" onclick="player.seek(event)">
                    <div class="progress-fill" id="progressFill" style="width: 0%"></div>
                </div>
                <span class="time-display" id="totalTime">0:00</span>
            </div>
        </div>

        <div class="volume-container">
            <button class="player-btn" onclick="player.toggleMute()" title="Mute" style="width: 36px; height: 36px;">&#128266;</button>
            <div class="volume-slider" id="volumeSlider" onclick="player.setVolume(event)">
                <div class="volume-fill" id="volumeFill" style="width: 70%"></div>
            </div>
        </div>
        
        <button class="player-btn" onclick="playlistManager.toggle()" title="Playlist" style="margin-left: auto;">
            <svg viewBox="0 0 24 24" width="20" height="20" fill="currentColor">
                <path d="M3 18h6v-2H3v2zM3 6v2h18V6H3zm0 7h12v-2H3v2z"/>
            </svg>
            <span id="playlistCount" style="position: absolute; top: -5px; right: -5px; background: #667eea; color: white; border-radius: 50%; width: 18px; height: 18px; font-size: 11px; display: flex; align-items: center; justify-content: center;">0</span>
        </button>
    </div>

    <!-- Toast Container -->
    <div class="toast-container" id="toastContainer"></div>

    <!-- Playlist Panel -->
    <div class="playlist-overlay" id="playlistOverlay" onclick="playlistManager.toggle()"></div>
    <div class="playlist-panel" id="playlistPanel">
        <div class="playlist-header">
            <div class="playlist-title">Playlist</div>
            <button class="playlist-close" onclick="playlistManager.toggle()">&times;</button>
        </div>
        <div class="playlist-items" id="playlistItems">
            <div class="playlist-empty">Your playlist is empty</div>
        </div>
        <div class="playlist-actions">
            <button class="playlist-btn" onclick="playlistManager.shuffle()">Shuffle</button>
            <button class="playlist-btn" onclick="playlistManager.clear()">Clear</button>
            <button class="playlist-btn" onclick="playlistManager.exportM3U()">Export</button>
        </div>
    </div>

    <!-- Album Overlay Modal -->
    <div class="album-overlay" id="albumOverlay" onclick="albumManager.close(event)">
        <div class="album-modal" onclick="event.stopPropagation()">
            <div class="album-header">
                <div>
                    <div class="album-title" id="albumTitle">Album</div>
                    <div class="album-artist" id="albumArtist">Artist</div>
                </div>
                <button class="album-close" onclick="albumManager.close()">&times;</button>
            </div>
            <div class="album-tracks" id="albumTracks">
                <div class="album-loading">Loading album tracks...</div>
            </div>
        </div>
    </div>

    <script>
        // Scanning Status Polling
        let scanStatusInterval = null;
        let lastScanStatus = null;
        
        async function checkScanStatus() {{
            try {{
                const response = await fetch('/api/scan-status');
                const status = await response.json();
                
                const banner = document.getElementById('scanningBanner');
                const text = document.getElementById('scanningText');
                
                if (status.is_scanning) {{
                    // Show banner
                    banner.classList.add('visible');
                    document.body.classList.add('has-scanning-banner');
                    
                    // Update text with progress
                    const percent = status.total_files > 0 
                        ? Math.round((status.processed_files / status.total_files) * 100)
                        : 0;
                    text.textContent = `${{status.current_phase}}... ${{status.processed_files.toLocaleString()}}/${{status.total_files.toLocaleString()}} tracks (${{percent}}%)`;
                    
                    // Note: We don't refresh track list during scanning to avoid flickering
                    // The page will reload automatically when scan completes
                }} else {{
                    // Hide banner
                    banner.classList.remove('visible');
                    document.body.classList.remove('has-scanning-banner');

                    // Stop polling since scanning is complete
                    if (scanStatusInterval) {{
                        clearInterval(scanStatusInterval);
                        scanStatusInterval = null;
                    }}

                    // Reload page when scan completes to show final results
                    // Add small delay to allow banner to visually disappear first
                    if (lastScanStatus && lastScanStatus.is_scanning) {{
                        setTimeout(() => {{
                            window.location.reload();
                        }}, 500);
                    }}
                }}
                
                lastScanStatus = status;
            }} catch (error) {{
                console.error('Failed to check scan status:', error);
            }}
        }}
        
        // Start polling when page loads
        document.addEventListener('DOMContentLoaded', async () => {{
            await checkScanStatus(); // Check immediately
            // Only start polling if we're currently scanning
            if (lastScanStatus && lastScanStatus.is_scanning) {{
                scanStatusInterval = setInterval(checkScanStatus, 2000);
            }}
        }});
        
        // Toast notification function
        function showToast(message) {{
            const container = document.getElementById('toastContainer');
            const toast = document.createElement('div');
            toast.className = 'toast';
            toast.textContent = message;
            container.appendChild(toast);
            
            // Trigger animation
            requestAnimationFrame(() => {{
                toast.classList.add('show');
            }});
            
            // Remove after 2 seconds
            setTimeout(() => {{
                toast.classList.remove('show');
                setTimeout(() => {{
                    container.removeChild(toast);
                }}, 300);
            }}, 2000);
        }}

        // App State
        const state = {{
            currentPage: 1,
            totalPages: 1,
            searchQuery: '',
            selectedArtist: '',
            selectedGenre: '',
            isLoading: false
        }};

        // Fetch tracks from API
        async function loadTracks(page = 1) {{
            if (state.isLoading) return;
            state.isLoading = true;
            
            document.getElementById('loading').style.display = 'block';
            document.getElementById('trackGrid').style.display = 'none';
            document.getElementById('noResults').style.display = 'none';

            try {{
                const params = new URLSearchParams({{
                    page: page.toString(),
                    limit: '50'
                }});
                
                if (state.searchQuery) params.append('q', state.searchQuery);
                if (state.selectedArtist) params.append('artist', state.selectedArtist);
                if (state.selectedGenre) params.append('genre', state.selectedGenre);

                const response = await fetch(`/api/search?${{params}}`);
                const data = await response.json();

                state.currentPage = data.page;
                state.totalPages = data.total_pages;

                renderTracks(data.tracks);
                renderPagination();
                updateStats(data.total);
            }} catch (error) {{
                console.error('Failed to load tracks:', error);
                document.getElementById('loading').textContent = 'Error loading tracks. Please refresh.';
            }} finally {{
                state.isLoading = false;
            }}
        }}

        // Render track cards
        function renderTracks(tracks) {{
            const grid = document.getElementById('trackGrid');
            
            if (tracks.length === 0) {{
                document.getElementById('loading').style.display = 'none';
                document.getElementById('noResults').style.display = 'block';
                return;
            }}

            grid.innerHTML = tracks.map(track => `
                <div class="track-card" data-url="${{track.audio_url}}" data-title="${{track.title}}" data-artist="${{track.artist}}" data-album="${{track.album}}">
                    <div class="cover-container">
                        <div class="cover-placeholder">
                            <svg viewBox="0 0 24 24" width="64" height="64" fill="#2a2a4a">
                                <path d="M12 3v10.55c-.59-.34-1.27-.55-2-.55-2.21 0-4 1.79-4 4s1.79 4 4 4 4-1.79 4-4V7h4V3h-6z"/>
                            </svg>
                        </div>
                        <span class="duration-badge">${{track.duration}}</span>
                        <div class="play-overlay">
                            <button class="play-button" onclick="player.playTrack('${{track.audio_url}}', '${{track.title}}', '${{track.artist}}', this.closest('.track-card'))">
                                <svg viewBox="0 0 24 24" width="28" height="28" fill="white">
                                    <path d="M8 5v14l11-7z"/>
                                </svg>
                            </button>
                        </div>
                        <button class="add-to-playlist-btn" onclick="event.stopPropagation(); playlistManager.addFromCard(this.closest('.track-card'))" title="Add to playlist">
                            <svg viewBox="0 0 24 24" width="16" height="16" fill="white">
                                <path d="M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z"/>
                            </svg>
                        </button>
                    </div>
                    <div class="track-info">
                        <div class="track-title">${{track.title}}</div>
                        <div class="track-artist">${{track.artist}}</div>
                        <div class="track-album" onclick="albumManager.showAlbum('${{track.album}}', '${{track.artist}}')" title="Click to view album">${{track.album}}</div>
                        <div class="track-meta">
                            ${{track.year ? `<span>${{track.year}}</span>` : ''}}
                            ${{track.genre ? `<span>${{track.genre}}</span>` : ''}}
                        </div>
                    </div>
                </div>
            `).join('');

            document.getElementById('loading').style.display = 'none';
            document.getElementById('trackGrid').style.display = 'grid';
        }}

        // Render pagination
        function renderPagination() {{
            const container = document.getElementById('pagination');
            if (state.totalPages <= 1) {{
                container.innerHTML = '';
                return;
            }}

            let html = '';
            
            // Previous button
            html += `<button class="page-btn" ${{state.currentPage === 1 ? 'disabled' : ''}} onclick="loadTracks(${{state.currentPage - 1}})">&lt;</button>`;
            
            // Page numbers
            const startPage = Math.max(1, state.currentPage - 2);
            const endPage = Math.min(state.totalPages, startPage + 4);
            
            for (let i = startPage; i <= endPage; i++) {{
                html += `<button class="page-btn ${{i === state.currentPage ? 'active' : ''}}" onclick="loadTracks(${{i}})">${{i}}</button>`;
            }}
            
            // Next button
            html += `<button class="page-btn" ${{state.currentPage === state.totalPages ? 'disabled' : ''}} onclick="loadTracks(${{state.currentPage + 1}})">&gt;</button>`;
            
            container.innerHTML = html;
        }}

        // Update displayed stats
        function updateStats(total) {{
            document.getElementById('stat-tracks').textContent = total.toLocaleString();
        }}

        // Load filters
        let artistSelect, genreSelect;
        
        async function loadFilters() {{
            try {{
                const response = await fetch('/api/filters');
                const data = await response.json();

                // Initialize artist dropdown
                artistSelect = new SearchableSelect(
                    document.getElementById('artistFilterContainer'),
                    {{ onChange: (value) => {{
                        state.selectedArtist = value;
                        loadTracks(1);
                    }}}}
                );
                artistSelect.setOptions([
                    {{value: '', text: 'All Artists'}},
                    ...data.artists.map(a => ({{value: a, text: a}}))
                ]);

                // Initialize genre dropdown
                genreSelect = new SearchableSelect(
                    document.getElementById('genreFilterContainer'),
                    {{ onChange: (value) => {{
                        state.selectedGenre = value;
                        loadTracks(1);
                    }}}}
                );
                genreSelect.setOptions([
                    {{value: '', text: 'All Genres'}},
                    ...data.genres.map(g => ({{value: g, text: g}}))
                ]);
            }} catch (error) {{
                console.error('Failed to load filters:', error);
            }}
        }}

        // Load stats
        async function loadStats() {{
            try {{
                const response = await fetch('/api/stats');
                const data = await response.json();

                document.getElementById('stat-tracks').textContent = data.total_tracks.toLocaleString();
                document.getElementById('stat-artists').textContent = data.total_artists.toLocaleString();
                document.getElementById('stat-albums').textContent = data.total_albums.toLocaleString();
                
                const hours = Math.floor(data.total_duration_secs / 3600);
                const mins = Math.floor((data.total_duration_secs % 3600) / 60);
                document.getElementById('stat-duration').textContent = hours > 0 ? `${{hours}}h ${{mins}}m` : `${{mins}}m`;
            }} catch (error) {{
                console.error('Failed to load stats:', error);
            }}
        }}

        // Debounce helper
        function debounce(func, wait) {{
            let timeout;
            return function executedFunction(...args) {{
                const later = () => {{
                    clearTimeout(timeout);
                    func(...args);
                }};
                clearTimeout(timeout);
                timeout = setTimeout(later, wait);
            }};
        }}

        // Event listeners
        document.getElementById('searchInput').addEventListener('input', debounce((e) => {{
            state.searchQuery = e.target.value;
            loadTracks(1);
        }}, 300));

        // Audio Player
        class AudioPlayer {{
            constructor() {{
                this.audio = new Audio();
                this.currentTrack = null;
                this.isPlaying = false;
                this.setupEventListeners();
            }}

            setupEventListeners() {{
                this.audio.addEventListener('timeupdate', () => this.updateProgress());
                this.audio.addEventListener('loadedmetadata', () => this.updateDuration());
                this.audio.addEventListener('ended', () => this.next());
                
                document.addEventListener('keydown', (e) => {{
                    if (e.target.tagName === 'INPUT') return;
                    switch(e.code) {{
                        case 'Space': e.preventDefault(); this.togglePlay(); break;
                        case 'ArrowLeft': this.previous(); break;
                        case 'ArrowRight': this.next(); break;
                    }}
                }});
            }}

            playTrack(url, title, artist, card) {{
                if (this.currentTrack === url) {{
                    this.togglePlay();
                    return;
                }}
                this.audio.src = url;
                this.currentTrack = url;
                document.getElementById('playerTrack').textContent = title;
                document.getElementById('playerArtist').textContent = artist;
                document.querySelectorAll('.track-card').forEach(c => c.classList.remove('playing'));
                if (card) card.classList.add('playing');
                this.audio.play();
                this.isPlaying = true;
                this.updatePlayButton();
                // Update playlist selection to show current track
                playlistManager.updateActiveItem();
            }}

            togglePlay() {{
                if (!this.currentTrack) return;
                if (this.isPlaying) this.audio.pause();
                else this.audio.play();
                this.isPlaying = !this.isPlaying;
                this.updatePlayButton();
            }}

            updatePlayButton() {{
                document.getElementById('playIcon').style.display = this.isPlaying ? 'none' : 'inline';
                document.getElementById('pauseIcon').style.display = this.isPlaying ? 'inline' : 'none';
            }}

            previous() {{
                const track = playlistManager.getPrevious();
                if (track) {{
                    this.playTrackFromPlaylist(track);
                }}
            }}
            next() {{
                const track = playlistManager.getNext();
                if (track) {{
                    this.playTrackFromPlaylist(track);
                }}
            }}
            playTrackFromPlaylist(track) {{
                // Validate track data before playing
                if (!track || !track.url) {{
                    console.error('Invalid track data:', track);
                    // Skip to next track if available
                    const next = playlistManager.getNext();
                    if (next && next.url) {{
                        this.playTrackFromPlaylist(next);
                    }}
                    return;
                }}
                this.audio.src = track.url;
                this.currentTrack = track.url;
                document.getElementById('playerTrack').textContent = track.title;
                document.getElementById('playerArtist').textContent = track.artist;
                document.querySelectorAll('.track-card').forEach(c => c.classList.remove('playing'));
                this.audio.play();
                this.isPlaying = true;
                this.updatePlayButton();
                // Update playlist selection to show current track
                playlistManager.updateActiveItem();
            }}

            seek(event) {{
                if (!this.currentTrack || !this.audio.duration) return;
                const bar = event.currentTarget;
                const percent = event.offsetX / bar.offsetWidth;
                this.audio.currentTime = percent * this.audio.duration;
            }}

            updateProgress() {{
                if (!this.audio.duration) return;
                const percent = (this.audio.currentTime / this.audio.duration) * 100;
                document.getElementById('progressFill').style.width = percent + '%';
                document.getElementById('currentTime').textContent = this.formatTime(this.audio.currentTime);
            }}

            updateDuration() {{
                document.getElementById('totalTime').textContent = this.formatTime(this.audio.duration);
            }}

            formatTime(seconds) {{
                if (isNaN(seconds)) return '0:00';
                const mins = Math.floor(seconds / 60);
                const secs = Math.floor(seconds % 60);
                return `${{mins}}:${{secs.toString().padStart(2, '0')}}`;
            }}

            setVolume(event) {{
                const slider = event.currentTarget;
                const percent = event.offsetX / slider.offsetWidth;
                this.audio.volume = Math.max(0, Math.min(1, percent));
                document.getElementById('volumeFill').style.width = (percent * 100) + '%';
            }}

            toggleMute() {{
                this.audio.muted = !this.audio.muted;
            }}
        }}

        const player = new AudioPlayer();

        // Playlist Manager
        class PlaylistManager {{
            constructor() {{
                this.tracks = [];
                this.currentIndex = -1;
                this.isOpen = false;
                this.loadFromStorage();
                this.render();
            }}

            add(trackData) {{
                // Validate track data has a URL
                if (!trackData || !trackData.url) {{
                    console.warn('Cannot add track without URL:', trackData);
                    return;
                }}
                if (this.tracks.find(t => t.url === trackData.url)) {{
                    return;
                }}
                this.tracks.push(trackData);
                this.saveToStorage();
                this.updateCardIndicators();
                this.render();
                this.updateCount();
            }}

            addFromCard(card) {{
                const trackData = {{
                    url: card.dataset.url,
                    title: card.dataset.title,
                    artist: card.dataset.artist,
                    album: card.dataset.album
                }};
                
                // Check if track already exists before adding
                const exists = this.tracks.find(t => t.url === trackData.url);
                if (exists) {{
                    showToast('Song already in playlist');
                    return;
                }}
                
                this.add(trackData);
                showToast(`"${{trackData.title}}" added to playlist`);
            }}

            remove(index) {{
                if (index === this.currentIndex) {{
                    player.audio.pause();
                    player.isPlaying = false;
                    player.currentTrack = null;
                    player.updatePlayButton();
                }}
                this.tracks.splice(index, 1);
                if (this.currentIndex >= index) {{
                    this.currentIndex--;
                }}
                this.saveToStorage();
                this.updateCardIndicators();
                this.render();
                this.updateCount();
            }}

            clear() {{
                this.tracks = [];
                this.currentIndex = -1;
                player.audio.pause();
                player.isPlaying = false;
                player.currentTrack = null;
                player.updatePlayButton();
                this.saveToStorage();
                this.updateCardIndicators();
                this.render();
                this.updateCount();
            }}

            shuffle() {{
                for (let i = this.tracks.length - 1; i > 0; i--) {{
                    const j = Math.floor(Math.random() * (i + 1));
                    [this.tracks[i], this.tracks[j]] = [this.tracks[j], this.tracks[i]];
                }}
                this.currentIndex = player.currentTrack ? 
                    this.tracks.findIndex(t => t.url === player.currentTrack) : -1;
                this.render();
                this.updateActiveItem();
            }}

            getNext() {{
                if (this.tracks.length === 0) return null;
                this.currentIndex = (this.currentIndex + 1) % this.tracks.length;
                return this.tracks[this.currentIndex];
            }}

            getPrevious() {{
                if (this.tracks.length === 0) return null;
                this.currentIndex = this.currentIndex <= 0 ? 
                    this.tracks.length - 1 : this.currentIndex - 1;
                return this.tracks[this.currentIndex];
            }}

            toggle() {{
                this.isOpen = !this.isOpen;
                document.getElementById('playlistPanel').classList.toggle('open', this.isOpen);
                document.getElementById('playlistOverlay').classList.toggle('open', this.isOpen);
            }}

            render() {{
                const container = document.getElementById('playlistItems');
                if (this.tracks.length === 0) {{
                    container.innerHTML = '<div class="playlist-empty">Your playlist is empty</div>';
                    return;
                }}
                container.innerHTML = this.tracks.map((track, index) => `
                    <div class="playlist-item ${{index === this.currentIndex ? 'active' : ''}}" 
                         data-index="${{index}}"
                         onclick="playlistManager.playItem(${{index}})">
                        <span class="playlist-item-number">${{index + 1}}</span>
                        <div class="playlist-item-info">
                            <div class="playlist-item-title">${{track.title}}</div>
                            <div class="playlist-item-artist">${{track.artist}}</div>
                        </div>
                        <button class="playlist-item-remove" onclick="event.stopPropagation(); playlistManager.remove(${{index}})">&times;</button>
                    </div>
                `).join('');
            }}

            playItem(index) {{
                this.currentIndex = index;
                const track = this.tracks[index];
                player.playTrackFromPlaylist(track);
            }}

            updateActiveItem() {{
                // Find current track in playlist and update selection
                if (player.currentTrack) {{
                    this.currentIndex = this.tracks.findIndex(t => t.url === player.currentTrack);
                }}
                document.querySelectorAll('.playlist-item').forEach((item, index) => {{
                    item.classList.toggle('active', index === this.currentIndex);
                }});
            }}

            updateCardIndicators() {{
                const trackUrls = new Set(this.tracks.map(t => t.url));
                document.querySelectorAll('.track-card').forEach(card => {{
                    card.classList.toggle('in-playlist', trackUrls.has(card.dataset.url));
                }});
            }}

            updateCount() {{
                document.getElementById('playlistCount').textContent = this.tracks.length;
            }}

            loadFromStorage() {{
                try {{
                    const saved = localStorage.getItem('mp3CatalogPlaylist');
                    if (saved) {{
                        this.tracks = JSON.parse(saved);
                    }}
                }} catch (e) {{
                    console.error('Failed to load playlist:', e);
                }}
                this.updateCount();
            }}

            saveToStorage() {{
                try {{
                    localStorage.setItem('mp3CatalogPlaylist', JSON.stringify(this.tracks));
                }} catch (e) {{
                    console.error('Failed to save playlist:', e);
                }}
            }}

            exportM3U() {{
                if (this.tracks.length === 0) {{
                    alert('Playlist is empty!');
                    return;
                }}
                
                let m3u = '#EXTM3U\n';
                this.tracks.forEach(track => {{
                    m3u += `#EXTINF:-1,${{track.artist}} - ${{track.title}}\n`;
                    m3u += `${{track.url}}\n`;
                }});
                
                const blob = new Blob([m3u], {{ type: 'audio/x-mpegurl' }});
                const url = URL.createObjectURL(blob);
                const a = document.createElement('a');
                a.href = url;
                a.download = 'playlist.m3u';
                a.click();
                URL.revokeObjectURL(url);
            }}
        }}

        const playlistManager = new PlaylistManager();

        // Album Manager
        class AlbumManager {{
            constructor() {{
                this.isOpen = false;
                this.currentAlbum = '';
                this.currentArtist = '';
            }}

            async showAlbum(album, artist) {{
                this.currentAlbum = album;
                this.currentArtist = artist;
                this.isOpen = true;
                
                // Update modal header
                document.getElementById('albumTitle').textContent = album;
                document.getElementById('albumArtist').textContent = artist;
                
                // Show loading state
                document.getElementById('albumTracks').innerHTML = '<div class="album-loading">Loading album tracks...</div>';
                
                // Show overlay
                document.getElementById('albumOverlay').classList.add('open');
                
                try {{
                    // Fetch album tracks
                    const params = new URLSearchParams({{
                        album: album,
                        limit: '100' // Get all tracks from the album
                    }});
                    
                    const response = await fetch(`/api/search?${{params}}`);
                    const data = await response.json();
                    
                    this.renderAlbumTracks(data.tracks);
                }} catch (error) {{
                    console.error('Failed to load album tracks:', error);
                    document.getElementById('albumTracks').innerHTML = '<div class="album-empty">Failed to load album tracks</div>';
                }}
            }}

            renderAlbumTracks(tracks) {{
                const container = document.getElementById('albumTracks');
                
                if (tracks.length === 0) {{
                    container.innerHTML = '<div class="album-empty">No tracks found in this album</div>';
                    return;
                }}

                // Sort tracks by track number if available
                const sortedTracks = tracks.sort((a, b) => {{
                    const numA = parseInt(a.track_number) || 0;
                    const numB = parseInt(b.track_number) || 0;
                    return numA - numB;
                }});

                container.innerHTML = sortedTracks.map((track, index) => `
                    <div class="album-track-item" 
                         data-url="${{track.audio_url}}"
                         data-title="${{track.title}}"
                         data-artist="${{track.artist}}"
                         data-album="${{track.album}}"
                         onclick="albumManager.playTrack('${{track.audio_url}}', '${{track.title}}', '${{track.artist}}', this)">
                        <span class="album-track-number">${{track.track_number || (index + 1)}}</span>
                        <div class="album-track-info">
                            <div class="album-track-title">${{track.title}}</div>
                            <div class="album-track-artist">${{track.artist}}</div>
                        </div>
                        <span class="album-track-duration">${{track.duration}}</span>
                        <div class="album-track-actions">
                            <button class="album-play-btn" 
                                    onclick="event.stopPropagation(); albumManager.playTrackFromButton('${{track.audio_url}}', '${{track.title}}', '${{track.artist}}', this.closest('.album-track-item'))"
                                    title="Play track">
                                <svg viewBox="0 0 24 24" width="16" height="16" fill="white">
                                    <path d="M8 5v14l11-7z"/>
                                </svg>
                            </button>
                            <button class="album-add-btn" 
                                    onclick="event.stopPropagation(); albumManager.addTrackToPlaylist('${{track.audio_url}}', '${{track.title}}', '${{track.artist}}', '${{track.album}}')"
                                    title="Add to playlist">
                                <svg viewBox="0 0 24 24" width="14" height="14" fill="white">
                                    <path d="M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z"/>
                                </svg>
                            </button>
                        </div>
                    </div>
                `).join('');
            }}

            playTrack(url, title, artist, element) {{
                // Update playing state for album tracks
                document.querySelectorAll('.album-track-item').forEach(item => {{
                    item.classList.remove('playing');
                }});
                if (element) element.classList.add('playing');
                
                // Play the track
                player.playTrack(url, title, artist, null);
            }}

            playTrackFromButton(url, title, artist, element) {{
                this.playTrack(url, title, artist, element);
            }}

            addTrackToPlaylist(url, title, artist, album) {{
                const trackData = {{
                    url: url,
                    title: title,
                    artist: artist,
                    album: album
                }};
                
                // Check if track already exists
                const exists = playlistManager.tracks.find(t => t.url === url);
                if (exists) {{
                    showToast('Song already in playlist');
                    return;
                }}
                
                playlistManager.add(trackData);
                showToast(`"${{title}}" added to playlist`);
            }}

            close(event) {{
                // Only close if clicking the overlay or close button
                if (event && event.target !== event.currentTarget && !event.target.classList.contains('album-close')) {{
                    return;
                }}
                
                this.isOpen = false;
                document.getElementById('albumOverlay').classList.remove('open');
            }}
        }}

        const albumManager = new AlbumManager();

        // Searchable Select Component
        class SearchableSelect {{
            constructor(container, options = {{}}) {{
                this.container = container;
                this.trigger = container.querySelector('.select-trigger');
                this.dropdown = container.querySelector('.select-dropdown');
                this.searchInput = container.querySelector('.select-search-input');
                this.optionsContainer = container.querySelector('.select-options');
                this.onChange = options.onChange || (() => {{}});
                
                this.isOpen = false;
                this.selectedValue = '';
                this.highlightedIndex = -1;
                this.filterText = '';
                
                this.init();
            }}
            
            init() {{
                this.trigger.addEventListener('click', () => this.toggle());
                
                this.searchInput.addEventListener('input', (e) => {{
                    this.filterText = e.target.value.toLowerCase();
                    this.filterOptions();
                }});
                
                this.container.addEventListener('keydown', (e) => this.handleKeydown(e));
                
                document.addEventListener('click', (e) => {{
                    if (!this.container.contains(e.target)) {{
                        this.close();
                    }}
                }});
                
                this.optionsContainer.addEventListener('click', (e) => {{
                    const option = e.target.closest('.select-option');
                    if (option) {{
                        this.select(option.dataset.value, option.textContent);
                    }}
                }});
            }}
            
            toggle() {{
                this.isOpen ? this.close() : this.open();
            }}
            
            open() {{
                this.isOpen = true;
                this.trigger.classList.add('active');
                this.dropdown.classList.add('open');
                this.searchInput.focus();
                this.searchInput.select();
                this.highlightedIndex = -1;
            }}
            
            close() {{
                this.isOpen = false;
                this.trigger.classList.remove('active');
                this.dropdown.classList.remove('open');
                this.searchInput.value = '';
                this.filterText = '';
                this.filterOptions();
            }}
            
            filterOptions() {{
                const options = this.optionsContainer.querySelectorAll('.select-option');
                let visibleCount = 0;
                
                options.forEach((option, index) => {{
                    const text = option.textContent.toLowerCase();
                    const matches = text.includes(this.filterText);
                    option.classList.toggle('hidden', !matches);
                    option.classList.remove('highlighted');
                    
                    if (matches) {{
                        visibleCount++;
                        if (this.highlightedIndex === -1 && visibleCount === 1) {{
                            this.highlightedIndex = index;
                            option.classList.add('highlighted');
                        }}
                    }}
                }});
                
                this.updateNoResults(visibleCount === 0);
            }}
            
            updateNoResults(show) {{
                let noResults = this.optionsContainer.querySelector('.select-no-results');
                if (show) {{
                    if (!noResults) {{
                        noResults = document.createElement('div');
                        noResults.className = 'select-no-results';
                        noResults.textContent = 'No matches found';
                        this.optionsContainer.appendChild(noResults);
                    }}
                }} else if (noResults) {{
                    noResults.remove();
                }}
            }}
            
            handleKeydown(e) {{
                if (!this.isOpen) {{
                    if (e.key === 'Enter' || e.key === ' ') {{
                        e.preventDefault();
                        this.open();
                    }}
                    return;
                }}
                
                const visibleOptions = Array.from(
                    this.optionsContainer.querySelectorAll('.select-option:not(.hidden)')
                );
                
                switch(e.key) {{
                    case 'Escape':
                        this.close();
                        this.trigger.focus();
                        break;
                        
                    case 'ArrowDown':
                        e.preventDefault();
                        this.highlightedIndex = (this.highlightedIndex + 1) % visibleOptions.length;
                        this.updateHighlight(visibleOptions);
                        break;
                        
                    case 'ArrowUp':
                        e.preventDefault();
                        this.highlightedIndex = this.highlightedIndex <= 0 
                            ? visibleOptions.length - 1 
                            : this.highlightedIndex - 1;
                        this.updateHighlight(visibleOptions);
                        break;
                        
                    case 'Enter':
                        e.preventDefault();
                        if (visibleOptions[this.highlightedIndex]) {{
                            const option = visibleOptions[this.highlightedIndex];
                            this.select(option.dataset.value, option.textContent);
                        }}
                        break;
                        
                    case 'Tab':
                        this.close();
                        break;
                }}
            }}
            
            updateHighlight(visibleOptions) {{
                visibleOptions.forEach((opt, i) => {{
                    opt.classList.toggle('highlighted', i === this.highlightedIndex);
                }});
                
                if (visibleOptions[this.highlightedIndex]) {{
                    visibleOptions[this.highlightedIndex].scrollIntoView({{ block: 'nearest' }});
                }}
            }}
            
            select(value, text) {{
                this.selectedValue = value;
                this.trigger.querySelector('.select-text').textContent = text || 'All Artists';
                
                this.optionsContainer.querySelectorAll('.select-option').forEach(opt => {{
                    opt.classList.toggle('selected', opt.dataset.value === value);
                }});
                
                this.close();
                this.onChange(value);
            }}
            
            setOptions(options) {{
                this.optionsContainer.innerHTML = options.map(opt => `
                    <div class="select-option ${{opt.value === this.selectedValue ? 'selected' : ''}}" 
                         data-value="${{opt.value}}">${{opt.text}}</div>
                `).join('');
            }}
            
            getValue() {{
                return this.selectedValue;
            }}
            
            setValue(value) {{
                const option = this.optionsContainer.querySelector(`[data-value="${{value}}"]`);
                if (option) {{
                    this.select(value, option.textContent);
                }}
            }}
            
            clear() {{
                this.select('', 'All Artists');
            }}
        }}

        // Initialize
        loadStats();
        loadFilters();
        loadTracks(1);
    </script>
</body>
</html>"##,
        total_duration
    );

    std::fs::write(output_path, html)?;
    Ok(())
}
