//! Dates, numbers and messages in Spanish (PRD story 51). The language is
//! one for the whole process, so these tests have their own.

use std::path::PathBuf;

use jiff::tz::TimeZone;
use ramal_core::settings::{DateFormat, LanguageChoice, SettingsFile};
use ramal_git::GitError;
use ramal_test_support::EPOCH;
use ramal_ui::diff_options::{DifftoolButton, format_size};
use ramal_ui::i18n::{error_text, format_number, language, set_language, warning_text};
use ramal_ui::labels::format_date;

fn spanish() {
    set_language(LanguageChoice::Spanish);
}

#[test]
fn the_kit_follows_the_language() {
    spanish();
    assert_eq!(language(), "es");
    assert_eq!(&*gpui_kit::component::locale(), "es");
}

#[test]
fn dates_have_spanish_months() {
    spanish();
    // EPOCH is 2023-11-14 22:13:20 UTC.
    let show = |secs, f| format_date(secs, &TimeZone::UTC, f, secs);
    assert_eq!(show(EPOCH, DateFormat::DateTime), "14 nov 2023 22:13");
    assert_eq!(show(EPOCH, DateFormat::Date), "14 nov 2023");
    assert_eq!(show(EPOCH, DateFormat::IsoDateTime), "2023-11-14 22:13");
    assert_eq!(show(EPOCH, DateFormat::IsoDate), "2023-11-14");
    let months: Vec<String> = (0..12)
        .map(|m| show(1_673_740_800 + m * 2_629_800, DateFormat::Date))
        .map(|d| d.split(' ').nth(1).unwrap().to_string())
        .collect();
    assert_eq!(
        months.join(" "),
        "ene feb mar abr may jun jul ago sep oct nov dic"
    );
}

#[test]
fn relative_dates_agree_in_number() {
    spanish();
    const DAY: i64 = 86_400;
    let ago = |secs| format_date(EPOCH - secs, &TimeZone::UTC, DateFormat::Relative, EPOCH);
    assert_eq!(ago(0), "hace 0 segundos");
    assert_eq!(ago(60), "hace 1 minuto");
    assert_eq!(ago(5 * 3600), "hace 5 horas");
    assert_eq!(ago(DAY), "hace 1 día");
    assert_eq!(ago(14 * DAY), "hace 2 semanas");
    assert_eq!(ago(31 * DAY), "hace 1 mes");
    assert_eq!(ago(90 * DAY), "hace 3 meses");
    assert_eq!(ago(800 * DAY), "hace 2 años");
    assert_eq!(ago(-120), "dentro de 2 minutos");
}

#[test]
fn numbers_use_the_spanish_separators() {
    spanish();
    assert_eq!(format_number(999), "999");
    // Spanish only groups from five digits.
    assert_eq!(format_number(1234), "1234");
    assert_eq!(format_number(12_345), "12.345");
    assert_eq!(format_number(1_234_567), "1.234.567");
    assert_eq!(format_size(1536), "1,5 KB");
}

#[test]
fn the_message_is_translated_and_what_git_said_is_not() {
    spanish();
    let path = PathBuf::from("carpeta");
    let not_a_repo = GitError::NotARepository {
        path,
        stderr: String::new(),
    };
    assert_eq!(
        error_text(&not_a_repo),
        "carpeta no es un repositorio de git"
    );
    let failed = GitError::Failed {
        command: "git log".into(),
        code: Some(128),
        stderr: "fatal: bad object HEAD".into(),
    };
    assert_eq!(
        error_text(&failed),
        "`git log` ha fallado (128): fatal: bad object HEAD"
    );
    assert_eq!(
        DifftoolButton::new(Some("meld"), false).label,
        "Abrir en meld"
    );
}

#[test]
fn the_warnings_of_the_settings_are_translated() {
    spanish();
    let dir = tempfile::tempdir().unwrap();
    let file = SettingsFile::at(dir.path().join("settings.toml"));
    std::fs::write(file.path(), "theme = \"sepia\"\nsky = 1\ncolumns = 3\n").unwrap();
    let texts: Vec<_> = file.load().1.iter().map(warning_text).collect();
    assert_eq!(
        texts,
        [
            "theme: \"sepia\" no es válido; se usa el valor por defecto",
            "sky: ajuste desconocido",
            "columns: tiene que ser una tabla; se usan los valores por defecto",
        ]
    );
}

/// Word for word, as PRD 05 has them (stories 7 and 8).
#[test]
fn installing_an_update_speaks_spanish() {
    let texts: std::collections::BTreeMap<_, _> =
        ramal_ui::i18n::messages("es").into_iter().collect();
    for (key, text) in [
        ("updates.downloading", "Descargando Ramal %{version}…"),
        (
            "updates.error.not_signed",
            "La descarga no está firmada por Ramal. No se ha instalado.",
        ),
        ("network.close_confirm", "Cancelar y cerrar"),
    ] {
        assert_eq!(texts[key], text, "{key}");
    }
}
