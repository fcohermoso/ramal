//! `settings.toml` (PRD stories 49 and 52): every setting has a default,
//! an invalid value falls back to it with a warning, and saving keeps what
//! the user wrote by hand.

use ramal_core::integrations::{CustomProvider, IssueLinking};
use ramal_core::settings::{
    DateFormat, DateType, DetailPosition, FileView, GraphStyle, IntegrationSettings,
    LanguageChoice, MessageSettings, Presentation, Settings, SettingsFile, ThemeChoice,
    VisibleColumns,
};

struct Fixture {
    _dir: tempfile::TempDir,
    file: SettingsFile,
}

fn with(text: Option<&str>) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let file = SettingsFile::at(dir.path().join("Ramal").join("settings.toml"));
    if let Some(t) = text {
        std::fs::create_dir_all(file.path().parent().unwrap()).unwrap();
        std::fs::write(file.path(), t).unwrap();
    }
    Fixture { _dir: dir, file }
}

impl Fixture {
    fn text(&self) -> String {
        std::fs::read_to_string(self.file.path()).unwrap()
    }
}

/// Every setting with a value that is not its default.
fn changed() -> Settings {
    Settings {
        date_format: DateFormat::Relative,
        date_type: DateType::Commit,
        graph_style: GraphStyle::Angular,
        graph_colours: vec![0x112233, 0xffffff],
        initial_commits: 50,
        more_commits: 20,
        centre_detail: false,
        show_uncommitted: false,
        only_current_branch: true,
        search_depth: 5,
        columns: VisibleColumns {
            date: false,
            author: true,
            commit: false,
        },
        theme: ThemeChoice::Dark,
        language: LanguageChoice::Spanish,
        check_for_updates: false,
        messages: MessageSettings {
            signature: false,
            shortcodes: false,
            markdown: false,
        },
        presentation: Presentation {
            dim_merges: true,
            dim_not_head: true,
            combine_labels: false,
            detail: DetailPosition::Bottom,
            files: FileView::List,
        },
        integrations: IntegrationSettings {
            issue_linking: Some(IssueLinking {
                regex: r"#(\d+)".to_string(),
                url: "https://x.org/$1".to_string(),
            }),
            providers: vec![
                CustomProvider {
                    name: "Corp".to_string(),
                    template: "$1/$2/$3/new?b=$4".to_string(),
                },
                CustomProvider {
                    name: "Other".to_string(),
                    template: "https://o/$4".to_string(),
                },
            ],
        },
    }
}

#[test]
fn without_a_file_every_setting_has_neos_default() {
    let f = with(None);
    let (s, warnings) = f.file.load();
    assert!(warnings.is_empty());
    assert_eq!(s, Settings::default());
    assert_eq!(s.date_format, DateFormat::DateTime);
    assert_eq!(s.date_type, DateType::Author);
    assert_eq!(s.graph_style, GraphStyle::Rounded);
    assert_eq!(s.graph_colours.len(), 12);
    assert_eq!((s.initial_commits, s.more_commits), (300, 100));
    assert!(s.centre_detail && s.show_uncommitted && !s.only_current_branch);
    assert_eq!(s.search_depth, 2);
    assert_eq!(s.theme, ThemeChoice::System);
    assert_eq!(s.language, LanguageChoice::System);
    assert!(s.columns.date && s.columns.author && s.columns.commit);
    assert!(s.messages.signature && s.messages.shortcodes && s.messages.markdown);
    let p = s.presentation;
    assert!(!p.dim_merges && !p.dim_not_head && p.combine_labels);
    assert_eq!(p.detail, DetailPosition::Inline);
    assert_eq!(p.files, FileView::Tree);
    assert!(!f.file.path().exists(), "reading writes nothing");
}

#[test]
fn what_is_saved_is_read_back() {
    let f = with(None);
    f.file.save(&changed()).unwrap();
    assert_eq!(f.file.load(), (changed(), vec![]));
    f.file.save(&Settings::default()).unwrap();
    assert_eq!(f.file.load(), (Settings::default(), vec![]));
}

