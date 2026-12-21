//! The shared configuration (PRD 04, stories 27-32): `.ramal.toml`, read
//! as a layer and written by "Export Repository Configuration", and the
//! `.vscode/vscode-git-graph.json` of the original Git Graph, read only
//! when there is no `.ramal.toml`. What does not hold is left out alone,
//! with a warning; the rest still applies.

use std::path::Path;

use ramal_core::integrations::{IssueLinking, Provider, PullRequestConfig, SharedFile};
use ramal_core::shared_config::{
    Field, GIT_GRAPH_JSON, MAX_SIZE, Problem, RAMAL_TOML, SharedConfig, Warning, export,
};

fn repo() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn text(root: &Path) -> String {
    std::fs::read_to_string(root.join(RAMAL_TOML)).unwrap()
}

fn linking(regex: &str, url: &str) -> IssueLinking {
    IssueLinking {
        regex: regex.to_string(),
        url: url.to_string(),
    }
}

fn github() -> PullRequestConfig {
    PullRequestConfig {
        provider: Provider::GitHub,
        source_remote: "origin".to_string(),
        dest_remote: Some("upstream".to_string()),
        host: "https://github.com".to_string(),
        source_owner: "me".to_string(),
        source_repo: "fork".to_string(),
        dest_owner: "them".to_string(),
        dest_repo: "repo".to_string(),
        dest_project_id: String::new(),
        dest_branch: "main".to_string(),
    }
}

fn warning(key: &str, field: Option<Field>, problem: Problem) -> Warning {
    Warning {
        key: key.to_string(),
        field,
        problem,
    }
}

const FULL_TOML: &str = r#"# What the team shares.
[issues]
regex = '#(\d+)'  # GitHub issues
url = "https://github.com/them/repo/issues/$1"

[pull_requests]
provider = "github"
host = "https://github.com"
source_remote = "origin"
source_owner = "me"
source_repo = "fork"
dest_remote = "upstream"
dest_owner = "them"
dest_repo = "repo"
dest_branch = "main"
"#;

// Reading `.ramal.toml` (stories 27 and 30).

#[test]
fn without_any_shared_file_there_is_no_layer() {
    let dir = repo();
    assert_eq!(SharedConfig::read(dir.path()), None);
}

#[test]
fn ramal_toml_with_comments_gives_both_integrations() {
    let dir = repo();
    write(dir.path(), RAMAL_TOML, FULL_TOML);
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.file, SharedFile::RamalToml);
    assert_eq!(
        config.issue_linking,
        Some(linking(r"#(\d+)", "https://github.com/them/repo/issues/$1"))
    );
    assert_eq!(config.pull_requests, Some(github()));
    assert_eq!(config.warnings, vec![]);
    assert_eq!(
        config.issue_linking().map(|(f, _)| f),
        Some(SharedFile::RamalToml)
    );
    assert_eq!(
        config.pull_requests().map(|(f, _)| f),
        Some(SharedFile::RamalToml)
    );
}

#[test]
fn ramal_toml_reads_a_gitlab_project_id_a_custom_provider_and_no_dest_remote() {
    let dir = repo();
    write(
        dir.path(),
        RAMAL_TOML,
        r#"
[pull_requests]
provider = "custom"
custom_name = "Corp"
template = "$1/$2/$3/new?from=$4&to=$8"
host = "https://git.corp.example"
source_remote = "origin"
source_owner = "team/sub"
source_repo = "app"
dest_owner = "team/sub"
dest_repo = "app"
dest_project_id = "42"
dest_branch = "develop"
"#,
    );
    let config = SharedConfig::read(dir.path()).unwrap();
    let pr = config.pull_requests.unwrap();
    assert_eq!(
        pr.provider,
        Provider::Custom {
            name: "Corp".to_string(),
            template: "$1/$2/$3/new?from=$4&to=$8".to_string(),
        }
    );
    assert_eq!(pr.dest_remote, None);
    assert_eq!(pr.dest_project_id, "42");
    assert_eq!(pr.source_owner, "team/sub");
    assert_eq!(config.issue_linking, None);
    assert_eq!(config.warnings, vec![]);
}

