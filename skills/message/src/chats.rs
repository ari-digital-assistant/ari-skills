//! The user's chats in an app that sends for Ari, on a computer that has
//! one. The engine finds them, when a request asks it to with
//! [`crate::action::or_by_chat`]; which one is meant is worked out here.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::parse::{names_contact, words};

/// The services such an app may have. Matrix goes this way only if the user
/// chooses it, as the skill can send that itself.
const SERVICES: &[&str] = &["whatsapp", "telegram", "slack", "messenger"];

pub fn may_have(service: &str) -> bool {
    SERVICES.contains(&service)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub group: bool,
    /// What tells it from another with the same title.
    pub detail: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Found {
    pub chats: Vec<Chat>,
    /// Whether these are all there are by that name.
    pub complete: bool,
}

/// What the engine found, or chats kept by [`to_json`].
pub fn from_json(json: &str) -> Option<Found> {
    let found: serde_json::Value = serde_json::from_str(json).ok()?;
    let chats = found.get("chats")?.as_array()?.iter().filter_map(|chat| {
        let text = |key: &str| chat.get(key)?.as_str().map(str::to_string);
        Some(Chat {
            id: text("id")?,
            title: text("title")?,
            group: text("kind").as_deref() == Some("group"),
            detail: text("detail"),
        })
    });
    Some(Found {
        chats: chats.collect(),
        complete: found.get("complete")?.as_bool()?,
    })
}

/// `chats` as the engine gives them, to keep while the user picks one.
pub fn to_json(chats: &[&Chat]) -> String {
    let chats: Vec<serde_json::Value> = chats
        .iter()
        .map(|chat| {
            serde_json::json!({
                "id": chat.id,
                "title": chat.title,
                "kind": if chat.group { "group" } else { "person" },
                "detail": chat.detail,
            })
        })
        .collect();
    serde_json::json!({ "chats": chats, "complete": true }).to_string()
}

#[derive(Debug, PartialEq, Eq)]
pub enum Choice<'a> {
    Nobody,
    One(&'a Chat),
    /// To ask the user about.
    Several(Vec<&'a Chat>),
    /// Several with one title and nothing to tell them apart by.
    Alike(&'a Chat),
}

/// Which of `chats` the user means by `name`. One titled just that comes
/// before the others, and a person before the groups they're in.
pub fn choose<'a>(name: &str, chats: &'a [Chat]) -> Choice<'a> {
    let mut meant: Vec<&Chat> = chats.iter().collect();
    // Each is a narrowing only if it leaves someone: the app finds "José"
    // for "jose", which these don't know to be the same.
    let narrowings: [&dyn Fn(&Chat) -> bool; 3] = [
        &|chat| names_contact(name, &chat.title),
        &|chat| words(&chat.title) == words(name),
        &|chat| !chat.group,
    ];
    for fits in narrowings {
        if meant.iter().any(|chat| fits(chat)) {
            meant.retain(|chat| fits(chat));
        }
    }
    among(meant)
}

fn among(meant: Vec<&Chat>) -> Choice<'_> {
    match meant.as_slice() {
        [] => Choice::Nobody,
        [chat] => Choice::One(chat),
        [first, rest @ ..] => {
            let same = |chat: &&Chat| {
                chat.title == first.title && (chat.detail.is_none() || chat.detail == first.detail)
            };
            let alike = rest.iter().all(|chat| chat.title == first.title)
                && (first.detail.is_none() || rest.iter().any(same));
            if alike {
                Choice::Alike(first)
            } else {
                Choice::Several(meant)
            }
        }
    }
}

/// Which of `offered` the user's `answer` picks, by the words and digits only
/// some of them have. `None` when it has none of those.
pub fn pick<'a>(answer: &str, offered: &'a [Chat]) -> Option<Choice<'a>> {
    let known = |chat: &Chat| {
        let mut known = words(&chat.title);
        known.extend(words(chat.detail.as_deref().unwrap_or_default()));
        known
    };
    let all: Vec<Vec<String>> = offered.iter().map(known).collect();
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
    let said = words(answer);
    let said_digits = digits(answer);
    let telling: Vec<usize> = all
        .iter()
        .zip(offered)
        .map(|(own, chat)| {
            let shared = |word: &String| all.iter().all(|words| words.contains(word));
            let by_word = said.iter().filter(|word| own.contains(word) && !shared(word)).count();
            // "3 4 5 6", as speech recognition may write it.
            let by_digits = !said_digits.is_empty()
                && chat.detail.as_deref().is_some_and(|detail| digits(detail) == said_digits);
            by_word + usize::from(by_digits)
        })
        .collect();
    let most = telling.iter().copied().max().filter(|most| *most > 0)?;
    let picked = offered.iter().zip(&telling).filter(|(_, n)| **n == most).map(|(chat, _)| chat);
    Some(among(picked.collect()))
}

/// What to call `chat`: its title, with what tells it apart if another of
/// `others` has the same one. On Matrix people name themselves, and a
/// stranger could be "Mum", so there it always says more.
pub fn label(service: &str, chat: &Chat, others: &[Chat]) -> String {
    let shared = others.iter().any(|other| other.id != chat.id && other.title == chat.title);
    let self_named = service == "matrix" && !chat.group;
    match &chat.detail {
        Some(detail) if shared || self_named => alloc::format!("{}, {detail}", chat.title),
        _ => chat.title.clone(),
    }
}