#[test]
fn the_file_is_readable_by_hand() {
    let f = with(None);
    f.file.save(&changed()).unwrap();
    assert_eq!(
        f.text(),
        r##"date_format = "relative"
date_type = "commit"
graph_style = "angular"
graph_colours = ["#112233", "#ffffff"]
initial_commits = 50
more_commits = 20
centre_detail = false
show_uncommitted = false
only_current_branch = true
search_depth = 5
theme = "dark"
language = "es"
check_for_updates = false

[columns]
date = false
author = true
commit = false

[messages]
signature = false
shortcodes = false
markdown = false

[presentation]
dim_merges = true
dim_not_head = true
combine_labels = false
detail = "bottom"
files = "list"

[integrations.issues]
regex = '#(\d+)'
url = "https://x.org/$1"

[[integrations.providers]]
name = "Corp"
template = "$1/$2/$3/new?b=$4"

[[integrations.providers]]
name = "Other"
template = "https://o/$4"
"##
    );
}

#[test]
fn an_invalid_value_uses_the_default_and_warns() {
    let f = with(Some(
        r##"date_format = "yesterday"
graph_colours = ["#0085d9", "red"]
initial_commits = 0
more_commits = "many"
search_depth = -1
centre_detail = false
theme = "light"
colour_of_the_sky = "blue"

[columns]
author = "no"
commit = false
"##,
    ));
    let (s, warnings) = f.file.load();
    let expected = Settings {
        centre_detail: false,
        theme: ThemeChoice::Light,
        columns: VisibleColumns {
            commit: false,
            ..VisibleColumns::default()
        },
        ..Settings::default()
    };
    assert_eq!(s, expected, "the valid ones apply");
    let keys: Vec<_> = warnings.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "date_format",
            "graph_colours",
            "initial_commits",
            "more_commits",
            "search_depth",
            "columns.author",
            "colour_of_the_sky",
        ]
    );
    let text = warnings[0].to_string();
    assert!(
        text.contains("date_format") && text.contains("yesterday"),
        "{text}"
    );
}

#[test]
fn saving_keeps_comments_and_what_was_not_changed() {
    let f = with(Some(
        "# mine\ninitial_commits = 1_000 # a lot\ntheme = \"sepia\"\nunknown = 1\n",
    ));
    let (mut s, _) = f.file.load();
    s.date_type = DateType::Commit;
    f.file.save(&s).unwrap();
    let text = f.text();
    assert!(
        text.starts_with("# mine\ninitial_commits = 1_000 # a lot\n"),
        "{text}"
    );
    assert!(text.contains("unknown = 1"), "{text}");
    assert!(
        text.contains("theme = \"sepia\""),
        "nobody changed it: {text}"
    );
    assert!(text.contains("date_type = \"commit\""), "{text}");
    s.initial_commits = 10;
    s.theme = ThemeChoice::Dark;
    f.file.save(&s).unwrap();
    assert!(f.text().contains("initial_commits = 10"), "{}", f.text());
    assert_eq!(f.file.load().0, s);
}

#[test]
fn a_file_that_is_not_toml_is_put_aside_when_saving() {
    let f = with(Some("theme = \n"));
    let (s, warnings) = f.file.load();
    assert_eq!((s, warnings.len()), (Settings::default(), 1));
    assert_eq!(f.text(), "theme = \n", "reading leaves it alone");
    f.file.save(&changed()).unwrap();
    assert_eq!(f.file.load(), (changed(), vec![]));
    let bad = f.file.path().with_extension("toml.bad");
    assert_eq!(std::fs::read_to_string(bad).unwrap(), "theme = \n");
}

#[test]
fn without_integrations_there_is_no_global_issue_linking() {
    let f = with(Some("theme = \"dark\"\n"));
    let (s, warnings) = f.file.load();
    assert!(warnings.is_empty());
    assert_eq!(s.integrations, IntegrationSettings::default());
    assert_eq!(s.integrations.issue_linking, None);
}

