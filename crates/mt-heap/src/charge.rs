//! The heap's commit charge held within its ceiling on Windows' reservation arm (ADR-034 C.6;
//! the administrator's decisions D124 and D125; slice WS-RC4): the arithmetic, compiled and tested
//! on every platform, which the arm's two checks run inside a collection's pause.
//!
//! **The charge** is the heap's, ADR-032 E.8's unit with ADR-034 C.1's side tables: the words
//! both semispaces' reservations have committed and the words the side tables' reservations have
//! committed. Windows charges a committed page whether or not it is touched, so a semispace whose
//! copy committed ahead of what it carved (`gc_par`'s `copy_bound`: a copy chunk for every attempt
//! label), or whose carve committed its 16 MiB step, holds commit the touched marks never count.
//! Off the arm a page is charged when it is touched, and the marks bound the heap already (B.2,
//! E.8): nothing here runs there.
//!
//! **Two checks**, each a compare while the heap is below its ceiling:
//!
//! - [`copy_cuts`], at a copy's commit ahead — where the peak is reached, the to-space committed
//!   for the copy while the from-space still holds its carved words —: the to-space above the
//!   copy's bound and the from-space above its bump pointer give back what passes the ceiling, and
//!   the commit ahead stops at the room left under it (D125: "Cap it"); the copy commits past it
//!   on demand, as it does past its bound.
//! - [`cuts`], at the rule step: the *planned* charge — what the heap holds and will commit before
//!   its next collection: the active semispace up to its threshold's index and the round's request,
//!   the idle one's planned touch ahead, the side tables' share — is brought within the ceiling by
//!   giving back only the excess, from the top down, the cheapest pages first ([`cuts`]' rungs).
//!
//! Between pauses nothing passes what the rule step counted: a carve's commit step stops at the
//! carve's limit (`mt_platform::Reservation::carve`), and the touch ahead is planned within it.

/// Words of a page as a decommit counts them: 4 KiB, Windows' page on x86-64 and ARM64
/// (`Reservation::decommit_from` keeps the page that holds the word it is given).
pub(crate) const PAGE_WORDS: usize = 4096 / 8;

/// `words` rounded up to a whole page: what a decommit from `words` keeps.
fn page_up(words: usize) -> usize {
    words.div_ceil(PAGE_WORDS).saturating_mul(PAGE_WORDS)
}

/// `words` rounded down to a whole page.
fn page_down(words: usize) -> usize {
    words / PAGE_WORDS * PAGE_WORDS
}

/// One semispace as the rule step's ladder reads it ([`cuts`]), in words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Semispace {
    /// Its committed words.
    pub(crate) committed: usize,
    /// Its marks: the larger of what it has had touched and what is planned to be touched ahead
    /// (`RuleState`'s `touched` and `touch_planned`). Committed words above them were never
    /// touched.
    pub(crate) marked: usize,
    /// What it will commit before the next collection: the active semispace's threshold index
    /// and the round's request, the idle one's planned touch ahead.
    pub(crate) need: usize,
    /// The words below which nothing is given back: its bump pointer — the active one's with the
    /// round's request, which its leader carves at the top after the rule step (ADR-034 C.5's n8).
    pub(crate) floor: usize,
    /// The threshold's index with the next copy's tails (`rule_after`'s `keep`): the most the next
    /// copy writes into the idle semispace, or the mutators carve of the active one.
    pub(crate) keep: usize,
}

impl Semispace {
    /// Its part of the planned charge: what it holds, or what it will commit, whichever is more.
    fn planned(&self) -> usize {
        self.committed.max(self.need)
    }
}

/// What the rule step's ladder gives back ([`cuts`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Cuts {
    /// For the idle semispace and the active one, in that order, the word from which every
    /// committed page is given back (`Space::give_back` on the arm), `None` for no call.
    pub(crate) from: [Option<usize>; 2],
    /// The idle semispace's planned touch ahead lowered to these words, where the ladder's third
    /// rung cut below it.
    pub(crate) idle_touch: Option<usize>,
    /// The planned charge after the cuts: at most the ceiling, unless the heap's own need passes
    /// it (the active semispace's need and floor, the side tables).
    pub(crate) planned: usize,
}

/// The planned charge of `spaces` — the idle semispace and the active one — and `side` words of
/// the side tables.
pub(crate) fn planned(spaces: [Semispace; 2], side: usize) -> usize {
    spaces[0]
        .planned()
        .saturating_add(spaces[1].planned())
        .saturating_add(side)
}

