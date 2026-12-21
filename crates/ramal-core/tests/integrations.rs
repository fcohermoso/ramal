//! The integrations that only build URLs (PRD 04, ADR 0008): issue
//! linking, its proposal, the remote URLs it reads, what may be opened and
//! the layers, as tables.

use ramal_core::integrations::{
    IssueError, IssueLinking, Layers, Proposal, Provider, PullRequestConfig, RemoteUrl, STEP_LIMIT,
    SharedFile, Source, UrlError, default_branch, encode, openable, propose, pull_request_url,
};

fn linking(regex: &str, url: &str) -> IssueLinking {
    IssueLinking {
        regex: regex.to_string(),
        url: url.to_string(),
    }
}

/// `text -> url` of each link.
fn links(regex: &str, url: &str, text: &str) -> Vec<(String, String)> {
    let linker = linking(regex, url).compile().unwrap();
    linker
        .links(text)
        .into_iter()
        .map(|l| {
            assert_eq!(&text[l.range.clone()], l.text);
            (l.text, l.url)
        })
        .collect()
}

fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn each_match_is_a_link_with_its_groups_in_the_url() {
    assert_eq!(
        links(
            r"#(\d+)",
            "https://github.com/o/r/issues/$1",
            "Fix #12 and #3"
        ),
        pairs(&[
            ("#12", "https://github.com/o/r/issues/12"),
            ("#3", "https://github.com/o/r/issues/3"),
        ])
    );
    assert_eq!(
        links(
            r"([A-Z]+)-(\d+)",
            "https://jira.example.com/browse/$1-$2?from=$1",
            "ABC-3 done"
        ),
        pairs(&[("ABC-3", "https://jira.example.com/browse/ABC-3?from=ABC")])
    );
}

#[test]
fn a_lookahead_compiles_as_in_git_graph() {
    assert_eq!(
        links(r"#(\d+)(?=\s|$)", "https://x.org/$1", "#1 #2a #3"),
        pairs(&[("#1", "https://x.org/1"), ("#3", "https://x.org/3")])
    );
}

#[test]
fn what_is_substituted_is_encoded_but_slashes_stay() {
    assert_eq!(
        links(r"\[(.+?)\]", "https://x.org/i/$1", "[feat/a b#1?&]"),
        pairs(&[("[feat/a b#1?&]", "https://x.org/i/feat/a%20b%231%3F%26")])
    );
    assert_eq!(encode("a-b._~/:c"), "a-b._~/:c");
    assert_eq!(encode("ñ"), "%C3%B1");
}

#[test]
fn a_dollar_without_a_group_number_stays_literal() {
    assert_eq!(
        links(r"#(\d+)", "https://x.org/$1?a=$&b=$0", "#7"),
        pairs(&[("#7", "https://x.org/7?a=$&b=$0")])
    );
}

#[test]
fn invalid_linkings_say_why() {
    let error = |r: &str, u: &str| linking(r, u).compile().err();
    assert!(matches!(
        error("(", "https://x/$1"),
        Some(IssueError::Regex(_))
    ));
    assert_eq!(error(r"#\d+", "https://x/$1"), Some(IssueError::NoGroups));
    assert_eq!(
        error(r"#(?:\d+)", "https://x/$1"),
        Some(IssueError::NoGroups)
    );
    assert_eq!(
        error(r"\(\d+\)", "https://x/$1"),
        Some(IssueError::NoGroups)
    );
    assert_eq!(error("", "https://x/$1"), Some(IssueError::NoGroups));
    assert_eq!(
        error(r"#(\d+)", "https://x/$2"),
        Some(IssueError::MissingGroup(2))
    );
    assert_eq!(
        error(r"#(\d+)", "https://x/"),
        Some(IssueError::NoGroupInUrl)
    );
    assert_eq!(
        error(r"#(\d+)", "C:/x/evil.exe?$1"),
        Some(IssueError::NotHttp)
    );
    assert_eq!(error(r"#(\d+)", ""), Some(IssueError::NotHttp));
    assert!(error(r"#(\d+)", "HTTPS://x/$1").is_none());
    assert!(error(r"(a)(b)", "http://x/$2$1").is_none());
}

