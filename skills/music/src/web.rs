//! Each service's web player, for a device that has no app for it: Ari for
//! Linux plays Tidal, Deezer and Amazon Music this way, and Spotify and
//! Apple Music too when their apps aren't there. Browsers won't start a song
//! by themselves, so these open the song or the search, ready to play.

extern crate alloc;
use alloc::format;
use alloc::string::String;

use crate::spotify::percent_encode;

/// The service's web search for `query`, or None for a service it doesn't
/// know.
pub fn search_url(service: &str, query: &str) -> Option<String> {
    let q = percent_encode(query);
    Some(match service {
        "spotify" => format!("https://open.spotify.com/search/{q}"),
        "apple_music" => format!("https://music.apple.com/search?term={q}"),
        "tidal" => format!("https://listen.tidal.com/search?q={q}"),
        "deezer" => format!("https://www.deezer.com/search/{q}"),
        "amazon_music" => format!("https://music.amazon.com/search/{q}"),
        _ => return None,
    })
}

/// A Spotify track's page on its web player, from its `spotify:track:` URI.
pub fn spotify_track_url(uri: &str) -> Option<String> {
    let id = uri.strip_prefix("spotify:track:").filter(|id| !id.is_empty())?;
    Some(format!("https://open.spotify.com/track/{id}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_service_searches_its_web_player() {
        assert_eq!(
            search_url("tidal", "hotel california").as_deref(),
            Some("https://listen.tidal.com/search?q=hotel%20california")
        );
        assert_eq!(
            search_url("deezer", "ac/dc").as_deref(),
            Some("https://www.deezer.com/search/ac%2Fdc")
        );
        for service in ["spotify", "apple_music", "amazon_music"] {
            assert!(search_url(service, "x").is_some(), "{service}");
        }
        assert_eq!(search_url("youtube_music", "x"), None);
    }

    #[test]
    fn a_spotify_track_opens_on_its_web_page() {
        assert_eq!(
            spotify_track_url("spotify:track:4cOdK2wGLETKBW3PvgPWqT").as_deref(),
            Some("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT")
        );
        assert_eq!(spotify_track_url("spotify:album:x"), None);
    }
}