/// The ladder of the rule step (ADR-034 C.6): where the planned charge of `spaces` — the idle
/// semispace, then the active one — and `side` words of the side tables (committed or planned,
/// whichever is more; none where the pause gives them back) passes `ceiling`, the excess, and only
/// the excess, is given back from the top of each range down, rung by rung, the idle semispace
/// before the active one in each, at whole pages:
///
/// 1. **commit no mark counts** — pages committed and never touched, the commit ahead's leftover
///    tails and the carve's step: above a semispace's marks and its need;
/// 2. **touched pages nothing uses before the next collection** (ADR-032 E.3's target, brought
///    into the pause): above the marks' part below `keep` and the need;
/// 3. **touched pages used again**: the idle semispace down to its bump pointer, its planned touch
///    clipped with it, then the active one down to its need — the next copy, the touch ahead or
///    the mutators pay first touch on what they reach again.
///
/// Never below a semispace's floor, nor the active one's need, nor the side tables: C′ budgets
/// them (C.1). A heap within its ceiling gets no cut at all, so its pause makes no call (D124:
/// "so that a pause below it pays nothing extra"). Each semispace gets at most one cut, the lowest
/// of its rungs': a single give-back from there gives back what the rungs would one by one.
pub(crate) fn cuts(spaces: [Semispace; 2], side: usize, ceiling: usize) -> Cuts {
    let mut now = spaces;
    let mut cuts = Cuts {
        planned: planned(now, side),
        ..Cuts::default()
    };
    for rung in 1..=3 {
        for k in 0..2 {
            let excess = cuts.planned.saturating_sub(ceiling);
            if excess == 0 {
                return cuts;
            }
            let space = now[k];
            let line = match rung {
                1 => space.marked.max(space.need),
                2 => space.marked.min(space.keep).max(space.need),
                _ if k == 0 => 0,
                _ => space.need,
            }
            .max(space.floor);
            let before = space.planned();
            // As high as the excess allows, at a whole page, never below the line.
            let from = page_down(before.saturating_sub(excess)).max(line);
            if from >= before {
                continue;
            }
            let mut next = space;
            next.committed = space.committed.min(page_up(from));
            if rung == 3 && k == 0 {
                next.need = space.need.min(from);
            }
            if next.planned() >= before {
                continue;
            }
            if next.committed < space.committed {
                cuts.from[k] = Some(cuts.from[k].map_or(from, |f| f.min(from)));
            }
            if next.need < space.need {
                cuts.idle_touch = Some(next.need);
            }
            now[k] = next;
            cuts.planned = planned(now, side);
        }
    }
    cuts
}

/// A copy's two semispaces as its commit ahead reads them ([`copy_cuts`]), in words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CopySpaces {
    /// The from-space's committed words.
    pub(crate) from_committed: usize,
    /// The from-space's carved words, its bump pointer: what the copy reads.
    pub(crate) from_top: usize,
    /// The to-space's committed words.
    pub(crate) to_committed: usize,
    /// The copy's bound (`gc_par`'s `copy_bound`, at most the to-space's reservation): what it
    /// commits ahead without a ceiling.
    pub(crate) bound: usize,
}

/// What a copy's commit ahead gives back first, and where it stops ([`copy_cuts`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CopyCuts {
    /// For the to-space and the from-space, in that order, the word from which every committed
    /// page is given back, `None` for no call.
    pub(crate) from: [Option<usize>; 2],
    /// The words up to which the copy commits its to-space ahead at most: the room the from-space
    /// and the side tables leave under the ceiling, or what the to-space holds already, whichever
    /// is more (D125); the copy commits past it on demand.
    pub(crate) cap: usize,
    /// The charge as the check found it, before its cuts: for the pause's record.
    pub(crate) seen: usize,
}

