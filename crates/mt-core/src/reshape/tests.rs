use super::testing::known_changes;
use super::*;
use crate::Xorshift64Star;

fn class(k: u32) -> ClassIndex {
    ClassIndex::new(k).unwrap()
}

/// The layout that `text` names: `a1 b1 a2` is a and b of class 1 and a of class 2.
fn layout(text: &str) -> Vec<Var> {
    text.split_whitespace()
        .map(|v| {
            let (name, declarer) = v.split_at(1);
            Var::new(class(declarer.parse().unwrap()), name)
        })
        .collect()
}

/// The change of class 2, below class 1, from `old` to `new`, the pairs of `renamed` stated.
fn change(old: &str, new: &str, renamed: &[(&str, &str)]) -> LayoutChange {
    LayoutChange {
        class: class(2),
        superclass: Some(class(1)),
        ephemeron: false,
        old: layout(old),
        new: layout(new),
        renamed: renamed
            .iter()
            .map(|(was, is)| (layout(was).remove(0), layout(is).remove(0)))
            .collect(),
    }
}

fn map(old: &str, new: &str, renamed: &[(&str, &str)]) -> SlotMap {
    SlotMap::of(change(old, new, renamed)).unwrap()
}

/// What `map`'s old slots became, as text: a number, or `-` for a removed one.
fn went(map: &SlotMap) -> String {
    let each: Vec<String> = (0..map.old_named())
        .map(|old| match map.named(old) {
            To::At(new) => new.to_string(),
            To::Gone => "-".into(),
        })
        .collect();
    each.join(" ")
}

#[test]
fn a_variable_keeps_its_slot_by_class_and_name() {
    let m = map("a1 b2 c2", "a1 b2 c2 d2", &[]);
    assert_eq!(went(&m), "0 1 2");
    assert_eq!(m.from(), [Some(0), Some(1), Some(2), None]);
    assert!(!m.moves_numbers() && m.reshapes());
    let m = map("a1 b2 c2", "d1 a1 c2 b2", &[]);
    assert_eq!(went(&m), "1 3 2");
    assert!(m.moves_numbers() && m.reshapes());
    let m = map("a1 b2 c2", "a1 c2", &[]);
    assert_eq!(went(&m), "0 - 1");
    assert_eq!((m.old_named(), m.new_named()), (3, 2));
}

#[test]
fn a_removal_with_an_addition_is_no_renaming_unless_the_change_states_it() {
    assert_eq!(went(&map("a1 b2", "a1 c2", &[])), "0 -");
    let m = map("a1 b2", "a1 c2", &[("b2", "c2")]);
    assert_eq!(went(&m), "0 1");
    assert!(!m.moves_numbers() && !m.reshapes());
    // A name that changes hands: what the change states goes before the names.
    let m = map("a2 b2", "a2 b2", &[("a2", "b2"), ("b2", "a2")]);
    assert_eq!(went(&m), "1 0");
    // b is the old a, and the old b is gone; then a new variable takes the old name.
    assert_eq!(went(&map("a2 b2", "b2", &[("a2", "b2")])), "0 -");
    let m = map("a2", "a2 b2", &[("a2", "b2")]);
    assert_eq!((went(&m).as_str(), m.from()), ("1", &[None, Some(0)][..]));
}

#[test]
fn a_variable_that_moves_between_a_class_and_its_superclass_is_found_by_its_name() {
    assert_eq!(went(&map("a1 b2", "a1 b1", &[])), "0 1", "up");
    assert_eq!(went(&map("b1 a1", "a1 b2", &[])), "1 0", "down");
    let m = map("a1 b2", "a1 c1", &[("b2", "c1")]);
    assert_eq!(went(&m), "0 1", "up under another name");
}

#[test]
fn of_two_variables_of_one_name_each_stays_its_own() {
    // Class 2 is bound to no name and has an a; now its superclass gets one.
    let m = map("a2", "a1 a2", &[]);
    assert_eq!((went(&m).as_str(), m.from()), ("1", &[None, Some(0)][..]));
    // The superclass's a moves to class 3 above it: the one left over on each side.
    assert_eq!(went(&map("a1 a2", "a3 a2", &[])), "0 1");
    // Two of the name are left over on one side: neither is the other.
    assert_eq!(went(&map("a1 a2", "a3", &[])), "- -");
    assert_eq!(went(&map("a3", "a1 a2", &[])), "-");
}

