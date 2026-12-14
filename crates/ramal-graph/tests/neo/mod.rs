//! Port of the graph layout of neo-git-graph v0.6.0, used only as a test
//! oracle (ADR 0001). Ported from `src/webview/graph/layout.ts`, `utils.ts`,
//! `vertex.ts` and `branchColours.ts` at commit
//! f8ed5df0f4fb1340f6a30d72a088f38a6b3e64fd of
//! https://github.com/asispts/neo-git-graph, under this licence:
//!
//! MIT License
//!
//! Copyright (c) 2019 mhutchie. Fork (c) 2026-present asispts
//!
//! Permission is hereby granted, free of charge, to any person obtaining a copy
//! of this software and associated documentation files (the "Software"), to deal
//! in the Software without restriction, including without limitation the rights
//! to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
//! copies of the Software, and to permit persons to whom the Software is
//! furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in all
//! copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
//! OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
//! SOFTWARE.
//!
//! Only what decides vertex positions and colours is kept: lines are not
//! stored, and the uncommitted changes row is out of scope for this slice.

#![allow(dead_code)]

use std::collections::HashMap;

/// A vertex as neo places it: lane and colour index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NeoVertex {
    pub x: usize,
    pub colour: usize,
}

pub struct NeoLayout {
    pub vertices: Vec<NeoVertex>,
    pub lanes: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Connection {
    connects_to: Option<usize>,
    on_branch: usize,
}

struct Vertex {
    y: usize,
    parents: Vec<usize>,
    next_parent: usize,
    branch: Option<usize>,
    x: usize,
    next_x: usize,
    connections: Vec<Option<Connection>>,
}

#[derive(Clone, Copy)]
struct Point {
    x: usize,
    y: usize,
}

struct Branch {
    colour: usize,
}

/// `createBranchColours`.
#[derive(Default)]
struct BranchColours {
    taken_until: Vec<i64>,
}

impl BranchColours {
    fn claim(&mut self, start_at: usize) -> usize {
        if let Some(free) = self
            .taken_until
            .iter()
            .position(|&end| start_at as i64 > end)
        {
            return free;
        }
        self.taken_until.push(0);
        self.taken_until.len() - 1
    }

    fn release(&mut self, colour: usize, end: usize) {
        self.taken_until[colour] = end as i64;
    }
}

struct State {
    vertices: Vec<Vertex>,
    branches: Vec<Branch>,
    colours: BranchColours,
}

impl State {
    fn next_parent_of(&self, v: usize) -> Option<usize> {
        let vertex = &self.vertices[v];
        vertex.parents.get(vertex.next_parent).copied()
    }

    fn point_of(&self, v: usize) -> Point {
        Point {
            x: self.vertices[v].x,
            y: self.vertices[v].y,
        }
    }

    fn next_point_of(&self, v: usize) -> Point {
        Point {
            x: self.vertices[v].next_x,
            y: self.vertices[v].y,
        }
    }

    fn connection_to(
        &self,
        v: usize,
        connects_to: Option<usize>,
        on_branch: usize,
    ) -> Option<Point> {
        let want = Some(Connection {
            connects_to,
            on_branch,
        });
        let x = self.vertices[v]
            .connections
            .iter()
            .position(|c| *c == want)?;
        Some(Point {
            x,
            y: self.vertices[v].y,
        })
    }

    fn take_point(&mut self, v: usize, x: usize, connects_to: Option<usize>, on_branch: usize) {
        let vertex = &mut self.vertices[v];
        if x == vertex.next_x {
            vertex.next_x = x + 1;
            if vertex.connections.len() <= x {
                vertex.connections.resize(x + 1, None);
            }
            vertex.connections[x] = Some(Connection {
                connects_to,
                on_branch,
            });
        }
    }

    fn join_branch(&mut self, v: usize, branch: usize, x: usize) {
        let vertex = &mut self.vertices[v];
        if vertex.branch.is_none() {
            vertex.branch = Some(branch);
            vertex.x = x;
        }
    }

