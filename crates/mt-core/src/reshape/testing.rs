//! Seeded hierarchies and their changes, for the tests of whoever uses a plan (`feature =
//! "testing"`): a generator that edits variables it knows by themselves, whatever they are named
//! and wherever they are declared, so that where each one went is known without the module's
//! correspondence.

use super::{LayoutChange, Var};
use crate::{ClassIndex, Xorshift64Star};

/// A variable as the generator knows it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Id(u32);

/// A change with where the generator knows each old slot went.
#[derive(Clone, Debug)]
pub struct KnownChange {
    /// The change.
    pub change: LayoutChange,
    /// For each old slot the new one, `None` where the variable was removed.
    pub went: Vec<Option<u32>>,
}

/// A class of the generated hierarchy.
struct Node {
    superclass: Option<usize>,
    /// Bound to its name: no variable of one name twice, and a change may edit it.
    bound: bool,
    /// Its own variables, before and after.
    old: Vec<Id>,
    new: Vec<Id>,
}

/// What a variable is called, before and after.
struct Names {
    old: String,
    new: String,
}

/// A hierarchy of `classes` classes, the class indices 0 on in an order that puts each superclass
/// first, and one change of it: a [`LayoutChange`] for every class, those that nothing changed
/// among them. Variables are added, removed, moved about, renamed, and moved between a class and
/// its superclass; some classes are bound to no name and name a variable as a superclass does.
pub fn random_changes(rng: &mut Xorshift64Star, classes: usize) -> Vec<LayoutChange> {
    known_changes(rng, classes)
        .into_iter()
        .map(|known| known.change)
        .collect()
}

/// [`random_changes`] with where each slot went.
pub fn known_changes(rng: &mut Xorshift64Star, classes: usize) -> Vec<KnownChange> {
    let below = |rng: &mut Xorshift64Star, n: usize| rng.next_below(n as u64) as usize;
    let mut names: Vec<Names> = Vec::new();
    let fresh = |names: &mut Vec<Names>| {
        let id = Id(names.len() as u32);
        let name = format!("v{}", id.0);
        names.push(Names {
            old: name.clone(),
            new: name,
        });
        id
    };
    let mut nodes: Vec<Node> = Vec::new();
    for k in 0..classes {
        let superclass = (k > 0 && below(rng, 5) > 0).then(|| below(rng, k));
        let old: Vec<Id> = (0..below(rng, 5)).map(|_| fresh(&mut names)).collect();
        nodes.push(Node {
            superclass,
            bound: superclass.is_none_or(|s: usize| nodes[s].bound) && below(rng, 6) > 0,
            new: old.clone(),
            old,
        });
    }
    for k in 0..classes {
        if !nodes[k].bound || rng.next_bool() {
            continue;
        }
        for _ in 0..=below(rng, 3) {
            let own = nodes[k].new.len();
            match below(rng, 6) {
                0 | 1 => {
                    let id = fresh(&mut names);
                    nodes[k].new.insert(below(rng, own + 1), id);
                }
                _ if own == 0 => {}
                2 => {
                    nodes[k].new.remove(below(rng, own));
                }
                3 => {
                    let (a, b) = (below(rng, own), below(rng, own));
                    nodes[k].new.swap(a, b);
                }
                4 => {
                    let id = nodes[k].new[below(rng, own)];
                    names[id.0 as usize].new = format!("r{}", id.0);
                }
                _ => {
                    // Up, or down to a class that is bound: whichever there is.
                    let down: Vec<usize> = (0..classes)
                        .filter(|&c| nodes[c].superclass == Some(k) && nodes[c].bound)
                        .collect();
                    let to = match (nodes[k].superclass, down.is_empty()) {
                        (Some(up), true) => up,
                        (Some(up), false) if rng.next_bool() => up,
                        (_, false) => down[below(rng, down.len())],
                        (None, true) => continue,
                    };
                    let id = nodes[k].new.remove(below(rng, own));
                    let place = below(rng, nodes[to].new.len() + 1);
                    nodes[to].new.insert(place, id);
                }
            }
        }
    }
    let line = |nodes: &[Node], k: usize| -> Vec<usize> {
        let mut line = vec![k];
        while let Some(up) = nodes[line[line.len() - 1]].superclass {
            line.push(up);
        }
        line.reverse();
        line
    };
    // A class bound to no name keeps its own variables, and some are named as one above is.
    for k in 0..classes {
        if nodes[k].bound || rng.next_bool() {
            continue;
        }
        let above: Vec<Id> = line(&nodes, k)
            .into_iter()
            .filter(|&c| nodes[c].bound)
            .flat_map(|c| nodes[c].old.iter().chain(&nodes[c].new).copied())
            .collect();
        if let (Some(&own), false) = (nodes[k].old.first(), above.is_empty()) {
            let other = &names[above[below(rng, above.len())].0 as usize];
            let name = if rng.next_bool() {
                other.old.clone()
            } else {
                other.new.clone()
            };
            names[own.0 as usize] = Names {
                old: name.clone(),
                new: name,
            };
        }
    }
    (0..classes)
        .map(|k| {
            let line = line(&nodes, k);
            let class = |c: usize| ClassIndex::new(c as u32).expect("a test's class index");
            let whole = |after: bool| -> Vec<(Id, Var)> {
                line.iter()
                    .flat_map(|&c| {
                        let own = if after { &nodes[c].new } else { &nodes[c].old };
                        own.iter().map(move |id| (c, *id))
                    })
                    .map(|(c, id)| {
                        let names = &names[id.0 as usize];
                        let name = if after { &names.new } else { &names.old };
                        (id, Var::new(class(c), name.as_str()))
                    })
                    .collect()
            };
            let (old, new) = (whole(false), whole(true));
            let went: Vec<Option<u32>> = old
                .iter()
                .map(|(id, _)| new.iter().position(|(n, _)| n == id).map(|n| n as u32))
                .collect();
            let renamed = old
                .iter()
                .zip(&went)
                .filter_map(|((_, was), went)| Some((was, &new[(*went)? as usize].1)))
                .filter(|(was, is)| was.name != is.name)
                .map(|(was, is)| (was.clone(), is.clone()))
                .collect();
            let vars = |layout: Vec<(Id, Var)>| layout.into_iter().map(|(_, v)| v).collect();
            KnownChange {
                change: LayoutChange {
                    class: class(k),
                    superclass: nodes[k].superclass.map(class),
                    ephemeron: false,
                    old: vars(old),
                    new: vars(new),
                    renamed,
                },
                went,
            }
        })
        .collect()
}
