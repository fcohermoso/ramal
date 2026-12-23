//! The preferences (PRD stories 49 and 52): `settings.toml`, next to
//! `state.json` (#14). It can be edited by hand: an invalid value uses the
//! default and leaves a [`Warning`], and saving only touches the values
//! that change.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, Value};

use crate::integrations::{CustomProvider, IssueLinking};

/// neo-git-graph's default `graph.colours` (story 20).
pub const DEFAULT_COLOURS: [u32; 12] = [
    0x0085d9, 0xd9008f, 0x00d90a, 0xd98500, 0xa300d9, 0xff0000, 0x00d9cc, 0xe138e8, 0x85d900,
    0xdc5b23, 0x6f24d6, 0xffcc00,
];

/// Folders are not searched deeper than this, whatever the file says.
pub const MAX_SEARCH_DEPTH: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub date_format: DateFormat,
    pub date_type: DateType,
    pub graph_style: GraphStyle,
    /// `0xrrggbb`; never empty.
    pub graph_colours: Vec<u32>,
    /// Commits of the first page, at least 1.
    pub initial_commits: usize,
    /// Commits of each following page, at least 1.
    pub more_commits: usize,
    /// Scroll an opened detail to the middle (story 28).
    pub centre_detail: bool,
    /// Show the uncommitted changes row (story 24).
    pub show_uncommitted: bool,
    /// Open each repo with only its current branch (story 23).
    pub only_current_branch: bool,
    /// How deep a folder that is not a repo is searched (story 6).
    pub search_depth: usize,
    /// Columns of the repos that have not chosen theirs (story 15).
    pub columns: VisibleColumns,
    pub theme: ThemeChoice,
    /// Applied when Ramal starts (story 51).
    pub language: LanguageChoice,
    /// Look for a newer version when Ramal starts (PRD 05, story 11). The
    /// copy of the Store keeps it, but never looks.
    pub check_for_updates: bool,
    /// How commit messages and their signatures show (PRD 02, stories 43-47).
    pub messages: MessageSettings,
    /// How the graph and the detail show (PRD 02, stories 27-32).
    pub presentation: Presentation,
    /// Preferences › Integrations (PRD 04, stories 18 and 24).
    pub integrations: IntegrationSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            date_format: DateFormat::default(),
            date_type: DateType::default(),
            graph_style: GraphStyle::default(),
            graph_colours: DEFAULT_COLOURS.to_vec(),
            initial_commits: 300,
            more_commits: 100,
            centre_detail: true,
            show_uncommitted: true,
            only_current_branch: false,
            search_depth: crate::SEARCH_DEPTH,
            columns: VisibleColumns::default(),
            theme: ThemeChoice::default(),
            language: LanguageChoice::default(),
            check_for_updates: true,
            messages: MessageSettings::default(),
            presentation: Presentation::default(),
            integrations: IntegrationSettings::default(),
        }
    }
}

/// A setting with a fixed list of values, by their name in the file.
pub trait Choice: Copy + PartialEq + Sized + 'static {
    const ALL: &'static [(Self, &'static str)];

    fn name(self) -> &'static str {
        let found = Self::ALL.iter().find(|(v, _)| *v == self);
        found.expect("every value has a name").1
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == name).map(|(v, _)| *v)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateFormat {
    #[default]
    DateTime,
    Date,
    IsoDateTime,
    IsoDate,
    Relative,
}

impl Choice for DateFormat {
    const ALL: &'static [(Self, &'static str)] = &[
        (Self::DateTime, "date-time"),
        (Self::Date, "date"),
        (Self::IsoDateTime, "iso-date-time"),
        (Self::IsoDate, "iso-date"),
        (Self::Relative, "relative"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateType {
    #[default]
    Author,
    Commit,
}

impl Choice for DateType {
    const ALL: &'static [(Self, &'static str)] =
        &[(Self::Author, "author"), (Self::Commit, "commit")];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GraphStyle {
    #[default]
    Rounded,
    Angular,
}

impl Choice for GraphStyle {
    const ALL: &'static [(Self, &'static str)] =
        &[(Self::Rounded, "rounded"), (Self::Angular, "angular")];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

