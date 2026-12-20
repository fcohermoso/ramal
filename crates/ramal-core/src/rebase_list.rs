//! The list of an interactive rebase (PRD 02, stories 61-68; ADR 0006):
//! the commits of the range, oldest first as git applies them, each with
//! its action. The editor of the list shows it and changes it; here are
//! its groups, the combined message, what blocks the launch, and what git
//! gets.
//!
//! A *group* is a commit that stays (pick, reword or edit) with the squash
//! and fixup right below it. Before the rebase, every reword and every
//! group with a squash gets its new message through `git commit-tree`
//! ([`ramal_git::Repo::recommit`]), so the list git reads only has `pick`,
//! `fixup`, `edit` and `drop`, and git never asks for a message.

use std::collections::HashMap;

use ramal_git::{GitError, RebaseCommit, Repo};

/// What the rebase does with a commit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TodoAction {
    Pick,
    Reword,
    Edit,
    Squash,
    Fixup,
    Drop,
}

impl TodoAction {
    /// In the order the editor lists them.
    pub const ALL: [Self; 6] = [
        Self::Pick,
        Self::Reword,
        Self::Edit,
        Self::Squash,
        Self::Fixup,
        Self::Drop,
    ];

    /// Git's word for it, which the editor shows as it is.
    pub fn name(self) -> &'static str {
        match self {
            Self::Pick => "pick",
            Self::Reword => "reword",
            Self::Edit => "edit",
            Self::Squash => "squash",
            Self::Fixup => "fixup",
            Self::Drop => "drop",
        }
    }

    /// The key that sets it (story 64): its first letter.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|a| key.eq_ignore_ascii_case(&a.name()[..1]))
    }

    /// Squash and fixup join the commit above them.
    pub fn joins(self) -> bool {
        matches!(self, Self::Squash | Self::Fixup)
    }
}

/// A row of the list.
#[derive(Clone, Debug)]
pub struct TodoItem {
    pub commit: RebaseCommit,
    pub action: TodoAction,
    /// The message typed for a reword; it stays if the action changes
    /// and comes back.
    reword: Option<String>,
}

/// A commit that stays and the squash and fixup that join it, as indexes
/// into the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub head: usize,
    pub members: Vec<usize>,
}

/// What a row is in the result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Role {
    /// It stays, with the squash and fixup of its group.
    Head(Group),
    /// A squash or fixup that joins the head at that index.
    Member {
        head: usize,
    },
    /// A squash or fixup with no commit above to join (story 67).
    Orphan,
    Dropped,
}

/// What the foot of the editor says (story 67).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// A squash or fixup with no commit above: it blocks.
    Orphan(usize),
    /// The new message of the group of that head is empty: it blocks.
    EmptyMessage(usize),
    /// Every commit goes: the branch ends on the base.
    AllDropped,
    /// Nothing changed.
    Unchanged,
}

impl Problem {
    /// Whether it keeps the rebase from being launched.
    pub fn blocks(&self) -> bool {
        matches!(self, Self::Orphan(_) | Self::EmptyMessage(_))
    }
}

/// What Ramal does before the rebase, and the list git gets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    /// The commits to copy with a new message, by index into the list.
    pub recommits: Vec<(usize, String)>,
    /// The lines of git's list, oldest first.
    pub todo: Vec<TodoLine>,
}

/// A line of git's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TodoLine {
    /// `pick`, `edit`, `fixup` or `drop`.
    pub verb: &'static str,
    /// The commit of the list it comes from.
    pub item: usize,
    /// The copy with a new message it uses instead, by index into
    /// [`Plan::recommits`].
    pub recommit: Option<usize>,
}

impl Plan {
    /// Git's list, with the hashes of the copies made for
    /// [`Plan::recommits`], in the same order.
    pub fn render(&self, list: &RebaseList, new: &[String]) -> String {
        self.todo
            .iter()
            .map(|l| {
                let hash = match l.recommit {
                    Some(r) => &new[r],
                    None => &list.items[l.item].commit.hash,
                };
                format!("{} {hash}\n", l.verb)
            })
            .collect()
    }
}