#[test]
fn an_invalid_block_of_ramal_toml_is_left_out_alone() {
    let dir = repo();
    let text = FULL_TOML.replace(r"'#(\d+)'", "'#\\d+'");
    write(dir.path(), RAMAL_TOML, &text);
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.issue_linking, None);
    assert_eq!(config.pull_requests, Some(github()));
    assert_eq!(
        config.warnings,
        vec![warning(
            "issues",
            Some(Field::IssueLinking),
            Problem::NotValid
        )]
    );
    assert_eq!(config.warnings_of(Field::IssueLinking).count(), 1);
    assert_eq!(config.warnings_of(Field::PullRequests).count(), 0);
}

#[test]
fn the_url_and_the_host_of_ramal_toml_must_be_http() {
    // The file comes with the repo: no `file:` URL nor an executable.
    let dir = repo();
    let text = FULL_TOML
        .replace("https://github.com/them/repo/issues/$1", "C:/x/evil.exe?$1")
        .replace("host = \"https://github.com\"", "host = \"file:///C:/x\"");
    write(dir.path(), RAMAL_TOML, &text);
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.issue_linking, None);
    assert_eq!(config.pull_requests, None);
    let keys: Vec<&str> = config.warnings.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(keys, ["issues", "pull_requests"]);
}

#[test]
fn a_pull_request_block_that_lacks_a_field_or_has_a_bad_one_is_left_out() {
    for (from, to) in [
        ("dest_branch = \"main\"\n", ""),
        ("provider = \"github\"", "provider = \"azure\""),
        ("provider = \"github\"", "provider = \"custom\""),
        ("source_owner = \"me\"", "source_owner = \"\""),
        ("dest_remote = \"upstream\"", "dest_remote = 3"),
        (
            "dest_branch = \"main\"",
            "dest_branch = \"main\"\ndest_project_id = \"4a\"",
        ),
    ] {
        let dir = repo();
        write(dir.path(), RAMAL_TOML, &FULL_TOML.replace(from, to));
        let config = SharedConfig::read(dir.path()).unwrap();
        assert_eq!(config.pull_requests, None, "{to}");
        assert!(config.issue_linking.is_some(), "{to}");
        assert_eq!(
            config.warnings,
            vec![warning(
                "pull_requests",
                Some(Field::PullRequests),
                Problem::NotValid
            )],
            "{to}"
        );
    }
}

#[test]
fn unknown_keys_of_ramal_toml_are_ignored_with_a_warning() {
    let dir = repo();
    let text = format!("name = \"app\"\n{FULL_TOML}\n[view]\ntags = false\n")
        .replace("[issues]\n", "[issues]\ncolour = \"red\"\n");
    write(dir.path(), RAMAL_TOML, &text);
    let config = SharedConfig::read(dir.path()).unwrap();
    assert!(config.issue_linking.is_some());
    assert_eq!(config.pull_requests, Some(github()));
    assert_eq!(
        config.warnings,
        vec![
            warning("name", None, Problem::Unknown),
            warning("issues.colour", Some(Field::IssueLinking), Problem::Unknown),
            warning("view", None, Problem::Unknown),
        ]
    );
}

#[test]
fn a_ramal_toml_that_is_not_toml_is_ignored_with_a_warning() {
    let dir = repo();
    write(dir.path(), RAMAL_TOML, "[issues\nregex = ");
    // Its presence still hides vscode-git-graph.json.
    write(dir.path(), GIT_GRAPH_JSON, GIT_GRAPH_FULL);
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.file, SharedFile::RamalToml);
    assert_eq!(config.issue_linking, None);
    assert_eq!(config.pull_requests, None);
    assert_eq!(config.warnings.len(), 1);
    assert!(matches!(config.warnings[0].problem, Problem::Unreadable(_)));
    assert_eq!(config.warnings[0].field, None);
}

#[test]
fn a_shared_file_too_large_is_not_read() {
    let dir = repo();
    let big = format!("# {}\n{FULL_TOML}", "x".repeat(MAX_SIZE as usize));
    write(dir.path(), RAMAL_TOML, &big);
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.issue_linking, None);
    assert!(matches!(config.warnings[0].problem, Problem::Unreadable(_)));
}