#[test]
fn which_field_each_error_belongs_to() {
    assert!(IssueError::Regex(String::new()).in_regex());
    assert!(IssueError::NoGroups.in_regex());
    assert!(!IssueError::NotHttp.in_regex());
    assert!(!IssueError::NoGroupInUrl.in_regex());
    assert!(!IssueError::MissingGroup(2).in_regex());
}

#[test]
fn a_catastrophic_regex_reaches_the_step_limit_and_gives_no_link() {
    assert_eq!(STEP_LIMIT, 1_000_000);
    // The backreference keeps the whole regex in the backtracking engine.
    let linker = linking(r"(a+)+\1b", "https://x/$1").compile().unwrap();
    let text = "a".repeat(40);
    let started = std::time::Instant::now();
    assert!(linker.links(&text).is_empty());
    assert!(started.elapsed().as_secs() < 10);
}

#[test]
fn empty_matches_give_no_link() {
    assert!(links(r"(x*)", "https://x/$1", "abc").is_empty());
}

#[test]
fn a_branch_matches_as_a_message_does() {
    let linker = linking(r"(\d+)", "https://x/$1").compile().unwrap();
    let texts: Vec<_> = linker
        .matches("feat/12-and-34")
        .into_iter()
        .map(|l| l.text)
        .collect();
    assert_eq!(texts, ["12", "34"]);
    assert!(linker.matches("main").is_empty());
}

#[test]
fn only_http_urls_are_openable() {
    let table = [
        ("https://x.org/1", true),
        ("http://x.org/1", true),
        ("HTTP://x.org/1", true),
        ("file:///C:/Windows/notepad.exe", false),
        ("javascript:alert(1)", false),
        (r"C:\Windows\notepad.exe", false),
        (r"\\server\share\x.exe", false),
        ("https:x", false),
        ("", false),
    ];
    for (url, ok) in table {
        assert_eq!(openable(url).is_some(), ok, "{url}");
    }
}

/// Host, port, owner, repo and `host_root()`.
type Parsed<'a> = (&'a str, Option<u16>, &'a str, &'a str, &'a str);

#[test]
fn remote_urls_give_host_owner_and_repo() {
    let table: [(&str, Option<Parsed>); 15] = [
        (
            "https://github.com/owner/repo.git",
            Some(("github.com", None, "owner", "repo", "https://github.com")),
        ),
        (
            "https://github.com/owner/repo",
            Some(("github.com", None, "owner", "repo", "https://github.com")),
        ),
        (
            "git@github.com:owner/repo.git",
            Some(("github.com", None, "owner", "repo", "https://github.com")),
        ),
        (
            "ssh://git@github.com/owner/repo.git",
            Some(("github.com", None, "owner", "repo", "https://github.com")),
        ),
        (
            "ssh://git@host.org:2222/owner/repo.git",
            Some(("host.org", Some(2222), "owner", "repo", "https://host.org")),
        ),
        (
            "http://host.org:8080/owner/repo.git",
            Some((
                "host.org",
                Some(8080),
                "owner",
                "repo",
                "http://host.org:8080",
            )),
        ),
        (
            "https://user:secret-token@gitlab.com/group/sub/repo.git",
            Some((
                "gitlab.com",
                None,
                "group/sub",
                "repo",
                "https://gitlab.com",
            )),
        ),
        (
            "git@gitlab.com:group/sub/repo.git",
            Some((
                "gitlab.com",
                None,
                "group/sub",
                "repo",
                "https://gitlab.com",
            )),
        ),
        (
            "https://bitbucket.org/owner/repo.git",
            Some((
                "bitbucket.org",
                None,
                "owner",
                "repo",
                "https://bitbucket.org",
            )),
        ),
        ("https://host.org/repo.git", None),
        ("C:/repos/x", None),
        (r"C:\repos\x", None),
        ("/srv/git/x.git", None),
        ("file:///srv/git/x.git", None),
        ("../x", None),
    ];
    for (url, want) in table {
        let got = RemoteUrl::parse(url);
        let got = got.as_ref().map(|r| {
            (
                r.host.as_str(),
                r.port,
                r.owner.as_str(),
                r.repo.as_str(),
                r.host_root(),
            )
        });
        let want = want.map(|(h, p, o, r, root)| (h, p, o, r, root.to_string()));
        assert_eq!(got, want, "{url}");
    }
    let parsed = RemoteUrl::parse("https://user:secret-token@gitlab.com/g/r.git").unwrap();
    assert!(!format!("{parsed:?}").contains("secret"));
}