impl Choice for ThemeChoice {
    const ALL: &'static [(Self, &'static str)] = &[
        (Self::System, "system"),
        (Self::Light, "light"),
        (Self::Dark, "dark"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LanguageChoice {
    #[default]
    System,
    English,
    Spanish,
}

impl Choice for LanguageChoice {
    const ALL: &'static [(Self, &'static str)] = &[
        (Self::System, "system"),
        (Self::English, "en"),
        (Self::Spanish, "es"),
    ];
}

/// The columns that can be hidden (story 15).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VisibleColumns {
    pub date: bool,
    pub author: bool,
    pub commit: bool,
}

impl Default for VisibleColumns {
    fn default() -> Self {
        Self {
            date: true,
            author: true,
            commit: true,
        }
    }
}

/// How commit messages show (PRD 02, stories 43-47), all on by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MessageSettings {
    /// The "Firma" row of the detail (stories 43 and 44).
    pub signature: bool,
    /// gitmoji shortcodes as their emoji (story 46).
    pub shortcodes: bool,
    /// The inline Markdown marks (story 47).
    pub markdown: bool,
}

impl Default for MessageSettings {
    fn default() -> Self {
        Self {
            signature: true,
            shortcodes: true,
            markdown: true,
        }
    }
}

/// Where the detail of the selected row shows (PRD 02, story 31).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DetailPosition {
    /// Under its row, in the list.
    #[default]
    Inline,
    /// In a panel under the graph, following the selection.
    Bottom,
}

impl Choice for DetailPosition {
    const ALL: &'static [(Self, &'static str)] =
        &[(Self::Inline, "inline"), (Self::Bottom, "bottom")];
}

/// How the changed files of a detail show (PRD 02, story 32).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileView {
    /// By folder, with chains of only children compacted.
    #[default]
    Tree,
    /// By full path.
    List,
}

impl Choice for FileView {
    const ALL: &'static [(Self, &'static str)] = &[(Self::Tree, "tree"), (Self::List, "list")];
}

/// How the graph and the detail show, for every repo (PRD 02, stories
/// 27-32). Changing it only repaints.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Presentation {
    /// Merges at half opacity (story 28).
    pub dim_merges: bool,
    /// What HEAD cannot reach at half opacity (story 28).
    pub dim_not_head: bool,
    /// A local branch and its upstream on one commit share a label (story 30).
    pub combine_labels: bool,
    pub detail: DetailPosition,
    pub files: FileView,
}

impl Default for Presentation {
    fn default() -> Self {
        Self {
            dim_merges: false,
            dim_not_head: false,
            combine_labels: true,
            detail: DetailPosition::default(),
            files: FileView::default(),
        }
    }
}

/// `#rrggbb`.
pub fn format_colour(c: u32) -> String {
    format!("#{c:06x}")
}

pub fn parse_colour(s: &str) -> Option<u32> {
    let hex = s.trim().strip_prefix('#')?;
    let valid = hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit());
    valid.then(|| u32::from_str_radix(hex, 16).ok())?
}

/// Something in the file that was not used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// `date_format`, `columns.date`; empty when the whole file is wrong.
    pub key: String,
    pub problem: Problem,
}

/// Why. The UI says it in its language; `Display`, in English.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The value, as written; the default is used.
    NotValid(String),
    /// Ramal has no such setting.
    Unknown,
    /// It must be a table.
    NotATable,
    /// The whole file; all the defaults are used.
    Unreadable { path: PathBuf, why: String },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotValid(value) => write!(f, "{value} is not valid; the default is used"),
            Self::Unknown => f.write_str("unknown setting"),
            Self::NotATable => f.write_str("must be a table; the defaults are used"),
            Self::Unreadable { path, why } => write!(
                f,
                "{} cannot be read, so the defaults are used. {why}",
                path.display()
            ),
        }
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.key.is_empty() {
            self.problem.fmt(f)
        } else {
            write!(f, "{}: {}", self.key, self.problem)
        }
    }
}

