//! Email addresses: reading one out of what the user typed or said, and
//! settling who a name means between the addresses they've given Ari and
//! their contacts.

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::parse::names_contact;

/// Somebody who can be written to: their name, then their address.
pub type Person = (String, String);

/// The email address in `text`, typed or spoken.
pub fn address(text: &str) -> Option<String> {
    typed(text).or_else(|| spoken(text))
}

/// The address written out in `text`: "it's gail@example.com".
pub fn typed(text: &str) -> Option<String> {
    text.split_whitespace().map(bare).find_map(checked)
}

/// The address said in `text`: "gail at example dot com".
pub fn spoken(text: &str) -> Option<String> {
    let words: Vec<&str> = text
        .split_whitespace()
        .map(bare)
        .skip_while(|word| {
            ["it's", "it’s", "it", "is", "è"].contains(&word.to_lowercase().as_str())
        })
        .collect();
    let written = |joined| words.iter().map(|word| written(word, joined)).collect::<String>();
    checked(&written(false)).or_else(|| checked(&written(true)))
}

/// A word of a spoken address as it's written. Speech recognition can run
/// "at" into the next word, giving "atExample.com" or "atexample.com":
/// `joined` takes those apart.
fn written(word: &str, joined: bool) -> String {
    let lower = word.to_lowercase();
    let symbol = match lower.as_str() {
        "at" | "chiocciola" => "@",
        "dot" | "punto" => ".",
        "dash" | "hyphen" | "trattino" => "-",
        "underscore" => "_",
        "plus" => "+",
        _ => {
            let domain = ["at", "chiocciola"]
                .iter()
                .find_map(|at| word.strip_prefix(at))
                .filter(|rest| rest.starts_with(char::is_uppercase) || rest.contains('.'));
            return match domain {
                Some(domain) if joined => format!("@{}", domain.to_lowercase()),
                _ => lower,
            };
        }
    };
    symbol.to_string()
}

/// `word` without the punctuation a sentence puts around it.
fn bare(word: &str) -> &str {
    word.trim_matches(|c: char| ",;:.!?\"'()<>".contains(c))
}

/// `said`, if it's an address. Narrower than the standard allows: a phone
/// drops it into a `mailto:` link as it is, where `?` or `&` would add to the
/// message.
fn checked(said: &str) -> Option<String> {
    let (local, domain) = said.split_once('@')?;
    let sound = |part: &str, extra: &str| {
        part.split('.').all(|label| {
            !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || extra.contains(c))
        })
    };
    (sound(local, "_+-'") && domain.contains('.') && sound(domain, "-")).then(|| said.to_string())
}

/// The person remembered by that very name.
pub fn remembered_as<'a>(name: &str, remembered: &'a [Person]) -> Option<&'a Person> {
    remembered.iter().find(|(who, _)| same_name(name, who))
}

/// Everyone `name` could mean. Someone both remembered and in the contacts
/// has the address the user gave.
pub fn people(name: &str, remembered: &[Person], contacts: Vec<Person>) -> Vec<Person> {
    let mut found: Vec<Person> =
        remembered.iter().filter(|(who, _)| names_contact(name, who)).cloned().collect();
    let given = found.len();
    for contact in contacts {
        if remembered_as(&contact.0, &found[..given]).is_none() {
            found.push(contact);
        }
    }
    found
}

/// `remembered` with `address` for `name`, in place of any it had.
pub fn remember(mut remembered: Vec<Person>, name: &str, address: &str) -> Vec<Person> {
    remembered.retain(|(who, _)| !same_name(name, who));
    remembered.push((name.to_string(), address.to_string()));
    remembered
}

fn same_name(one: &str, other: &str) -> bool {
    names_contact(one, other) && names_contact(other, one)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(name: &str, address: &str) -> Person {
        (name.to_string(), address.to_string())
    }

    #[test]
    fn a_typed_address_is_read_out_of_the_sentence() {
        for said in [
            "gail@example.com",
            "It's gail@example.com.",
            "Gail's is <gail@example.com>, I think",
            "\"gail@example.com\"",
        ] {
            assert_eq!(address(said).as_deref(), Some("gail@example.com"), "{said}");
        }
        assert_eq!(address("Gail.O'Brien+ari@mail.example.co.uk").as_deref(), Some("Gail.O'Brien+ari@mail.example.co.uk"));
    }

    #[test]
    fn a_spoken_address_is_put_together() {
        for (said, meant) in [
            ("Gail at Example dot com.", "gail@example.com"),
            ("It's gail dot borg at example.com", "gail.borg@example.com"),
            ("gail@example dot com", "gail@example.com"),
            ("gail underscore 42 at my dash mail dot org", "gail_42@my-mail.org"),
            ("È gail punto borg chiocciola example punto com", "gail.borg@example.com"),
            ("Zebedee atExample.com", "zebedee@example.com"),
            ("Zebedee atexample.com.", "zebedee@example.com"),
            ("Zebedee atExample dot com", "zebedee@example.com"),
            ("gail at attic.com", "gail@attic.com"),
        ] {
            assert_eq!(address(said).as_deref(), Some(meant), "{said}");
        }
    }

    #[test]
    fn what_isn_t_an_address_is_refused() {
        for said in [
            "",
            "Gail",
            "I don't know",
            "gail at work",
            "Gail Atkins",
            "gail attard dot com",
            "gail@example",
            "@example.com",
            "gail@.com",
            "gail@example..com",
            "gail@home@example.com",
            "gail@example.com?bcc=mario@example.com",
            "gail&co@example.com",
        ] {
            assert_eq!(address(said), None, "{said}");
        }
    }

    #[test]
    fn a_remembered_name_is_matched_whole() {
        let remembered = [person("Gail Borg", "gail@example.com")];
        assert_eq!(remembered_as("gail borg", &remembered), Some(&remembered[0]));
        assert_eq!(remembered_as("gail", &remembered), None);
        assert_eq!(remembered_as("Gail Borg Vella", &remembered), None);
    }

    #[test]
    fn part_of_a_name_finds_the_remembered_and_the_contacts() {
        let remembered = [person("Gail Borg", "gail@example.com"), person("Mario", "mario@example.com")];
        let contacts = [person("Gail Vella", "vella@example.com")];
        assert_eq!(
            people("gail", &remembered, contacts.to_vec()),
            [remembered[0].clone(), contacts[0].clone()]
        );
    }

    #[test]
    fn someone_in_both_is_one_person_at_the_address_given() {
        let remembered = [person("Gail Borg", "new@example.com")];
        let contacts = [person("gail borg", "old@example.com")];
        assert_eq!(people("gail", &remembered, contacts.to_vec()), remembered);
    }

    #[test]
    fn two_contacts_of_one_name_stay_two_people() {
        let contacts = [person("Gail Borg", "one@example.com"), person("Gail Borg", "two@example.com")];
        assert_eq!(people("gail", &[], contacts.to_vec()), contacts);
    }

    #[test]
    fn a_new_address_replaces_the_old_one() {
        let remembered = [person("Gail Borg", "old@example.com"), person("Mario", "mario@example.com")];
        assert_eq!(
            remember(remembered.to_vec(), "gail borg", "new@example.com"),
            [remembered[1].clone(), person("gail borg", "new@example.com")]
        );
    }
}