/// Whether a message to `chat` is read back first even for someone who has
/// turned that off: a Slack channel reaches everybody in it, and on Matrix
/// the name may not be who it says.
pub fn always_confirmed(service: &str, chat: &Chat) -> bool {
    service == "matrix" || (service == "slack" && chat.group)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str, title: &str, detail: Option<&str>) -> Chat {
        Chat { id: id.into(), title: title.into(), group: false, detail: detail.map(str::to_string) }
    }

    fn group(id: &str, title: &str) -> Chat {
        Chat { group: true, ..person(id, title, None) }
    }

    #[test]
    fn chats_read_as_the_engine_writes_them_and_back() {
        let json = r#"{"chats":[
            {"id":"1","title":"Gail Borg","kind":"person","detail":"number ending 3456"},
            {"id":"2","title":"Gail's party","kind":"group","detail":null},
            {"id":"3","title":"Gail","kind":"unknown","detail":null}
        ],"complete":false}"#;
        let found = from_json(json).unwrap();
        let chats =
            [person("1", "Gail Borg", Some("number ending 3456")), group("2", "Gail's party"), person("3", "Gail", None)];
        assert_eq!(found, Found { chats: chats.to_vec(), complete: false });
        let kept = to_json(&chats.iter().collect::<Vec<_>>());
        assert_eq!(from_json(&kept).unwrap().chats, chats);
        assert_eq!(from_json("nonsense"), None);
    }

    #[test]
    fn the_one_they_mean_is_the_closest_by_name_and_a_person_before_a_group() {
        let chats = [group("1", "Gail's party"), person("2", "Gail Borg", None), person("3", "Gailina Zahra", None)];
        assert_eq!(choose("gail", &chats), Choice::One(&chats[1]));
        assert_eq!(choose("Gail's party", &chats), Choice::One(&chats[0]));

        let chats = [person("1", "Gail Borg", None), person("2", "Gail", None)];
        assert_eq!(choose("gail", &chats), Choice::One(&chats[1]));

        let chats = [person("1", "José", None)];
        assert_eq!(choose("jose", &chats), Choice::One(&chats[0]), "the app says it's him");
        assert_eq!(choose("gail", &[]), Choice::Nobody);
    }

    #[test]
    fn several_are_asked_about_unless_nothing_tells_them_apart() {
        let two = [person("1", "Gail Borg", None), person("2", "Gail Zahra", None)];
        assert_eq!(choose("gail", &two), Choice::Several(two.iter().collect()));

        let same = |first, second| [person("1", "Gail Borg", first), person("2", "Gail Borg", second)];
        let apart = same(Some("number ending 3456"), Some("number ending 7890"));
        assert_eq!(choose("gail", &apart), Choice::Several(apart.iter().collect()));
        for alike in [same(None, None), same(Some("gail.borg.7"), None), same(None, Some("gail.borg.7")), same(Some("a"), Some("a"))] {
            assert_eq!(choose("gail", &alike), Choice::Alike(&alike[0]));
        }
    }

    #[test]
    fn an_answer_picks_by_what_only_some_have() {
        let offered = [
            person("1", "Gail Borg", Some("number ending 3456")),
            person("2", "Gail Borg", Some("number ending 7890")),
            person("3", "Gail Zahra", None),
        ];
        assert_eq!(pick("Zahra.", &offered), Some(Choice::One(&offered[2])));
        assert_eq!(pick("the one ending 7890", &offered), Some(Choice::One(&offered[1])));
        assert_eq!(pick("number ending 3 4 5 6", &offered), Some(Choice::One(&offered[0])));
        assert_eq!(pick("Gail Borg", &offered), Some(Choice::Several(offered[..2].iter().collect())));
        assert_eq!(pick("gail", &offered), None);
        assert_eq!(pick("mario", &offered), None);
    }

    #[test]
    fn a_shared_title_is_said_with_what_tells_it_apart() {
        let chats = [
            person("1", "Gail Borg", Some("number ending 3456")),
            person("2", "Gail Borg", Some("number ending 7890")),
            person("3", "Gail Zahra", Some("number ending 1111")),
        ];
        assert_eq!(label("whatsapp", &chats[0], &chats), "Gail Borg, number ending 3456");
        assert_eq!(label("whatsapp", &chats[2], &chats), "Gail Zahra");
    }

    #[test]
    fn on_matrix_a_person_is_always_said_with_their_username() {
        let gail = [person("1", "Gail", Some("gail on example.org"))];
        assert_eq!(label("matrix", &gail[0], &gail), "Gail, gail on example.org");
        let room = [Chat { detail: Some("8 members".into()), ..group("2", "Book club") }];
        assert_eq!(label("matrix", &room[0], &room), "Book club");
    }

    #[test]
    fn a_slack_channel_and_anyone_on_matrix_are_always_read_back() {
        let (gail, general) = (person("1", "Gail", None), group("2", "general"));
        assert!(always_confirmed("slack", &general));
        assert!(!always_confirmed("slack", &gail));
        assert!(!always_confirmed("whatsapp", &general));
        assert!(always_confirmed("matrix", &gail));
    }
}