#[test]
fn a_slot_and_a_length_follow_the_named_part() {
    let m = map("a1 b2 c2", "c2 d1 a1 e2", &[]);
    assert_eq!(went(&m), "2 - 0");
    let slots: Vec<Option<usize>> = (0..6).map(|k| m.physical(k)).collect();
    assert_eq!(slots, [Some(2), None, Some(0), Some(4), Some(5), Some(6)]);
    assert_eq!((m.len(3), m.len(10)), (4, 11));
    let m = map("a1 b2", "", &[]);
    assert_eq!((m.physical(0), m.physical(2), m.len(5)), (None, Some(0), 3));
    let m = map("", "a1", &[]);
    assert_eq!((m.physical(0), m.len(0)), (Some(1), 1));
}

#[test]
#[should_panic(expected = "at least its class's named slots")]
fn an_instance_shorter_than_its_class_is_an_error() {
    map("a1 b2", "a1", &[]).len(1);
}

#[test]
fn a_map_answers_what_it_was_made_of() {
    let m = map("a1", "a1 b2", &[]);
    assert_eq!((m.class(), m.superclass()), (class(2), Some(class(1))));
    assert_eq!(m.old_vars(), layout("a1"));
    assert_eq!(m.new_vars(), layout("a1 b2"));
}

#[test]
fn what_makes_no_map() {
    let of = |old, new, renamed: &[_]| SlotMap::of(change(old, new, renamed)).unwrap_err();
    let var = |text| layout(text).remove(0);
    let class = class(2);
    for (old, new) in [("a1 a1", "a1"), ("a1", "a1 b2 a1")] {
        let variable = var("a1");
        assert_eq!(of(old, new, &[]), PlanError::Twice { class, variable });
    }
    for (pair, missing) in [
        (("c2", "b2"), "c2"),
        (("a1", "c2"), "c2"),
        (("b2", "b2"), "b2"),
    ] {
        let variable = var(missing);
        let error = PlanError::Unknown { class, variable };
        assert_eq!(of("a1", "b2", &[pair]), error, "{pair:?}");
    }
    for (pairs, twice) in [
        ([("a1", "c1"), ("a1", "d1")], "a1"),
        ([("a1", "c1"), ("b1", "c1")], "c1"),
    ] {
        let variable = var(twice);
        let error = PlanError::StatedTwice { class, variable };
        assert_eq!(of("a1 b1", "c1 d1", &pairs), error, "{pairs:?}");
    }
}

#[test]
fn an_ephemerons_key_stays_its_first_slot() {
    let ephemeron = |old, new, renamed: &[_]| {
        SlotMap::of(LayoutChange {
            ephemeron: true,
            ..change(old, new, renamed)
        })
    };
    let refused = Err(PlanError::KeyMoved { class: class(2) });
    assert_eq!(ephemeron("k1 v2", "v2 k1", &[]), refused);
    assert_eq!(ephemeron("k1 v2", "v2", &[]), refused);
    assert_eq!(ephemeron("k1", "x1 k1", &[]), refused);
    assert_eq!(ephemeron("k1", "", &[]), refused);
    assert_eq!(went(&ephemeron("k1 v2", "k1", &[]).unwrap()), "0 -");
    assert_eq!(went(&ephemeron("k1", "x1", &[("k1", "x1")]).unwrap()), "0");
}

#[test]
fn a_layout_has_as_many_variables_as_a_slot_number_can_name() {
    let wide = |n: usize| -> Vec<Var> {
        (0..n)
            .map(|k| Var::new(class(2), format!("v{k}")))
            .collect()
    };
    let of = |old: usize, new: usize| {
        SlotMap::of(LayoutChange {
            old: wide(old),
            new: wide(new),
            ..change("", "", &[])
        })
    };
    for n in [254, 255, 256, 257, MAX_VARIABLES - 1, MAX_VARIABLES] {
        let m = of(n - 1, n).unwrap();
        assert_eq!(m.named(n as u32 - 2), To::At(n as u32 - 2));
        assert_eq!(m.from()[n - 1], None);
    }
    for (old, new) in [(0, MAX_VARIABLES + 1), (MAX_VARIABLES + 1, 0)] {
        let variables = MAX_VARIABLES + 1;
        let class = class(2);
        assert_eq!(of(old, new), Err(PlanError::TooMany { class, variables }));
    }
}