/// One value of the file.
struct Key {
    table: Option<&'static str>,
    name: &'static str,
    get: fn(&Settings) -> Value,
    /// `None` if the value is not valid; then nothing changes.
    set: fn(&mut Settings, &Value) -> Option<()>,
}

impl Key {
    fn path(&self) -> String {
        match self.table {
            Some(t) => format!("{t}.{}", self.name),
            None => self.name.to_string(),
        }
    }

    fn find<'a>(&self, doc: &'a DocumentMut) -> Option<&'a Item> {
        match self.table {
            Some(t) => doc.get(t)?.as_table_like()?.get(self.name),
            None => doc.get(self.name),
        }
    }
}

fn choice<C: Choice>(v: &Value) -> Option<C> {
    C::from_name(v.as_str()?)
}

fn count(v: &Value, min: usize, max: usize) -> Option<usize> {
    let n = usize::try_from(v.as_integer()?).ok()?;
    (min..=max).contains(&n).then_some(n)
}

fn colours(v: &Value) -> Option<Vec<u32>> {
    let found: Vec<u32> = v
        .as_array()?
        .iter()
        .map(|c| parse_colour(c.as_str()?))
        .collect::<Option<_>>()?;
    (!found.is_empty()).then_some(found)
}

macro_rules! key {
    ($table:expr, $name:literal, $s:ident => $get:expr, $v:ident => $($field:ident).+ = $parsed:expr) => {
        Key {
            table: $table,
            name: $name,
            get: |$s| Value::from($get),
            set: |s, $v| {
                s.$($field).+ = $parsed?;
                Some(())
            },
        }
    };
}

/// In the order they are written.
const KEYS: &[Key] = &[
    key!(None, "date_format", s => s.date_format.name(), v => date_format = choice(v)),
    key!(None, "date_type", s => s.date_type.name(), v => date_type = choice(v)),
    key!(None, "graph_style", s => s.graph_style.name(), v => graph_style = choice(v)),
    key!(None, "graph_colours",
        s => s.graph_colours.iter().map(|c| format_colour(*c)).collect::<Array>(),
        v => graph_colours = colours(v)),
    key!(None, "initial_commits", s => s.initial_commits as i64,
        v => initial_commits = count(v, 1, usize::MAX)),
    key!(None, "more_commits", s => s.more_commits as i64,
        v => more_commits = count(v, 1, usize::MAX)),
    key!(None, "centre_detail", s => s.centre_detail, v => centre_detail = v.as_bool()),
    key!(None, "show_uncommitted", s => s.show_uncommitted, v => show_uncommitted = v.as_bool()),
    key!(None, "only_current_branch", s => s.only_current_branch,
        v => only_current_branch = v.as_bool()),
    key!(None, "search_depth", s => s.search_depth as i64,
        v => search_depth = count(v, 0, MAX_SEARCH_DEPTH)),
    key!(None, "theme", s => s.theme.name(), v => theme = choice(v)),
    key!(None, "language", s => s.language.name(), v => language = choice(v)),
    key!(None, "check_for_updates", s => s.check_for_updates, v => check_for_updates = v.as_bool()),
    key!(Some("columns"), "date", s => s.columns.date, v => columns.date = v.as_bool()),
    key!(Some("columns"), "author", s => s.columns.author, v => columns.author = v.as_bool()),
    key!(Some("columns"), "commit", s => s.columns.commit, v => columns.commit = v.as_bool()),
    key!(Some("messages"), "signature", s => s.messages.signature,
        v => messages.signature = v.as_bool()),
    key!(Some("messages"), "shortcodes", s => s.messages.shortcodes,
        v => messages.shortcodes = v.as_bool()),
    key!(Some("messages"), "markdown", s => s.messages.markdown,
        v => messages.markdown = v.as_bool()),
    key!(Some("presentation"), "dim_merges", s => s.presentation.dim_merges,
        v => presentation.dim_merges = v.as_bool()),
    key!(Some("presentation"), "dim_not_head", s => s.presentation.dim_not_head,
        v => presentation.dim_not_head = v.as_bool()),
    key!(Some("presentation"), "combine_labels", s => s.presentation.combine_labels,
        v => presentation.combine_labels = v.as_bool()),
    key!(Some("presentation"), "detail", s => s.presentation.detail.name(),
        v => presentation.detail = choice(v)),
    key!(Some("presentation"), "files", s => s.presentation.files.name(),
        v => presentation.files = choice(v)),
];