fn proposal(subjects: &[&str], origin: Option<&str>) -> Option<Proposal> {
    propose(subjects.iter().copied(), origin)
}

#[test]
fn the_proposal_is_the_pattern_that_matches_most_commits() {
    let p = proposal(&["Fix #1", "Add #2", "Tidy", "#3 again"], None).unwrap();
    assert_eq!(p.regex, r"#(\d+)");
    assert_eq!(p.url, None);
    let p = proposal(&["12. Fix", "13. Add", "Tidy"], None).unwrap();
    assert_eq!(p.regex, r"^(\d+)\.(?=\s|$)");
    let p = proposal(&["12: Fix", "13: Add", "Tidy"], None).unwrap();
    assert_eq!(p.regex, r"^(\d+):(?=\s|$)");
    let p = proposal(&["ABC-1 Fix", "ABC-12 Add", "Fix #3"], None).unwrap();
    assert_eq!(p.regex, r"([A-Z][A-Z0-9]+-\d+)");
}

#[test]
fn the_proposal_needs_more_than_a_tenth_of_the_commits() {
    let mut subjects = vec!["Fix #1"];
    subjects.extend(std::iter::repeat_n("Tidy", 9));
    assert_eq!(proposal(&subjects, None), None);
    subjects.pop();
    assert!(proposal(&subjects, None).is_some());
    assert_eq!(proposal(&[], None), None);
}

#[test]
fn lowercase_words_with_numbers_are_not_proposed() {
    assert_eq!(
        proposal(&["Read utf-8", "Use utf-16", "x86-64"], None),
        None
    );
}

#[test]
fn the_url_is_proposed_for_known_providers_with_hash_numbers() {
    let url = |origin: &str| proposal(&["Fix #1"], Some(origin)).unwrap().url;
    assert_eq!(
        url("git@github.com:o/r.git").as_deref(),
        Some("https://github.com/o/r/issues/$1")
    );
    assert_eq!(
        url("https://gitlab.com/g/s/r.git").as_deref(),
        Some("https://gitlab.com/g/s/r/-/issues/$1")
    );
    assert_eq!(
        url("https://bitbucket.org/o/r.git").as_deref(),
        Some("https://bitbucket.org/o/r/issues/$1")
    );
    assert_eq!(url("https://dev.azure.com/o/p/_git/r"), None);
    assert_eq!(url("https://git.example.com/o/r.git"), None);
    assert_eq!(url("C:/repos/x"), None);
    let jira = proposal(&["ABC-1"], Some("git@github.com:o/r.git")).unwrap();
    assert_eq!(jira.url, None);
    // What is proposed is valid once there is a URL.
    let p = proposal(&["Fix #1"], Some("git@github.com:o/r.git")).unwrap();
    assert!(
        linking(&p.regex, p.url.as_deref().unwrap())
            .compile()
            .is_ok()
    );
}

#[test]
fn the_layers_resolve_the_linking_with_where_it_comes_from() {
    let (l, s, g) = (
        linking("(l)", "https://l/$1"),
        linking("(s)", "https://s/$1"),
        linking("(g)", "https://g/$1"),
    );
    let table = [
        (true, None, true, Some(&l), Source::Local),
        (
            true,
            Some(SharedFile::RamalToml),
            true,
            Some(&l),
            Source::Local,
        ),
        (
            false,
            Some(SharedFile::RamalToml),
            true,
            Some(&s),
            Source::RamalToml,
        ),
        (
            false,
            Some(SharedFile::GitGraphJson),
            true,
            Some(&s),
            Source::GitGraphJson,
        ),
        (false, None, true, Some(&g), Source::Global),
        (false, None, false, None, Source::None),
    ];
    for (local, shared, global, want, source) in table {
        let layers = Layers {
            local: local.then_some(&l),
            shared: shared.map(|f| (f, &s)),
            global: global.then_some(&g),
        };
        assert_eq!(layers.issue_linking(), (want, source));
    }
}

