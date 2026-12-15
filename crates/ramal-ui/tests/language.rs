//! Which language Ramal starts in (PRD story 51), and numbers in English.

use ramal_core::settings::LanguageChoice;
use ramal_ui::diff_options::format_size;
use ramal_ui::i18n::{format_number, language_for};

fn chosen(choice: LanguageChoice, system: &[&str]) -> &'static str {
    language_for(choice, system.iter().map(|s| (*s).to_string()))
}

#[test]
fn the_system_decides_unless_one_was_chosen() {
    use LanguageChoice::{English, Spanish, System};
    assert_eq!(chosen(System, &["es-ES"]), "es");
    assert_eq!(chosen(System, &["es_MX.UTF-8"]), "es");
    assert_eq!(chosen(System, &["en-GB", "es-ES"]), "en");
    assert_eq!(chosen(Spanish, &["en-US"]), "es");
    assert_eq!(chosen(English, &["es-ES"]), "en");
}

#[test]
fn the_first_language_of_the_system_that_ramal_has_is_used() {
    assert_eq!(chosen(LanguageChoice::System, &["ca-ES", "es-ES"]), "es");
    assert_eq!(chosen(LanguageChoice::System, &["fr-FR", "de"]), "en");
    // Estonian is not Spanish.
    assert_eq!(chosen(LanguageChoice::System, &["est-EE"]), "en");
    assert_eq!(chosen(LanguageChoice::System, &[]), "en");
}

#[test]
fn numbers_have_commas_in_english() {
    assert_eq!(format_number(999), "999");
    assert_eq!(format_number(1234), "1,234");
    assert_eq!(format_number(1_234_567), "1,234,567");
    assert_eq!(format_size(1536), "1.5 KB");
}