/// The table of the integrations, and its table of issue linking.
const INTEGRATIONS: &str = "integrations";
const ISSUES: &str = "issues";
const PROVIDERS: &str = "providers";

/// `[integrations]` (PRD 04): optional tables, not values with a default,
/// so they are read and written apart from [`KEYS`].
fn read_integrations(item: &Item, settings: &mut Settings, warnings: &mut Vec<Warning>) {
    let Some(table) = item.as_table_like() else {
        warnings.push(Warning {
            key: INTEGRATIONS.to_string(),
            problem: Problem::NotATable,
        });
        return;
    };
    for (name, item) in table.iter() {
        let key = format!("{INTEGRATIONS}.{name}");
        if name == PROVIDERS {
            read_providers(item, &key, settings, warnings);
            continue;
        }
        if name != ISSUES {
            warnings.push(Warning {
                key,
                problem: Problem::Unknown,
            });
            continue;
        }
        match issue_linking(item) {
            Some(l) => settings.integrations.issue_linking = Some(l),
            None => warnings.push(Warning {
                key,
                problem: Problem::NotValid(item.to_string().trim().to_string()),
            }),
        }
    }
}

/// `[[integrations.providers]]` (story 24): one table per provider. One
/// without a name or a template, or with the name of an earlier one, is
/// left out with a warning; the rest stay.
fn read_providers(item: &Item, key: &str, settings: &mut Settings, warnings: &mut Vec<Warning>) {
    let not_valid = |item: String| Warning {
        key: key.to_string(),
        problem: Problem::NotValid(item.trim().to_string()),
    };
    let tables: Vec<(String, Option<CustomProvider>)> = match item {
        Item::ArrayOfTables(a) => a.iter().map(|t| (t.to_string(), provider(t))).collect(),
        Item::Value(Value::Array(a)) => a
            .iter()
            .map(|v| {
                let p = v.as_inline_table().and_then(|t| provider(t));
                (v.to_string(), p)
            })
            .collect(),
        other => {
            warnings.push(not_valid(other.to_string()));
            return;
        }
    };
    for (text, p) in tables {
        match p {
            Some(p)
                if !settings
                    .integrations
                    .providers
                    .iter()
                    .any(|q| q.name == p.name) =>
            {
                settings.integrations.providers.push(p);
            }
            _ => warnings.push(not_valid(text)),
        }
    }
}

/// A provider with a name and a template, without spaces around.
fn provider(t: &dyn toml_edit::TableLike) -> Option<CustomProvider> {
    let text = |k: &str| {
        let v = t.get(k)?.as_str()?.trim();
        (!v.is_empty()).then(|| v.to_string())
    };
    Some(CustomProvider {
        name: text("name")?,
        template: text("template")?,
    })
}

/// The custom providers the document has now, as they are read.
fn providers_in(doc: &DocumentMut) -> Vec<CustomProvider> {
    let mut s = Settings::default();
    if let Some(item) = doc
        .get(INTEGRATIONS)
        .and_then(Item::as_table_like)
        .and_then(|t| t.get(PROVIDERS))
    {
        read_providers(item, "", &mut s, &mut Vec::new());
    }
    s.integrations.providers
}