/// The list of an interactive rebase and the messages typed in it.
#[derive(Clone, Debug)]
pub struct RebaseList {
    items: Vec<TodoItem>,
    /// The hashes in the order git gave them, to tell whether anything
    /// changed.
    original: Vec<String>,
    /// The combined message of a group with squash, by the hash of its
    /// head, once edited.
    combined: HashMap<String, String>,
}

impl RebaseList {
    /// Every commit of the range, oldest first, as a pick.
    pub fn new(commits: Vec<RebaseCommit>) -> Self {
        let original = commits.iter().map(|c| c.hash.clone()).collect();
        let items = commits
            .into_iter()
            .map(|commit| TodoItem {
                commit,
                action: TodoAction::Pick,
                reword: None,
            })
            .collect();
        Self {
            items,
            original,
            combined: HashMap::new(),
        }
    }

    pub fn items(&self) -> &[TodoItem] {
        &self.items
    }

    /// The hashes of the range as git gave them, oldest first: before the
    /// launch, the branch must still have exactly these.
    pub fn original(&self) -> &[String] {
        &self.original
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn set_action(&mut self, i: usize, action: TodoAction) {
        if let Some(it) = self.items.get_mut(i) {
            it.action = action;
        }
    }

    /// Moves the row at `from` so that it ends at `to` (Alt+↑/↓ and the
    /// drag, story 63).
    pub fn move_item(&mut self, from: usize, to: usize) {
        if from >= self.items.len() || to >= self.items.len() || from == to {
            return;
        }
        let it = self.items.remove(from);
        self.items.insert(to, it);
    }

    /// The groups, in order, and the squash and fixup with nothing above
    /// to join.
    pub fn groups(&self) -> (Vec<Group>, Vec<usize>) {
        let mut groups: Vec<Group> = Vec::new();
        let mut orphans = Vec::new();
        for (i, it) in self.items.iter().enumerate() {
            match it.action {
                TodoAction::Drop => {}
                a if a.joins() => match groups.last_mut() {
                    Some(g) => g.members.push(i),
                    None => orphans.push(i),
                },
                _ => groups.push(Group {
                    head: i,
                    members: Vec::new(),
                }),
            }
        }
        (groups, orphans)
    }

    /// What the row at `i` is in the result.
    pub fn role(&self, i: usize) -> Role {
        if self.items.get(i).map(|it| it.action) == Some(TodoAction::Drop) {
            return Role::Dropped;
        }
        let (groups, _) = self.groups();
        for g in groups {
            if g.head == i {
                return Role::Head(g);
            }
            if g.members.contains(&i) {
                return Role::Member { head: g.head };
            }
        }
        Role::Orphan
    }

    /// How many squash and fixup the group has.
    pub fn counts(&self, g: &Group) -> (usize, usize) {
        let squash = g
            .members
            .iter()
            .filter(|&&m| self.items[m].action == TodoAction::Squash)
            .count();
        (squash, g.members.len() - squash)
    }

    fn has_squash(&self, g: &Group) -> bool {
        self.counts(g).0 > 0
    }

    /// Whether the group gets a new message: a reword, or a squash in it.
    pub fn needs_message(&self, g: &Group) -> bool {
        self.items[g.head].action == TodoAction::Reword || self.has_squash(g)
    }

    /// The message of the head before any squash: its reword, or its own.
    fn head_message(&self, head: usize) -> &str {
        let it = &self.items[head];
        match (&it.reword, it.action) {
            (Some(m), TodoAction::Reword) => m,
            _ => &it.commit.message,
        }
    }

    /// The message the group starts with (story 66): the head's (or its
    /// reword) and each squash's, a blank line apart. Fixups add nothing.
    pub fn default_message(&self, g: &Group) -> String {
        let mut parts = vec![self.head_message(g.head).trim_end()];
        parts.extend(
            g.members
                .iter()
                .filter(|&&m| self.items[m].action == TodoAction::Squash)
                .map(|&m| self.items[m].commit.message.trim_end()),
        );
        parts.join("\n\n")
    }

    /// The message the commit of the group will have.
    pub fn message(&self, g: &Group) -> String {
        if self.has_squash(g) {
            let head = &self.items[g.head].commit.hash;
            match self.combined.get(head) {
                Some(m) => m.clone(),
                None => self.default_message(g),
            }
        } else {
            self.head_message(g.head).to_string()
        }
    }

    /// Changes the message of the group: the combined one with a squash,
    /// the head's reword otherwise.
    pub fn set_message(&mut self, g: &Group, text: &str) {
        if self.has_squash(g) {
            let head = self.items[g.head].commit.hash.clone();
            self.combined.insert(head, text.to_string());
        } else {
            self.items[g.head].reword = Some(text.to_string());
        }
    }

    /// Whether the message of the group was edited ("Restablecer mensaje",
    /// story 65).
    pub fn edited(&self, g: &Group) -> bool {
        if self.has_squash(g) {
            let head = &self.items[g.head].commit.hash;
            self.combined
                .get(head)
                .is_some_and(|m| *m != self.default_message(g))
        } else {
            let it = &self.items[g.head];
            it.action == TodoAction::Reword
                && it.reword.as_ref().is_some_and(|m| *m != it.commit.message)
        }
    }

    /// Back to the message the group started with.
    pub fn reset_message(&mut self, g: &Group) {
        if self.has_squash(g) {
            self.combined.remove(&self.items[g.head].commit.hash);
        } else {
            self.items[g.head].reword = None;
        }
    }

    /// What the foot says, in the order it says it (story 67).
    pub fn problems(&self) -> Vec<Problem> {
        let (groups, orphans) = self.groups();
        let mut out: Vec<Problem> = orphans.into_iter().map(Problem::Orphan).collect();
        out.extend(
            groups
                .iter()
                .filter(|g| self.needs_message(g) && self.message(g).trim().is_empty())
                .map(|g| Problem::EmptyMessage(g.head)),
        );
        if groups.is_empty() && !self.items.is_empty() {
            out.push(Problem::AllDropped);
        }
        let unchanged = self.items.len() == self.original.len()
            && self
                .items
                .iter()
                .zip(&self.original)
                .all(|(it, h)| it.commit.hash == *h && it.action == TodoAction::Pick);
        if unchanged {
            out.push(Problem::Unchanged);
        }
        out
    }

    /// Whether "Lanzar rebase" may run.
    pub fn can_launch(&self) -> bool {
        !self.items.is_empty() && !self.problems().iter().any(Problem::blocks)
    }

    /// What Ramal does before the rebase and the list git gets. The
    /// messages end with a newline.
    pub fn plan(&self) -> Plan {
        let (groups, _) = self.groups();
        let mut recommits = Vec::new();
        let mut todo = Vec::new();
        for (i, it) in self.items.iter().enumerate() {
            let line = |verb, recommit| TodoLine {
                verb,
                item: i,
                recommit,
            };
            match it.action {
                TodoAction::Drop => todo.push(line("drop", None)),
                a if a.joins() => {
                    // An orphan never gets here: it blocks the launch.
                    if groups.iter().any(|g| g.members.contains(&i)) {
                        todo.push(line("fixup", None));
                    }
                }
                a => {
                    let Some(g) = groups.iter().find(|g| g.head == i) else {
                        continue;
                    };
                    let recommit = self.needs_message(g).then(|| {
                        let mut m = self.message(g).trim_end().to_string();
                        m.push('\n');
                        recommits.push((i, m));
                        recommits.len() - 1
                    });
                    let verb = if a == TodoAction::Edit {
                        "edit"
                    } else {
                        "pick"
                    };
                    todo.push(line(verb, recommit));
                }
            }
        }
        Plan { recommits, todo }
    }

    /// Makes the copies with a new message and returns git's list. Blocks
    /// on git.
    pub fn prepare(&self, repo: &Repo) -> Result<String, GitError> {
        let plan = self.plan();
        let new = plan
            .recommits
            .iter()
            .map(|(i, m)| repo.recommit(&self.items[*i].commit, m))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(plan.render(self, &new))
    }
}
