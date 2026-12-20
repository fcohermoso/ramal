//! The language of the texts (#19, PRD story 51): `locales/en.yml` is the
//! source and the fallback, `locales/es.yml` the first translation. It is
//! one for the whole process, GPUI Kit's components included.

use ramal_core::settings::{LanguageChoice, Problem, Warning};
use ramal_git::GitError;
use rust_i18n::t;

/// A text in the current language, ready for an element.
macro_rules! tr {
    ($($all:tt)*) => {
        gpui_kit::SharedString::from(rust_i18n::t!($($all)*).into_owned())
    };
}

/// A text that depends on a count: `key.one` or `key.other`, with
/// `%{count}` as a number for people.
macro_rules! t_count {
    ($key:expr, $n:expr) => {{
        let n: usize = $n;
        let form = if n == 1 { "one" } else { "other" };
        rust_i18n::t!(
            format!("{}.{form}", $key),
            count = $crate::i18n::format_number(n)
        )
        .into_owned()
    }};
    // With more values than the count.
    ($key:expr, $n:expr, $($name:ident = $value:expr),+ $(,)?) => {{
        let n: usize = $n;
        let form = if n == 1 { "one" } else { "other" };
        rust_i18n::t!(
            format!("{}.{form}", $key),
            count = $crate::i18n::format_number(n),
            $($name = $value),+
        )
        .into_owned()
    }};
}

pub(crate) use {t_count, tr};

/// Sets the language of the whole app. Texts already made stay as they
/// are, so it is called at startup.
pub fn set_language(choice: LanguageChoice) {
    gpui_kit::component::set_locale(language_for(choice, sys_locale::get_locales()));
}

/// The language in use, as its file is named.
pub fn language() -> String {
    rust_i18n::locale().to_string()
}

/// The language of `choice`; for the system's, the first of its languages
/// that Ramal has, or English.
pub fn language_for(
    choice: LanguageChoice,
    system: impl IntoIterator<Item = String>,
) -> &'static str {
    match choice {
        LanguageChoice::English => "en",
        LanguageChoice::Spanish => "es",
        LanguageChoice::System => system
            .into_iter()
            .find_map(|tag| match tag.split(['-', '_', '.']).next() {
                Some("en") => Some("en"),
                Some("es") => Some("es"),
                _ => None,
            })
            .unwrap_or("en"),
    }
}

/// The language that `choice` would start in, if it is not the current one.
pub(crate) fn after_restart(choice: LanguageChoice) -> Option<&'static str> {
    let next = language_for(choice, sys_locale::get_locales());
    (next != language()).then_some(next)
}

/// Every text of a language, by its key.
pub fn messages(locale: &str) -> Vec<(String, String)> {
    crate::_rust_i18n_backend()
        .messages_for_locale(locale)
        .unwrap_or_default()
        .into_iter()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

/// A number with the separators of the language.
pub fn format_number(n: usize) -> String {
    let digits = n.to_string();
    let from = t!("format.thousands_from").parse().unwrap_or(1000);
    if n < from {
        return digits;
    }
    let separator = t!("format.thousands");
    let mut out = String::with_capacity(digits.len() * 2);
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(&separator);
        }
        out.push(d);
    }
    out
}

/// What went wrong. What git said goes as it is, in English.
pub fn error_text(e: &GitError) -> String {
    match e {
        GitError::NotFound { .. } => t!("error.no_git"),
        GitError::UnreadableVersion { path, output } => t!(
            "error.git_version",
            path = path.display(),
            output = format!("{output:?}")
        ),
        GitError::TooOld { found, .. } => t!(
            "error.git_too_old",
            found = found,
            needed = ramal_git::MIN_GIT_VERSION
        ),
        GitError::NotARepository { path, .. } => t!("error.not_a_repo", path = path.display()),
        GitError::UnsupportedObjectFormat { format } => {
            t!("error.object_format", format = format)
        }
        GitError::Spawn { command, source } => {
            t!("error.spawn", command = command, error = source)
        }
        GitError::Failed {
            command,
            code,
            stderr,
        } => t!(
            "error.failed",
            command = command,
            // Without a code a signal ended it.
            code = code.map_or_else(|| "-".to_string(), |c| c.to_string()),
            output = stderr
        ),
        GitError::Parse(e) => t!("error.parse", error = e),
    }
    .into_owned()
}

/// What is wrong in `settings.toml`.
pub fn warning_text(w: &Warning) -> String {
    let problem = match &w.problem {
        Problem::NotValid(value) => t!("prefs.warning.not_valid", value = value),
        Problem::Unknown => t!("prefs.warning.unknown"),
        Problem::NotATable => t!("prefs.warning.not_a_table"),
        Problem::Unreadable { path, why } => {
            t!(
                "prefs.warning.unreadable",
                file = path.display(),
                error = why
            )
        }
    };
    if w.key.is_empty() {
        problem.into_owned()
    } else {
        format!("{}: {problem}", w.key)
    }
}