    fn find_start(&self) -> Option<usize> {
        (0..self.vertices.len())
            .find(|&v| self.next_parent_of(v).is_some() || self.vertices[v].branch.is_none())
    }

    /// `traceMerge`.
    fn trace_merge(&mut self, start_at: usize) {
        let parent_vertex = self.next_parent_of(start_at).unwrap();
        let parent_branch = self.vertices[parent_vertex].branch.unwrap();
        for i in start_at + 1..self.vertices.len() {
            let connection = self.connection_to(i, Some(parent_vertex), parent_branch);
            let cur_point = connection.unwrap_or_else(|| self.next_point_of(i));
            self.take_point(i, cur_point.x, Some(parent_vertex), parent_branch);
            if connection.is_some() {
                break;
            }
        }
        self.vertices[start_at].next_parent += 1;
    }

    /// `traceBranch`.
    fn trace_branch(&mut self, start_at: usize) -> usize {
        let mut vertex = start_at;
        let mut parent_vertex = self.next_parent_of(vertex);
        let branch = self.branches.len();
        let colour = self.colours.claim(start_at);
        self.branches.push(Branch { colour });
        let last_point = if self.vertices[vertex].branch.is_none() {
            self.next_point_of(vertex)
        } else {
            self.point_of(vertex)
        };
        self.join_branch(vertex, branch, last_point.x);
        self.take_point(vertex, last_point.x, Some(vertex), branch);

        let mut i = start_at + 1;
        while i < self.vertices.len() {
            let on_parent = parent_vertex == Some(i);
            let cur_point = if on_parent && self.vertices[i].branch.is_some() {
                self.point_of(i)
            } else {
                self.next_point_of(i)
            };
            self.take_point(i, cur_point.x, parent_vertex, branch);
            if on_parent {
                let p = parent_vertex.unwrap();
                self.vertices[vertex].next_parent += 1;
                let parent_was_on_branch = self.vertices[p].branch.is_some();
                self.join_branch(p, branch, cur_point.x);
                vertex = p;
                parent_vertex = self.next_parent_of(vertex);
                if parent_was_on_branch {
                    break;
                }
            }
            i += 1;
        }
        self.colours.release(colour, i);
        branch
    }
}

/// `computeGraphLayout`. `commits` are `(hash, parent hashes)` in
/// `--date-order`; parents outside the list are dropped, as neo does.
pub fn compute_graph_layout(commits: &[(String, Vec<String>)]) -> NeoLayout {
    let lookup: HashMap<&str, usize> = commits
        .iter()
        .enumerate()
        .map(|(i, (h, _))| (h.as_str(), i))
        .collect();
    let vertices = commits
        .iter()
        .enumerate()
        .map(|(y, (_, parents))| Vertex {
            y,
            parents: parents
                .iter()
                .filter_map(|p| lookup.get(p.as_str()).copied())
                .collect(),
            next_parent: 0,
            branch: None,
            x: 0,
            next_x: 0,
            connections: Vec::new(),
        })
        .collect();
    let mut s = State {
        vertices,
        branches: Vec::new(),
        colours: BranchColours::default(),
    };

    while let Some(start_at) = s.find_start() {
        let parent_vertex = s.next_parent_of(start_at);
        let is_merge_of_two_branches = parent_vertex.is_some_and(|p| {
            s.vertices[start_at].parents.len() > 1
                && s.vertices[start_at].branch.is_some()
                && s.vertices[p].branch.is_some()
        });
        if is_merge_of_two_branches {
            s.trace_merge(start_at);
        } else {
            s.trace_branch(start_at);
        }
    }

    NeoLayout {
        vertices: s
            .vertices
            .iter()
            .map(|v| NeoVertex {
                x: v.x,
                colour: v.branch.map_or(0, |b| s.branches[b].colour),
            })
            .collect(),
        lanes: s.vertices.iter().map(|v| v.next_x).max().unwrap_or(0),
    }
}