/// Writes `[[integrations.providers]]` if they changed, or takes them away;
/// an `[integrations]` left empty goes too.
fn save_providers(doc: &mut DocumentMut, settings: &Settings) {
    let wanted = &settings.integrations.providers;
    if providers_in(doc) == *wanted {
        return;
    }
    if wanted.is_empty() {
        if let Some(table) = doc.get_mut(INTEGRATIONS).and_then(Item::as_table_like_mut) {
            table.remove(PROVIDERS);
            if table.is_empty() {
                doc.remove(INTEGRATIONS);
            }
        }
        return;
    }
    let item = doc.entry(INTEGRATIONS).or_insert_with(|| {
        let mut t = Table::new();
        t.set_implicit(true);
        Item::Table(t)
    });
    if item.as_table_like().is_none() {
        let mut t = Table::new();
        t.set_implicit(true);
        *item = Item::Table(t);
    }
    let table = item.as_table_like_mut().expect("just made a table");
    let mut array = ArrayOfTables::new();
    for p in wanted {
        let mut t = Table::new();
        t.insert("name", Item::Value(Value::from(p.name.as_str())));
        t.insert("template", Item::Value(Value::from(p.template.as_str())));
        array.push(t);
    }
    table.insert(PROVIDERS, Item::ArrayOfTables(array));
}

/// A valid issue linking: a table with `regex` and `url` that compile.
fn issue_linking(item: &Item) -> Option<IssueLinking> {
    let t = item.as_table_like()?;
    let text = |k: &str| t.get(k)?.as_str().map(str::to_string);
    let linking = IssueLinking {
        regex: text("regex")?,
        url: text("url")?,
    };
    linking.compile().ok()?;
    Some(linking)
}

/// Writes `[integrations.issues]` if it changed, or takes it away; an
/// `[integrations]` left empty goes too.
fn save_integrations(doc: &mut DocumentMut, settings: &Settings) {
    let now = doc
        .get(INTEGRATIONS)
        .and_then(Item::as_table_like)
        .and_then(|t| t.get(ISSUES))
        .and_then(issue_linking);
    let wanted = &settings.integrations.issue_linking;
    if now == *wanted {
        return;
    }
    match wanted {
        Some(l) => {
            let item = doc.entry(INTEGRATIONS).or_insert_with(|| {
                let mut t = Table::new();
                t.set_implicit(true);
                Item::Table(t)
            });
            if item.as_table_like().is_none() {
                let mut t = Table::new();
                t.set_implicit(true);
                *item = Item::Table(t);
            }
            let table = item.as_table_like_mut().expect("just made a table");
            let issues = table
                .entry(ISSUES)
                .or_insert_with(|| Item::Table(Table::new()));
            if issues.as_table_like().is_none() {
                *issues = Item::Table(Table::new());
            }
            let issues = issues.as_table_like_mut().expect("just made a table");
            for (k, v) in [("regex", &l.regex), ("url", &l.url)] {
                match issues.get_mut(k).and_then(Item::as_value_mut) {
                    Some(old) => {
                        let decor = old.decor().clone();
                        *old = Value::from(v.as_str());
                        *old.decor_mut() = decor;
                    }
                    None => {
                        issues.insert(k, Item::Value(Value::from(v.as_str())));
                    }
                }
            }
        }
        None => {
            let Some(table) = doc.get_mut(INTEGRATIONS).and_then(Item::as_table_like_mut) else {
                return;
            };
            table.remove(ISSUES);
            if table.is_empty() {
                doc.remove(INTEGRATIONS);
            }
        }
    }
}