/// The check at a copy's commit ahead (ADR-034 C.6; D125, "Cap it"): where the from-space's
/// commit, the to-space's commit or the copy's bound, whichever is more, and `side` words of the
/// side tables pass `ceiling`, the excess is given back — the to-space above the copy's bound
/// first, its commit this copy does not use, then the from-space above its bump pointer, which
/// the copy does not read —, at whole pages, and the commit ahead is capped at the room left.
/// Below the ceiling: no cut, and the cap the copy's bound or more, so that the commit ahead is
/// today's.
pub(crate) fn copy_cuts(spaces: CopySpaces, side: usize, ceiling: usize) -> CopyCuts {
    let CopySpaces {
        mut from_committed,
        from_top,
        mut to_committed,
        bound,
    } = spaces;
    let charge = |from: usize, to: usize| from.saturating_add(to.max(bound)).saturating_add(side);
    let seen = from_committed
        .saturating_add(to_committed)
        .saturating_add(side);
    let mut cuts = CopyCuts {
        seen,
        ..CopyCuts::default()
    };
    // The to-space above the bound, then the from-space above its top.
    let excess = charge(from_committed, to_committed).saturating_sub(ceiling);
    if excess > 0 && to_committed > page_up(bound) {
        let from = page_down(to_committed.saturating_sub(excess)).max(bound);
        if page_up(from) < to_committed {
            cuts.from[0] = Some(from);
            to_committed = page_up(from);
        }
    }
    let excess = charge(from_committed, to_committed).saturating_sub(ceiling);
    if excess > 0 && from_committed > page_up(from_top) {
        let from = page_down(from_committed.saturating_sub(excess)).max(from_top);
        if page_up(from) < from_committed {
            cuts.from[1] = Some(from);
            from_committed = page_up(from);
        }
    }
    let room = ceiling.saturating_sub(from_committed.saturating_add(side));
    cuts.cap = if charge(from_committed, to_committed) <= ceiling {
        usize::MAX
    } else {
        room.max(to_committed)
    };
    cuts
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: usize = PAGE_WORDS;

    fn space(committed: usize, marked: usize, need: usize, floor: usize) -> Semispace {
        Semispace {
            committed,
            marked,
            need,
            floor,
            keep: need + 100 * P,
        }
    }

    /// ADR-034 C.6 (D124: "so that a pause below it pays nothing extra"): a planned charge within
    /// the ceiling gets no cut, however much commit lies above the marks.
    #[test]
    fn below_the_ceiling_the_ladder_cuts_nothing() {
        let idle = space(400 * P, 100 * P, 50 * P, 0);
        let active = space(500 * P, 200 * P, 300 * P, 200 * P);
        let cuts = cuts([idle, active], 10 * P, 910 * P);
        assert_eq!(cuts.from, [None, None]);
        assert_eq!(cuts.idle_touch, None);
        assert_eq!(cuts.planned, 910 * P);
        // The active semispace counts at its need where it has committed less.
        let active = space(100 * P, 100 * P, 300 * P, 100 * P);
        assert_eq!(super::cuts([idle, active], 0, 700 * P).planned, 700 * P);
    }

    /// The excess alone, from the top down: a small excess takes a part of the idle semispace's
    /// commit above its marks, and nothing more.
    #[test]
    fn the_ladder_gives_back_the_excess_alone_from_the_top_down() {
        let idle = space(400 * P, 100 * P, 50 * P, 0);
        let active = space(500 * P, 200 * P, 300 * P, 200 * P);
        let cuts = cuts([idle, active], 0, 860 * P);
        assert_eq!(cuts.from, [Some(360 * P), None]);
        assert_eq!(cuts.planned, 860 * P);
        assert_eq!(cuts.idle_touch, None);
    }

    /// Rung 1 before rung 2 before rung 3, the idle semispace before the active one in each.
    #[test]
    fn the_ladder_takes_the_cheapest_pages_first() {
        // Commit above the marks in both: the idle one's is taken whole first, then the active
        // one's as far as the excess asks.
        let idle = space(400 * P, 100 * P, 50 * P, 0);
        let active = space(500 * P, 350 * P, 300 * P, 200 * P);
        let cut = cuts([idle, active], 0, 500 * P);
        assert_eq!(cut.from, [Some(100 * P), Some(400 * P)]);
        assert_eq!(cut.planned, 500 * P);
        // Rung 1 not enough: rung 2 cuts the idle semispace's touched pages above `keep`.
        let idle = Semispace {
            committed: 400 * P,
            marked: 400 * P,
            need: 50 * P,
            floor: 0,
            keep: 250 * P,
        };
        let active = space(300 * P, 300 * P, 300 * P, 200 * P);
        let cut = cuts([idle, active], 0, 600 * P);
        assert_eq!(cut.from, [Some(300 * P), None], "rung 2 down to the excess");
        let cut = cuts([idle, active], 0, 500 * P);
        assert_eq!(cut.from, [Some(200 * P), None], "rung 3 below keep");
        assert_eq!(cut.idle_touch, None, "the planned touch kept");
        // Rung 2's line is the marks' part below `keep` (WS-RC4's review, m3): the active
        // semispace's touched pages above its `keep` go at rung 2, before rung 3 touches the idle
        // one's planned touch; with the marks whole as the line, rung 3 would cut the idle one.
        let idle_planned = Semispace {
            committed: 300 * P,
            marked: 300 * P,
            need: 300 * P,
            floor: 0,
            keep: 500 * P,
        };
        let active_kept = Semispace {
            committed: 500 * P,
            marked: 500 * P,
            need: 300 * P,
            floor: 200 * P,
            keep: 350 * P,
        };
        let cut = cuts([idle_planned, active_kept], 0, 700 * P);
        assert_eq!(
            cut.from,
            [None, Some(400 * P)],
            "rung 2 on the active semispace"
        );
        assert_eq!((cut.idle_touch, cut.planned), (None, 700 * P));
        // Rung 3 clips the idle semispace's planned touch where it cuts below it.
        let cut = cuts([idle, active], 0, 320 * P);
        assert_eq!(cut.from, [Some(20 * P), None]);
        assert_eq!(cut.idle_touch, Some(20 * P));
        assert_eq!(cut.planned, 320 * P);
    }

    /// The active semispace is never cut below its need or its floor, and the side tables never:
    /// where they alone pass the ceiling the ladder answers that need, the idle semispace given
    /// back whole (m6 below 1 GiB under `never`, C.4's copy past the ceiling).
    #[test]
    fn the_heaps_own_need_is_never_cut() {
        let idle = space(300 * P, 300 * P, 20 * P, 0);
        let active = space(700 * P, 700 * P, 600 * P, 650 * P);
        let cut = cuts([idle, active], 30 * P, 600 * P);
        assert_eq!(cut.from, [Some(0), Some(650 * P)]);
        assert_eq!(cut.idle_touch, Some(0));
        assert_eq!(
            cut.planned,
            680 * P,
            "the active semispace's floor and the side tables"
        );
    }

    /// Cuts at whole pages: a decommit keeps the page that holds its first word, so a cut lies at
    /// a page or at a line, and the planned charge it reports counts the page kept.
    #[test]
    fn the_cuts_lie_at_whole_pages() {
        let idle = space(400 * P, 10 * P + 7, 3, 0);
        let active = space(500 * P, 500 * P, 500 * P, 500 * P);
        let cut = cuts([idle, active], 0, 900 * P - 5);
        assert_eq!(cut.from, [Some(399 * P), None]);
        assert_eq!(cut.planned, 899 * P);
        // The page that holds an unaligned line stays committed, so a cut there leaves an excess,
        // which the next rung takes at a whole page.
        let cut = cuts([idle, active], 0, 510 * P + 100);
        assert_eq!(cut.from, [Some(10 * P), None]);
        assert_eq!((cut.planned, cut.idle_touch), (510 * P, None));
    }

    /// The check at a copy's commit ahead (D125): below the ceiling no cut and no cap; past it,
    /// the to-space above the bound, then the from-space above its top, then the cap at the room.
    #[test]
    fn a_copys_commit_ahead_stays_within_the_room() {
        let spaces = CopySpaces {
            from_committed: 300 * P,
            from_top: 250 * P,
            to_committed: 100 * P,
            bound: 400 * P,
        };
        let below = copy_cuts(spaces, 10 * P, 710 * P);
        assert_eq!((below.from, below.cap), ([None, None], usize::MAX));
        assert_eq!(below.seen, 410 * P);
        // m6's shape: the commit ahead would pass the ceiling. The from-space's step above its top
        // goes first (the to-space holds nothing above the bound), then the cap.
        let past = copy_cuts(spaces, 10 * P, 600 * P);
        assert_eq!(past.from, [None, Some(250 * P)]);
        assert_eq!(
            past.cap,
            340 * P,
            "the room the from-space and the tables leave"
        );
        // A to-space committed past the bound gives that back first.
        let spaces = CopySpaces {
            to_committed: 500 * P,
            ..spaces
        };
        let past = copy_cuts(spaces, 0, 750 * P);
        assert_eq!(past.from, [Some(450 * P), None]);
        assert_eq!(past.cap, usize::MAX, "within the ceiling after the cut");
        let past = copy_cuts(spaces, 0, 600 * P);
        assert_eq!(past.from, [Some(400 * P), Some(250 * P)]);
        assert_eq!(past.cap, 400 * P, "what the to-space holds, past the room");
    }
}
