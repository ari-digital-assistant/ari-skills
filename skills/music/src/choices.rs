//! The "Default music service" dropdown: Last used, Ask each time, then each
//! service this device can play, saying whether it plays in an app or in the
//! browser. The skill fills it, as the services differ by device.

extern crate alloc;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use ari_skill_sdk::settings::SelectOpt;
use ari_skill_sdk::MediaService;

/// The dropdown's options. `t` looks up one of the skill's strings with its
/// arguments, falling back to the key.
pub fn options(available: &[MediaService], t: impl Fn(&str, &[(&str, &str)]) -> String) -> Vec<SelectOpt> {
    let choice = |value: &str, label: String| SelectOpt { value: value.to_string(), label };
    let mut options = Vec::from([
        choice("last_used", t("default_last_used", &[])),
        choice("ask", t("default_ask", &[])),
    ]);
    for service in available {
        let name = t(&format!("service_{}", service.id), &[]);
        let how = if service.web { "service_web" } else { "service_app" };
        options.push(choice(&service.id, t(how, &[("service", &name)])));
    }
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    fn english(key: &str, args: &[(&str, &str)]) -> String {
        let name = args.first().map(|(_, value)| *value).unwrap_or("");
        match key {
            "default_last_used" => "Last used".into(),
            "default_ask" => "Ask each time".into(),
            "service_spotify" => "Spotify".into(),
            "service_tidal" => "Tidal".into(),
            "service_app" => format!("{name} (app)"),
            "service_web" => format!("{name} (web)"),
            other => other.into(),
        }
    }

    #[test]
    fn each_service_says_whether_it_plays_in_an_app_or_the_browser() {
        let available = [
            MediaService { id: "spotify".into(), web: false },
            MediaService { id: "tidal".into(), web: true },
        ];
        let shown: Vec<(String, String)> =
            options(&available, english).into_iter().map(|o| (o.value, o.label)).collect();
        let pair = |v: &str, l: &str| (v.to_string(), l.to_string());
        assert_eq!(
            shown,
            [
                pair("last_used", "Last used"),
                pair("ask", "Ask each time"),
                pair("spotify", "Spotify (app)"),
                pair("tidal", "Tidal (web)"),
            ]
        );
    }

    #[test]
    fn with_nothing_to_play_only_the_two_rules_are_offered() {
        assert_eq!(options(&[], english).len(), 2);
    }
}