fn read(doc: &DocumentMut) -> (Settings, Vec<Warning>) {
    let mut settings = Settings::default();
    let mut warnings = Vec::new();
    for key in KEYS {
        let Some(item) = key.find(doc) else { continue };
        let set = item.as_value().and_then(|v| (key.set)(&mut settings, v));
        if set.is_none() {
            warnings.push(Warning {
                key: key.path(),
                problem: Problem::NotValid(item.to_string().trim().to_string()),
            });
        }
    }
    let unknown = |key: String| Warning {
        key,
        problem: Problem::Unknown,
    };
    for (name, item) in doc.iter() {
        if name == INTEGRATIONS {
            read_integrations(item, &mut settings, &mut warnings);
            continue;
        }
        if KEYS.iter().any(|k| k.table.is_none() && k.name == name) {
            continue;
        }
        if !KEYS.iter().any(|k| k.table == Some(name)) {
            warnings.push(unknown(name.to_string()));
            continue;
        }
        match item.as_table_like() {
            Some(t) => warnings.extend(
                t.iter()
                    .filter(|(n, _)| !KEYS.iter().any(|k| k.table == Some(name) && k.name == *n))
                    .map(|(n, _)| unknown(format!("{name}.{n}"))),
            ),
            None => warnings.push(Warning {
                key: name.to_string(),
                problem: Problem::NotATable,
            }),
        }
    }
    (settings, warnings)
}

/// Where the preferences live and how they are read and written.
#[derive(Clone, Debug)]
pub struct SettingsFile {
    path: PathBuf,
}

impl SettingsFile {
    pub fn at(path: PathBuf) -> Self {
        Self { path }
    }

    /// `settings.toml` in the folder of this copy of Ramal.
    pub fn default_location() -> Option<Self> {
        Some(Self::at(
            crate::paths::config_dir()?.join(crate::paths::SETTINGS_FILE),
        ))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The settings and what is wrong in the file. Writes nothing.
    pub fn load(&self) -> (Settings, Vec<Warning>) {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Default::default(),
            Err(e) => return (Settings::default(), vec![self.unreadable(&e.to_string())]),
        };
        match text.parse::<DocumentMut>() {
            Ok(doc) => read(&doc),
            Err(e) => (Settings::default(), vec![self.unreadable(&e.to_string())]),
        }
    }

    fn unreadable(&self, why: &str) -> Warning {
        Warning {
            key: String::new(),
            problem: Problem::Unreadable {
                path: self.path.clone(),
                why: why.trim().to_string(),
            },
        }
    }

    /// Writes the values that differ from what the file means now, and
    /// those it lacks; the rest of the file stays as it is. A file that is
    /// not TOML is moved to `settings.toml.bad` rather than lost.
    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        let mut doc = match std::fs::read_to_string(&self.path) {
            Ok(text) => match text.parse::<DocumentMut>() {
                Ok(doc) => doc,
                Err(_) => {
                    std::fs::rename(&self.path, self.path.with_extension("toml.bad"))?;
                    DocumentMut::new()
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => DocumentMut::new(),
            Err(e) => return Err(e),
        };
        let (now, _) = read(&doc);
        for key in KEYS {
            let new = (key.get)(settings);
            let same = (key.get)(&now).to_string() == new.to_string();
            if same && key.find(&doc).is_some() {
                continue;
            }
            let table = match key.table {
                None => doc.as_table_mut() as &mut dyn toml_edit::TableLike,
                Some(t) => {
                    let item = doc.entry(t).or_insert_with(|| Item::Table(Table::new()));
                    if item.as_table_like().is_none() {
                        *item = Item::Table(Table::new());
                    }
                    item.as_table_like_mut().expect("just made a table")
                }
            };
            match table.get_mut(key.name).and_then(Item::as_value_mut) {
                // Keeps the comment at the end of the line.
                Some(old) => {
                    let decor = old.decor().clone();
                    *old = new;
                    *old.decor_mut() = decor;
                }
                None => {
                    table.insert(key.name, Item::Value(new));
                }
            }
        }
        save_integrations(&mut doc, settings);
        save_providers(&mut doc, settings);
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.path.with_extension("toml.tmp");
        std::fs::write(&tmp, doc.to_string())?;
        std::fs::rename(&tmp, &self.path)
    }
}

/// Preferences › Integrations (PRD 04): what applies to every repo that
/// has nothing of its own nor in its shared configuration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IntegrationSettings {
    /// The global issue linking (story 18); always valid.
    pub issue_linking: Option<IssueLinking>,
    /// The pull request providers of the user's own (story 24), each with
    /// a name of its own and a template.
    pub providers: Vec<CustomProvider>,
}