// Pull request creation (stories 22-26).

fn config(provider: Provider) -> PullRequestConfig {
    PullRequestConfig {
        provider,
        source_remote: "origin".to_string(),
        dest_remote: Some("upstream".to_string()),
        host: "https://h.org".to_string(),
        source_owner: "me".to_string(),
        source_repo: "fork".to_string(),
        dest_owner: "them".to_string(),
        dest_repo: "repo".to_string(),
        dest_project_id: String::new(),
        dest_branch: "main".to_string(),
    }
}

#[test]
fn the_provider_is_guessed_by_the_host_and_never_blindly() {
    let table = [
        ("github.com", Some(Provider::GitHub)),
        ("GitHub.example.com", Some(Provider::GitHub)),
        ("gitlab.com", Some(Provider::GitLab)),
        ("gitlab.corp.org", Some(Provider::GitLab)),
        ("bitbucket.org", Some(Provider::Bitbucket)),
        ("dev.azure.com", None),
        ("ssh.dev.azure.com", None),
        ("example.org", None),
        ("", None),
    ];
    for (host, want) in table {
        assert_eq!(Provider::guess(host), want, "{host}");
    }
}

#[test]
fn the_templates_of_the_three_providers_encode_the_values() {
    let table = [
        (
            Provider::GitHub,
            "https://h.org/them/repo/compare/main...me:feat/a%20b%231",
        ),
        (
            Provider::GitLab,
            "https://h.org/me/fork/-/merge_requests/new?merge_request[source_branch]=feat/a%20b%231&merge_request[target_branch]=main",
        ),
        (
            Provider::Bitbucket,
            "https://h.org/me/fork/pull-requests/new?source=me/fork::feat/a%20b%231&dest=them/repo::main",
        ),
    ];
    for (provider, want) in table {
        let c = config(provider);
        assert_eq!(
            pull_request_url(&c, "feat/a b#1", false).as_deref(),
            Ok(want)
        );
    }
}

#[test]
fn gitlab_names_the_target_project_only_with_its_id() {
    let mut c = config(Provider::GitLab);
    c.dest_project_id = "42".to_string();
    assert_eq!(
        pull_request_url(&c, "x", false).unwrap(),
        "https://h.org/me/fork/-/merge_requests/new?merge_request[source_branch]=x&merge_request[target_branch]=main&merge_request[target_project_id]=42"
    );
}

#[test]
fn a_custom_template_takes_up_to_eight_values_and_leaves_the_ninth() {
    let c = config(Provider::Custom {
        name: "Mine".to_string(),
        template: "$1/$2/$3/$4/$5/$6/$7/$8/$9/$10?$0&$".to_string(),
    });
    assert_eq!(
        pull_request_url(&c, "b&c", false).unwrap(),
        "https://h.org/me/fork/b%26c/them/repo//main/$9/$10?$0&$"
    );
}

#[test]
fn a_branch_of_the_destination_remote_is_a_pull_request_within_it() {
    let c = config(Provider::Bitbucket);
    assert_eq!(
        pull_request_url(&c, "fix", true).unwrap(),
        "https://h.org/them/repo/pull-requests/new?source=them/repo::fix&dest=them/repo::main"
    );
    let c = config(Provider::GitHub);
    assert_eq!(
        pull_request_url(&c, "fix", true).unwrap(),
        "https://h.org/them/repo/compare/main...them:fix"
    );
}

#[test]
fn the_host_goes_in_as_it_is_without_its_last_slash() {
    let mut c = config(Provider::GitHub);
    c.host = "https://h.org:8443/".to_string();
    assert_eq!(
        pull_request_url(&c, "x", false).unwrap(),
        "https://h.org:8443/them/repo/compare/main...me:x"
    );
}