/// The correspondence as the module's documentation words it, slot by slot.
fn model(change: &LayoutChange) -> Result<Vec<Option<usize>>, ()> {
    let LayoutChange { old, new, .. } = change;
    let stated = &change.renamed;
    let twice = stated
        .iter()
        .enumerate()
        .any(|(k, (was, is))| stated[..k].iter().any(|(w, i)| w == was || i == is));
    let unknown = |(was, is): &(Var, Var)| !old.contains(was) || !new.contains(is);
    if twice || stated.iter().any(unknown) {
        return Err(());
    }
    // What 1 and 2 say of an old variable.
    let first_two = |was: &Var| -> Option<&Var> {
        if let Some((_, is)) = stated.iter().find(|(w, _)| w == was) {
            return Some(is);
        }
        new.iter()
            .find(|is| *is == was && !stated.iter().any(|(_, i)| i == *is))
    };
    let taken = |is: &Var| old.iter().any(|was| first_two(was) == Some(is));
    let went = |was: &Var| -> Option<&Var> {
        if let Some(is) = first_two(was) {
            return Some(is);
        }
        let others = old
            .iter()
            .filter(|o| o.name == was.name && first_two(o).is_none());
        let places: Vec<&Var> = new
            .iter()
            .filter(|n| n.name == was.name && !taken(n))
            .collect();
        (others.count() == 1 && places.len() == 1).then(|| places[0])
    };
    Ok(old
        .iter()
        .map(|was| went(was).map(|is| new.iter().position(|n| n == is).unwrap()))
        .collect())
}

/// Every layout of up to three of the variables `a1 b1 a2 a3`, every other one after it, and every
/// statement of up to two pairs: the map is the model's, its two halves inverse.
#[test]
fn every_small_change_corresponds_as_the_rules_say() {
    let all = layout("a1 b1 a2 a3");
    let mut layouts: Vec<Vec<Var>> = vec![Vec::new()];
    let mut k = 0;
    while k < layouts.len() {
        if layouts[k].len() < 3 {
            for v in &all {
                if !layouts[k].contains(v) {
                    let longer = [&layouts[k][..], std::slice::from_ref(v)].concat();
                    layouts.push(longer);
                }
            }
        }
        k += 1;
    }
    assert_eq!(layouts.len(), 1 + 4 + 12 + 24);
    let pairs: Vec<(Var, Var)> = all
        .iter()
        .flat_map(|was| all.iter().map(move |is| (was.clone(), is.clone())))
        .collect();
    let mut statements: Vec<Vec<(Var, Var)>> = vec![Vec::new()];
    for (k, pair) in pairs.iter().enumerate() {
        statements.push(vec![pair.clone()]);
        for other in &pairs[k + 1..] {
            statements.push(vec![pair.clone(), other.clone()]);
        }
    }
    let (mut maps, mut refused) = (0, 0);
    for old in &layouts {
        for new in &layouts {
            for renamed in &statements {
                let change = LayoutChange {
                    old: old.clone(),
                    new: new.clone(),
                    renamed: renamed.clone(),
                    ..change("", "", &[])
                };
                let expected = model(&change);
                let map = match SlotMap::of(change.clone()) {
                    Ok(map) => map,
                    Err(e) => {
                        assert!(expected.is_err(), "{change:?}: {e}");
                        refused += 1;
                        continue;
                    }
                };
                maps += 1;
                let went: Vec<Option<usize>> = (0..old.len()).map(|o| map.physical(o)).collect();
                assert_eq!(Ok(went), expected, "{change:?}");
                check_halves(&map);
            }
        }
    }
    assert!(maps > 10_000 && refused > 10_000, "{maps} {refused}");
}

/// Invariant 1, and what follows from it.
fn check_halves(map: &SlotMap) {
    for (new, old) in map.from().iter().enumerate() {
        if let Some(old) = old {
            assert_eq!(map.named(*old), To::At(new as u32));
        }
    }
    let kept = (0..map.old_named()).filter(|&o| map.named(o) != To::Gone);
    assert_eq!(kept.count(), map.from().iter().flatten().count());
    let stays = (0..map.old_named()).all(|o| map.named(o) == To::At(o));
    assert_eq!(map.moves_numbers(), !stays);
    assert_eq!(map.reshapes(), !stays || map.old_named() != map.new_named());
}

