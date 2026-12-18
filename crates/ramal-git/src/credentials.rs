//! How git may ask for credentials in a network action (PRD 01,
//! "Credenciales"): Ramal's own askpass, unless the user has one, the
//! window that Git Credential Manager puts its dialog over, and, for the
//! *fetch periódico*, no questions at all.

use std::ffi::OsString;
use std::path::PathBuf;

/// The askpass program of Ramal and the variables that tie its questions
/// to one action (the socket and the token).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AskpassProgram {
    pub program: PathBuf,
    pub vars: Vec<(String, String)>,
}

/// What a network action may do when git needs credentials.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompting {
    /// Ramal's askpass, if it has one: the questions go to the tab.
    pub askpass: Option<AskpassProgram>,
    /// `GCM_MODAL_PARENTHWND` (Windows): the window GCM's dialog goes over.
    pub parent_window: Option<String>,
    /// False for the periodic fetch: nothing may ask (story 14). Then
    /// Ramal's askpass goes in even if the user has one, and GCM gets
    /// `GCM_INTERACTIVE=never`.
    pub interactive: bool,
}

impl Default for Prompting {
    fn default() -> Self {
        Self {
            askpass: None,
            parent_window: None,
            interactive: true,
        }
    }
}

/// The askpass the user has set up, which Ramal respects (story 28).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UserAskpass {
    /// `GIT_ASKPASS` in the environment.
    pub git: bool,
    /// `core.askPass` in git's configuration.
    pub config: bool,
    /// `SSH_ASKPASS` in the environment.
    pub ssh: bool,
    /// `SSH_ASKPASS_REQUIRE` in the environment.
    pub ssh_require: bool,
}

impl UserAskpass {
    /// What Ramal's own environment has; `config` is `core.askPass`.
    pub fn from_env(config: bool) -> Self {
        let set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
        Self {
            git: set("GIT_ASKPASS"),
            config,
            ssh: set("SSH_ASKPASS"),
            ssh_require: set("SSH_ASKPASS_REQUIRE"),
        }
    }
}

/// The variables a network action adds to git's environment.
///
/// Git asks `GIT_ASKPASS`, then `core.askPass`, then `SSH_ASKPASS`; ssh
/// only `SSH_ASKPASS`, and without a console only with
/// `SSH_ASKPASS_REQUIRE=force`. So Ramal's askpass goes in `GIT_ASKPASS`
/// only when the user has none of the three, and in `SSH_ASKPASS` (with
/// `force`) only when the user has no `SSH_ASKPASS`: whatever the user
/// set keeps answering. The periodic fetch puts Ramal's in always, since
/// it must never ask.
pub fn prompting_env(p: &Prompting, user: &UserAskpass) -> Vec<(String, OsString)> {
    let mut env: Vec<(String, OsString)> = Vec::new();
    let user = if p.interactive {
        *user
    } else {
        UserAskpass::default()
    };
    if let Some(a) = &p.askpass {
        let program = OsString::from(a.program.as_os_str());
        if !user.git && !user.config && !user.ssh {
            env.push(("GIT_ASKPASS".into(), program.clone()));
        }
        if !user.ssh {
            env.push(("SSH_ASKPASS".into(), program));
            if !user.ssh_require {
                env.push(("SSH_ASKPASS_REQUIRE".into(), "force".into()));
            }
        }
        env.extend(a.vars.iter().map(|(k, v)| (k.clone(), OsString::from(v))));
    }
    if let Some(hwnd) = &p.parent_window {
        env.push(("GCM_MODAL_PARENTHWND".into(), hwnd.into()));
    }
    if !p.interactive {
        env.push(("GCM_INTERACTIVE".into(), "never".into()));
    }
    env
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ours() -> Prompting {
        Prompting {
            askpass: Some(AskpassProgram {
                program: PathBuf::from("ramal"),
                vars: vec![("RAMAL_ASKPASS_TOKEN".into(), "t".into())],
            }),
            parent_window: None,
            interactive: true,
        }
    }

    fn keys(env: &[(String, OsString)]) -> Vec<&str> {
        env.iter().map(|(k, _)| k.as_str()).collect()
    }

    #[test]
    fn without_an_askpass_of_the_user_ramal_answers_git_and_ssh() {
        let env = prompting_env(&ours(), &UserAskpass::default());
        assert_eq!(
            keys(&env),
            [
                "GIT_ASKPASS",
                "SSH_ASKPASS",
                "SSH_ASKPASS_REQUIRE",
                "RAMAL_ASKPASS_TOKEN"
            ]
        );
        assert_eq!(env[2].1, "force");
    }

    #[test]
    fn the_askpass_of_the_user_keeps_answering() {
        let git = UserAskpass {
            git: true,
            ..Default::default()
        };
        assert_eq!(
            keys(&prompting_env(&ours(), &git)),
            ["SSH_ASKPASS", "SSH_ASKPASS_REQUIRE", "RAMAL_ASKPASS_TOKEN"]
        );
        let config = UserAskpass {
            config: true,
            ..Default::default()
        };
        assert_eq!(
            keys(&prompting_env(&ours(), &config)),
            ["SSH_ASKPASS", "SSH_ASKPASS_REQUIRE", "RAMAL_ASKPASS_TOKEN"]
        );
        // Git falls back on SSH_ASKPASS too.
        let ssh = UserAskpass {
            ssh: true,
            ..Default::default()
        };
        assert_eq!(keys(&prompting_env(&ours(), &ssh)), ["RAMAL_ASKPASS_TOKEN"]);
        let require = UserAskpass {
            ssh_require: true,
            ..Default::default()
        };
        assert_eq!(
            keys(&prompting_env(&ours(), &require)),
            ["GIT_ASKPASS", "SSH_ASKPASS", "RAMAL_ASKPASS_TOKEN"]
        );
    }

    #[test]
    fn the_periodic_fetch_never_asks() {
        let p = Prompting {
            interactive: false,
            parent_window: Some("42".into()),
            ..ours()
        };
        let all = UserAskpass {
            git: true,
            config: true,
            ssh: true,
            ssh_require: true,
        };
        let env = prompting_env(&p, &all);
        assert_eq!(
            keys(&env),
            [
                "GIT_ASKPASS",
                "SSH_ASKPASS",
                "SSH_ASKPASS_REQUIRE",
                "RAMAL_ASKPASS_TOKEN",
                "GCM_MODAL_PARENTHWND",
                "GCM_INTERACTIVE"
            ]
        );
        assert_eq!(env[4].1, "42");
        assert_eq!(env[5].1, "never");
    }

    #[test]
    fn without_askpass_only_gcm_is_told() {
        assert!(prompting_env(&Prompting::default(), &UserAskpass::default()).is_empty());
    }
}