#[test]
fn an_invalid_global_issue_linking_is_left_out_with_a_warning() {
    let cases = [
        "[integrations.issues]\nregex = '#\\d+'\nurl = 'https://x.org/$1'\n",
        "[integrations.issues]\nregex = '#(\\d+)'\n",
        "[integrations.issues]\nregex = '#(\\d+)'\nurl = 'C:/x/evil.exe?$1'\n",
        "[integrations]\nissues = 3\n",
    ];
    for text in cases {
        let f = with(Some(text));
        let (s, warnings) = f.file.load();
        assert_eq!(s.integrations.issue_linking, None, "{text}");
        let keys: Vec<_> = warnings.iter().map(|w| w.key.as_str()).collect();
        assert_eq!(keys, ["integrations.issues"], "{text}");
    }
    let f = with(Some("[integrations]\nfoo = 1\n"));
    let keys: Vec<_> = f.file.load().1.into_iter().map(|w| w.key).collect();
    assert_eq!(keys, ["integrations.foo"]);
    let f = with(Some("integrations = 1\n"));
    let keys: Vec<_> = f.file.load().1.into_iter().map(|w| w.key).collect();
    assert_eq!(keys, ["integrations"]);
}

#[test]
fn removing_the_global_issue_linking_removes_its_table() {
    let f = with(Some(
        "# mine\ntheme = \"dark\"\n\n[integrations.issues] # issues\nregex = '#(\\d+)'\nurl = 'https://x.org/$1'\n",
    ));
    let (mut s, warnings) = f.file.load();
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(s.integrations.issue_linking.is_some());
    s.integrations.issue_linking = None;
    f.file.save(&s).unwrap();
    let text = f.text();
    assert!(!text.contains("integrations"), "{text}");
    assert!(text.starts_with("# mine\n"), "{text}");
    assert_eq!(f.file.load().0.integrations.issue_linking, None);
}

#[test]
fn custom_providers_without_name_template_or_twice_are_left_out_with_a_warning() {
    let f = with(Some(
        r#"[[integrations.providers]]
name = "Corp"
template = "https://c/$4"

[[integrations.providers]]
template = "https://x/$4"

[[integrations.providers]]
name = "Corp"
template = "https://d/$4"

[[integrations.providers]]
name = "Empty"
template = " "

[[integrations.providers]]
name = "  "
template = "https://y/$4"
"#,
    ));
    let (s, warnings) = f.file.load();
    assert_eq!(
        s.integrations.providers,
        [CustomProvider {
            name: "Corp".to_string(),
            template: "https://c/$4".to_string(),
        }]
    );
    let keys: Vec<_> = warnings.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(keys, ["integrations.providers"; 4]);
    let f = with(Some("[integrations]\nproviders = 3\n"));
    let keys: Vec<_> = f.file.load().1.into_iter().map(|w| w.key).collect();
    assert_eq!(keys, ["integrations.providers"]);
}

#[test]
fn the_custom_providers_are_saved_only_when_they_change_and_go_when_empty() {
    let f = with(Some(
        "# mine\ntheme = \"dark\"\n\n[[integrations.providers]] # first\nname = \"Corp\"\ntemplate = \"https://c/$4\"\n",
    ));
    let (mut s, _) = f.file.load();
    f.file.save(&s).unwrap();
    assert!(f.text().contains("# first"), "unchanged, untouched");
    s.integrations.providers.push(CustomProvider {
        name: "B".to_string(),
        template: "https://b/$4".to_string(),
    });
    f.file.save(&s).unwrap();
    assert_eq!(f.file.load().0.integrations.providers.len(), 2);
    s.integrations.providers.clear();
    f.file.save(&s).unwrap();
    let text = f.text();
    assert!(!text.contains("integrations"), "{text}");
    assert!(text.starts_with("# mine"), "{text}");
}

/// PRD 05, story 11: whoever comes from the 0.5 gets the check.
#[test]
fn a_file_of_the_0_5_looks_for_updates_until_told_not_to() {
    let f = with(Some("theme = \"dark\"\nlanguage = \"es\"\n"));
    let (mut s, warnings) = f.file.load();
    assert!(s.check_for_updates);
    assert!(warnings.is_empty(), "{warnings:?}");
    s.check_for_updates = false;
    f.file.save(&s).unwrap();
    assert!(f.text().contains("check_for_updates = false"));
    assert_eq!(f.file.load().0, s);
}