/// Instances as the variables' values: what a change of a whole hierarchy does to them is what its
/// generator, which knows each variable by itself, says; the maps make a plan, whose every look-up
/// finds them.
#[test]
fn a_hierarchys_change_sends_every_variable_where_it_went() {
    let (mut reshaped, mut up_or_down, mut same_name) = (0, 0, 0);
    // A name that one variable had and another one has: the one that had it is gone, or is there
    // under another name.
    let (mut after_one_gone, mut after_one_renamed) = (0, 0);
    for seed in 0..3_000 {
        let mut rng = Xorshift64Star::new(seed);
        let classes = 1 + rng.next_below(90) as usize;
        let known = known_changes(&mut rng, classes);
        assert_eq!(known.len(), classes);
        let maps: Vec<SlotMap> = known
            .iter()
            .map(|k| SlotMap::of(k.change.clone()).unwrap_or_else(|e| panic!("seed {seed}: {e}")))
            .collect();
        for (k, map) in known.iter().zip(&maps) {
            let named = k.went.len();
            for (old, went) in k.went.iter().enumerate() {
                assert_eq!(
                    map.physical(old),
                    went.map(|n| n as usize),
                    "seed {seed}: slot {old} of {:?}",
                    k.change
                );
            }
            check_halves(map);
            // An instance with four indexed slots, each slot's value its old number.
            let old: Vec<usize> = (0..named + 4).collect();
            let mut new = vec![usize::MAX; map.len(old.len())];
            for (slot, value) in old.iter().enumerate() {
                if let Some(to) = map.physical(slot) {
                    assert_eq!(std::mem::replace(&mut new[to], *value), usize::MAX);
                }
            }
            let indexed = map.new_named() as usize;
            assert_eq!(new[indexed..], old[named..]);
            for (slot, value) in new[..indexed].iter().enumerate() {
                let from = map.from()[slot].map_or(usize::MAX, |o| o as usize);
                assert_eq!(*value, from);
            }
            up_or_down += k
                .change
                .old
                .iter()
                .zip(&k.went)
                .filter(|(v, n)| n.is_some_and(|n| k.change.new[n as usize].declarer != v.declarer))
                .count();
            let names = |vars: &[Var]| vars.iter().map(|v| v.name.clone()).collect::<Vec<_>>();
            let mut all = names(&k.change.new);
            all.sort();
            all.dedup();
            same_name += usize::from(all.len() < k.change.new.len());
            for (was, went) in k.change.old.iter().zip(&k.went) {
                let again = |(n, is): (usize, &Var)| is.name == was.name && Some(n as u32) != *went;
                if k.change.new.iter().enumerate().any(again) {
                    after_one_gone += usize::from(went.is_none());
                    after_one_renamed += usize::from(
                        went.is_some_and(|n| k.change.new[n as usize].name != was.name),
                    );
                }
            }
        }
        let plan = ReshapePlan::new(maps.clone(), classes, seed)
            .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        for (k, map) in maps.iter().enumerate() {
            let expected = (map.old_vars() != map.new_vars() || map.reshapes()).then_some(map);
            assert_eq!(plan.map(class(k as u32)), expected, "seed {seed}");
            let at = plan.position(class(k as u32)).map(|at| &plan.maps()[at]);
            assert_eq!(at, expected, "seed {seed}");
        }
        assert_eq!(plan.map(class(classes as u32)), None);
        assert_eq!(plan.map(class(ClassIndex::MAX)), None);
        assert_eq!(plan.reshapes(), maps.iter().any(SlotMap::reshapes));
        assert_eq!(
            plan.moves_numbers(),
            maps.iter().any(SlotMap::moves_numbers)
        );
        assert!(plan.maps().windows(2).all(|w| w[0].class() < w[1].class()));
        reshaped += plan.maps().len();
    }
    // The generator made what it says it makes.
    assert!(reshaped > 30_000, "{reshaped}");
    assert!(up_or_down > 3_000, "{up_or_down}");
    assert!(same_name > 1_000, "{same_name}");
    assert!(
        after_one_gone > 3_000 && after_one_renamed > 3_000,
        "{after_one_gone} {after_one_renamed}"
    );
}

/// A map of class `k` below `superclass`.
fn map_of(k: u32, superclass: Option<u32>, old: &str, new: &str) -> SlotMap {
    SlotMap::of(LayoutChange {
        class: class(k),
        superclass: superclass.map(class),
        ..change(old, new, &[])
    })
    .unwrap()
}

#[test]
fn a_plan_leaves_out_what_does_not_change() {
    let renamed = SlotMap::of(LayoutChange {
        class: class(5),
        superclass: None,
        ..change("a1", "b1", &[("a1", "b1")])
    })
    .unwrap();
    let plan = ReshapePlan::new(vec![renamed, map_of(3, None, "a1", "a1")], 9, 7).unwrap();
    assert_eq!(plan.maps().len(), 1);
    assert_eq!(plan.map(class(3)), None);
    // Another name alone moves nothing, and is a change of the class all the same.
    assert!(plan.map(class(5)).is_some() && !plan.reshapes() && !plan.moves_numbers());
    let nothing = ReshapePlan::new(Vec::new(), 0, 0).unwrap();
    assert!(nothing.maps().is_empty() && nothing.map(class(0)).is_none());
}