#[test]
fn ramal_toml_wins_over_vscode_git_graph_json_even_without_an_integration() {
    let dir = repo();
    write(dir.path(), RAMAL_TOML, "# Nothing yet.\n");
    write(dir.path(), GIT_GRAPH_JSON, GIT_GRAPH_FULL);
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.file, SharedFile::RamalToml);
    assert_eq!(config.issue_linking, None);
    assert_eq!(config.pull_requests, None);
}

// `.vscode/vscode-git-graph.json` (story 29).

/// Every field of the schema of the original (`ExternalRepoConfig.File`).
const GIT_GRAPH_FULL: &str = r##"{
    "commitOrdering": "topo",
    "fileViewType": "list",
    "hideRemotes": ["fork"],
    "includeCommitsMentionedByReflogs": false,
    "issueLinkingConfig": {
        "issue": "#(\\d+)",
        "url": "https://github.com/them/repo/issues/$1"
    },
    "name": "App",
    "onlyFollowFirstParent": true,
    "onRepoLoadShowCheckedOutBranch": true,
    "onRepoLoadShowSpecificBranches": ["main"],
    "pullRequestConfig": {
        "provider": "github",
        "custom": null,
        "hostRootUrl": "https://github.com",
        "sourceRemote": "origin",
        "sourceOwner": "me",
        "sourceRepo": "fork",
        "destRemote": "upstream",
        "destOwner": "them",
        "destRepo": "repo",
        "destProjectId": "",
        "destBranch": "main"
    },
    "showRemoteBranches": true,
    "showStashes": false,
    "showTags": true,
    "exportedAt": 1608000000000
}"##;

#[test]
fn vscode_git_graph_json_gives_only_the_two_integrations() {
    let dir = repo();
    write(dir.path(), GIT_GRAPH_JSON, GIT_GRAPH_FULL);
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.file, SharedFile::GitGraphJson);
    assert_eq!(
        config.issue_linking,
        Some(linking(r"#(\d+)", "https://github.com/them/repo/issues/$1"))
    );
    assert_eq!(config.pull_requests, Some(github()));
    assert_eq!(config.warnings, vec![]);
}

#[test]
fn vscode_git_graph_json_reads_a_custom_provider_and_a_null_dest_remote() {
    let dir = repo();
    write(
        dir.path(),
        GIT_GRAPH_JSON,
        r#"{
            "pullRequestConfig": {
                "provider": "custom",
                "custom": { "name": "Corp", "templateUrl": "$1/$2/$3/new/$4" },
                "hostRootUrl": "https://git.corp.example",
                "sourceRemote": "origin",
                "sourceOwner": "team",
                "sourceRepo": "app",
                "destRemote": null,
                "destOwner": "team",
                "destRepo": "app",
                "destProjectId": "",
                "destBranch": "main"
            }
        }"#,
    );
    let pr = SharedConfig::read(dir.path())
        .unwrap()
        .pull_requests
        .unwrap();
    assert_eq!(
        pr.provider,
        Provider::Custom {
            name: "Corp".to_string(),
            template: "$1/$2/$3/new/$4".to_string(),
        }
    );
    assert_eq!(pr.dest_remote, None);
}

#[test]
fn an_invalid_field_of_vscode_git_graph_json_is_left_out_alone() {
    let dir = repo();
    let text = GIT_GRAPH_FULL.replace("\"provider\": \"github\"", "\"provider\": 7");
    write(dir.path(), GIT_GRAPH_JSON, &text);
    let config = SharedConfig::read(dir.path()).unwrap();
    assert!(config.issue_linking.is_some());
    assert_eq!(config.pull_requests, None);
    assert_eq!(
        config.warnings,
        vec![warning(
            "pullRequestConfig",
            Some(Field::PullRequests),
            Problem::NotValid
        )]
    );

    let text = GIT_GRAPH_FULL.replace("#(\\\\d+)", "#\\\\d+");
    write(dir.path(), GIT_GRAPH_JSON, &text);
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.issue_linking, None);
    assert_eq!(config.pull_requests, Some(github()));
    assert_eq!(
        config.warnings,
        vec![warning(
            "issueLinkingConfig",
            Some(Field::IssueLinking),
            Problem::NotValid
        )]
    );
}