#[test]
fn a_url_that_is_not_http_is_refused() {
    let mut c = config(Provider::GitHub);
    c.host = "C:/x".to_string();
    assert_eq!(pull_request_url(&c, "x", false), Err(UrlError::NotHttp));
    let c = config(Provider::Custom {
        name: "Evil".to_string(),
        template: "file:///$4".to_string(),
    });
    assert_eq!(pull_request_url(&c, "x", false), Err(UrlError::NotHttp));
}

#[test]
fn renaming_or_removing_a_remote_follows_the_configuration() {
    let mut c = config(Provider::GitHub);
    assert!(c.uses_remote("origin") && c.uses_remote("upstream"));
    assert!(!c.uses_remote("other"));
    assert!(c.rename_remote("upstream", "up"));
    assert_eq!(c.dest_remote.as_deref(), Some("up"));
    assert!(c.rename_remote("origin", "mine"));
    assert_eq!(c.source_remote, "mine");
    assert!(!c.rename_remote("other", "x"), "nothing changes");

    // Both sides on one remote.
    let mut c = config(Provider::GitHub);
    c.dest_remote = Some("origin".to_string());
    assert!(c.rename_remote("origin", "o"));
    assert_eq!(
        (c.source_remote.as_str(), c.dest_remote.as_deref()),
        ("o", Some("o"))
    );

    // Not a remote: nothing to follow.
    let mut c = config(Provider::GitHub);
    c.dest_remote = None;
    assert!(!c.uses_remote("upstream"));
}

#[test]
fn the_layers_resolve_the_pull_requests_without_a_global_one() {
    let (l, s) = (config(Provider::GitHub), config(Provider::GitLab));
    let layers = Layers {
        local: Some(&l),
        shared: Some((SharedFile::RamalToml, &s)),
        global: None,
    };
    assert_eq!(layers.resolve(), (Some(&l), Source::Local));
    let layers = Layers {
        local: None,
        shared: Some((SharedFile::GitGraphJson, &s)),
        global: None,
    };
    assert_eq!(layers.resolve(), (Some(&s), Source::GitGraphJson));
    let layers: Layers<PullRequestConfig> = Layers::default();
    assert_eq!(layers.resolve(), (None, Source::None));
}

#[test]
fn what_is_exported_is_what_applies_from_this_repo_or_the_shared_file() {
    // Story 31: never the global layer.
    let (l, s, g) = (
        linking("#(\\d+)", "https://l/$1"),
        linking("#(\\d+)", "https://s/$1"),
        linking("#(\\d+)", "https://g/$1"),
    );
    let layers = |local: bool, shared: bool| Layers {
        local: local.then_some(&l),
        shared: shared.then_some((SharedFile::GitGraphJson, &s)),
        global: Some(&g),
    };
    assert_eq!(layers(true, true).exportable(), Some(&l));
    assert_eq!(layers(false, true).exportable(), Some(&s));
    assert_eq!(layers(false, false).exportable(), None);
}

#[test]
fn the_default_destination_branch_prefers_main_then_master_then_the_first() {
    let b = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert_eq!(default_branch(&b(&["a", "master", "main"])), "main");
    assert_eq!(default_branch(&b(&["a", "master"])), "master");
    assert_eq!(default_branch(&b(&["b", "a"])), "b");
    assert_eq!(default_branch(&[]), "");
}

#[test]
fn a_config_survives_json_with_lowercase_providers() {
    for p in [
        Provider::GitHub,
        Provider::GitLab,
        Provider::Bitbucket,
        Provider::Custom {
            name: "Corp".to_string(),
            template: "$1/x".to_string(),
        },
    ] {
        let c = config(p);
        let json = serde_json::to_string(&c).unwrap();
        let back: PullRequestConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back, c);
    }
    let json = serde_json::to_string(&config(Provider::GitHub)).unwrap();
    assert!(json.contains(r#""github""#), "{json}");
}