#[test]
fn a_plan_finds_a_class_wherever_it_lies_in_the_table() {
    let at = [0, 1, 62, 63, 64, 65, 127, 128, 191, 1_000];
    let maps = at
        .iter()
        .rev()
        .map(|&k| map_of(k, None, "", "a1"))
        .collect();
    let plan = ReshapePlan::new(maps, 1_001, 0).unwrap();
    for k in 0..1_200 {
        let found = plan.map(class(k)).map(SlotMap::class);
        assert_eq!(found, at.contains(&k).then(|| class(k)));
    }
}

#[test]
fn a_plan_holds_as_long_as_what_it_rests_on() {
    let plan = ReshapePlan::new(vec![map_of(1, None, "", "a1")], 10, 42).unwrap();
    assert!(plan.still_holds(10, 42));
    assert!(!plan.still_holds(11, 42) && !plan.still_holds(10, 43));
}

#[test]
fn what_makes_no_plan() {
    let of = |maps| ReshapePlan::new(maps, 10, 0).unwrap_err();
    let (above, below) = (class(1), class(2));
    assert_eq!(
        of(vec![map_of(2, None, "", "a1"), map_of(2, None, "", "b1")]),
        PlanError::ClassTwice { class: below }
    );
    assert_eq!(
        of(vec![map_of(10, None, "", "a1")]),
        PlanError::NoSuchClass { class: class(10) }
    );
    let not_below = PlanError::NotBelow {
        class: below,
        superclass: above,
    };
    for (old, new) in [("b2", "a1 b2"), ("x1 b2", "b2"), ("b2 x1", "a1 b2")] {
        let maps = vec![map_of(1, None, "x1", "a1"), map_of(2, Some(1), old, new)];
        assert_eq!(of(maps), not_below, "{old} to {new}");
    }
    // A superclass whose layout stays has a say too.
    let maps = vec![map_of(1, None, "x1", "x1"), map_of(2, Some(1), "x1", "b2")];
    assert_eq!(of(maps), not_below);
}

#[test]
fn a_class_sends_an_inherited_slot_where_its_superclass_sends_it() {
    let above = || map_of(1, None, "a1 b1", "b1 a1");
    let stated = |renamed: &[_]| SlotMap::of(change("a1 b1 c2", "b1 a1 c2", renamed)).unwrap();
    assert!(ReshapePlan::new(vec![above(), stated(&[])], 10, 0).is_ok());
    assert_eq!(
        ReshapePlan::new(vec![above(), stated(&[("a1", "b1"), ("b1", "a1")])], 10, 0),
        Err(PlanError::Apart {
            class: class(2),
            superclass: class(1),
            slot: 0
        })
    );
    // What the superclass loses, the class below may keep.
    let plan = ReshapePlan::new(
        vec![map_of(1, None, "a1", ""), map_of(2, Some(1), "a1", "a2")],
        10,
        0,
    )
    .unwrap();
    assert_eq!(went(plan.map(class(1)).unwrap()), "-");
    assert_eq!(went(plan.map(class(2)).unwrap()), "0");
}

#[test]
fn every_refusal_names_what_it_refuses() {
    let (class, superclass) = (class(4), class(3));
    let variable = Var::new(superclass, "size");
    let variables = 70_000;
    for (error, parts) in [
        (PlanError::TooMany { class, variables }, ["4", "70000"]),
        (
            PlanError::Twice {
                class,
                variable: variable.clone(),
            },
            ["4", "size of class 3"],
        ),
        (
            PlanError::Unknown {
                class,
                variable: variable.clone(),
            },
            ["4", "size of class 3"],
        ),
        (
            PlanError::StatedTwice { class, variable },
            ["4", "size of class 3"],
        ),
        (PlanError::KeyMoved { class }, ["4", "key"]),
        (PlanError::ClassTwice { class }, ["4", "twice"]),
        (PlanError::NoSuchClass { class }, ["4", "class table"]),
        (
            PlanError::NotBelow { class, superclass },
            ["class 4", "superclass class 3"],
        ),
        (
            PlanError::Apart {
                class,
                superclass,
                slot: 7,
            },
            ["superclass class 3", "slot 7"],
        ),
    ] {
        let text = error.to_string();
        for part in parts {
            assert!(text.contains(part), "{text}: {part}");
        }
    }
    // Who knows the classes' names gets these, and of the class's own variable the name alone.
    let named = |class: ClassIndex| ["Account", "Savings"][class.get() as usize - 3].to_string();
    for (declarer, text) in [
        (superclass, "Savings names size of Account twice"),
        (class, "Savings names size twice"),
    ] {
        let variable = Var::new(declarer, "size");
        let error = PlanError::Twice { class, variable };
        assert_eq!(error.sentence(named), text);
    }
}