#[test]
fn a_broken_vscode_git_graph_json_is_ignored_with_a_warning() {
    let dir = repo();
    write(dir.path(), GIT_GRAPH_JSON, "{ \"issueLinkingConfig\": ");
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.file, SharedFile::GitGraphJson);
    assert_eq!(config.issue_linking, None);
    assert!(matches!(config.warnings[0].problem, Problem::Unreadable(_)));

    write(dir.path(), GIT_GRAPH_JSON, "[1, 2]");
    let config = SharedConfig::read(dir.path()).unwrap();
    assert!(matches!(config.warnings[0].problem, Problem::Unreadable(_)));
}

// Exporting (story 31).

#[test]
fn exporting_without_a_file_writes_both_integrations() {
    let dir = repo();
    let l = linking(r"#(\d+)", "https://github.com/them/repo/issues/$1");
    assert!(export(dir.path(), Some(&l), Some(&github())).unwrap());
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.issue_linking, Some(l));
    assert_eq!(config.pull_requests, Some(github()));
    assert_eq!(config.warnings, vec![]);
    // The regex as a literal string, as settings.toml does.
    assert!(
        text(dir.path()).contains(r"regex = '#(\d+)'"),
        "{}",
        text(dir.path())
    );
    // Nothing of vscode-git-graph.json is ever written.
    assert!(!dir.path().join(GIT_GRAPH_JSON).exists());
}

#[test]
fn exporting_keeps_the_comments_and_what_it_does_not_touch() {
    let dir = repo();
    let original = format!("{FULL_TOML}\n# The end.\n").replace(
        "[pull_requests]\n",
        "[pull_requests]\nreviewers = [\"ana\"]  # not Ramal's\n",
    );
    write(dir.path(), RAMAL_TOML, &original);
    let l = linking(r"([A-Z]+-\d+)", "https://jira.example/browse/$1");
    let mut pr = github();
    pr.provider = Provider::GitLab;
    pr.dest_project_id = "7".to_string();
    assert!(export(dir.path(), Some(&l), Some(&pr)).unwrap());
    let after = text(dir.path());
    for kept in [
        "# What the team shares.",
        "# GitHub issues",
        "reviewers = [\"ana\"]  # not Ramal's",
        "# The end.",
    ] {
        assert!(after.contains(kept), "{kept} in {after}");
    }
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.issue_linking, Some(l));
    assert_eq!(config.pull_requests, Some(pr));
}

#[test]
fn exporting_what_the_file_already_says_writes_nothing() {
    let dir = repo();
    write(dir.path(), RAMAL_TOML, FULL_TOML);
    let l = linking(r"#(\d+)", "https://github.com/them/repo/issues/$1");
    assert!(!export(dir.path(), Some(&l), Some(&github())).unwrap());
    assert_eq!(text(dir.path()), FULL_TOML);
}

#[test]
fn exporting_one_integration_leaves_the_other_section_as_it_is() {
    let dir = repo();
    write(dir.path(), RAMAL_TOML, FULL_TOML);
    let mut pr = github();
    pr.dest_remote = None;
    pr.provider = Provider::Custom {
        name: "Corp".to_string(),
        template: "$1/$5/$6/new/$4".to_string(),
    };
    assert!(export(dir.path(), None, Some(&pr)).unwrap());
    let after = text(dir.path());
    assert!(
        after.contains(r"regex = '#(\d+)'  # GitHub issues"),
        "{after}"
    );
    assert!(!after.contains("dest_remote"), "{after}");
    let config = SharedConfig::read(dir.path()).unwrap();
    assert_eq!(config.pull_requests, Some(pr));

    // And back to a known provider: the custom keys go.
    assert!(export(dir.path(), None, Some(&github())).unwrap());
    let after = text(dir.path());
    assert!(!after.contains("custom_name"), "{after}");
    assert!(!after.contains("template"), "{after}");
    assert_eq!(
        SharedConfig::read(dir.path()).unwrap().pull_requests,
        Some(github())
    );
}

#[test]
fn exporting_over_a_ramal_toml_that_is_not_toml_fails_and_keeps_it() {
    let dir = repo();
    write(dir.path(), RAMAL_TOML, "[issues\n");
    let l = linking(r"#(\d+)", "https://h.org/$1");
    assert!(export(dir.path(), Some(&l), None).is_err());
    assert_eq!(text(dir.path()), "[issues\n");
}
