//! Decides which buffers one storage root takes in a render,
//! from the one the renderer holds and what each shader asks for.

use crate::core::{Claims, RootSize, Sizing};

/// A buffer for a storage root, before the renderer creates or fills it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Draft {
    pub size: u64,
    /// The newest bytes the buffer holds once the shaders that bind it filled it.
    pub claims: Claims,
    pub origin: Origin,
    /// The size another shader asked for, when this buffer takes the place of one that conflicts.
    pub conflict: Option<u64>,
}

/// Where a drafted buffer comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Origin {
    /// The renderer holds it.
    Held,
    /// A new one that carries on with what the held one has, at another length.
    Resized,
    /// A new one that starts with zeros.
    New,
}

/// The buffers one storage root takes in a render.
#[derive(Debug, PartialEq)]
pub(super) struct Plan {
    /// The buffers, each bound by one shader at least.
    pub drafts: Vec<Draft>,
    /// The draft each shader binds, in the order of their needs.
    pub bound: Vec<usize>,
    /// The draft the renderer holds from this render on.
    pub kept: usize,
}

/// Plans the buffers of a storage root that the renderer holds with the size and the claims
/// in `held`, for shaders that ask for `needs`, in the order their passes run.
///
/// Every runtime-sized array binds one buffer, whatever the order of the passes, and the
/// renderer keeps it. Declared types bind it too when their size agrees.
/// Each other declared size takes a buffer of its own.
pub(super) fn plan(held: Option<(u64, Claims)>, needs: &[RootSize]) -> Plan {
    let base = held.map_or(Claims::default(), |(_, claims)| claims);
    let draft = |size: u64, origin: Origin, conflict: Option<u64>| Draft {
        size,
        claims: match origin {
            Origin::Held | Origin::Resized => base,
            Origin::New => Claims::default(),
        },
        origin,
        conflict,
    };
    let holds = |size: u64| held.is_some_and(|(held, _)| held == size);
    let mut drafts = Vec::new();
    let open = size_open(held, needs);
    if let Some(size) = open {
        let origin = match held {
            Some(_) if holds(size) => Origin::Held,
            Some(_) => Origin::Resized,
            None => Origin::New,
        };
        drafts.push(draft(size, origin, None));
    }
    let mut bound = Vec::with_capacity(needs.len());
    for need in needs {
        let declared = need.claims.sizing == Sizing::Declared;
        let agreeing = drafts.iter().position(|draft: &Draft| match declared {
            true => draft.size == need.size,
            false => true,
        });
        let index = agreeing.unwrap_or(drafts.len());
        if agreeing.is_none() {
            // A buffer whose size nobody asked for is no conflict.
            let asked = held.filter(|(_, claims)| claims.sizing != Sizing::Unset);
            let other = drafts.first().map(|draft| draft.size);
            drafts.push(match holds(need.size) {
                true => draft(need.size, Origin::Held, None),
                false => draft(
                    need.size,
                    Origin::New,
                    other.or(asked.map(|(size, _)| size)),
                ),
            });
        }
        if let Some(draft) = drafts.get_mut(index) {
            draft.claims = draft.claims.merge(need.claims);
        }
        bound.push(index);
    }
    let kept = match open {
        Some(_) => 0,
        None => bound.last().copied().unwrap_or_default(),
    };
    Plan {
        drafts,
        bound,
        kept,
    }
}

/// The size of the buffer the runtime-sized arrays among `needs` share,
/// or `None` when every shader declares its size.
///
/// The latest bytes decide it, in this render or in the buffer the renderer `held`. An array
/// nobody set takes the size another shader declares, then the size of that buffer.
/// It is never less than any of the shaders binds at least.
fn size_open(held: Option<(u64, Claims)>, needs: &[RootSize]) -> Option<u64> {
    let is_open = |need: &&RootSize| need.claims.sizing != Sizing::Declared;
    let strongest = needs
        .iter()
        .filter(is_open)
        .max_by_key(|need| need.claims.sizing)?;
    let least = needs.iter().filter(is_open).map(|need| need.least).max()?;
    let taken = held.map_or(Sizing::Unset, |(_, claims)| claims.sizing);
    let declared = needs.iter().rfind(|need| !is_open(need));
    let size = match (strongest.claims.sizing, taken) {
        (Sizing::Set(new), Sizing::Set(old)) if new > old => strongest.size,
        (Sizing::Set(_), Sizing::Unset | Sizing::Declared) => strongest.size,
        (_, Sizing::Set(_)) => held.map_or(strongest.size, |(size, _)| size),
        _ => declared
            .map(|need| need.size)
            .or(held.map(|(size, _)| size))
            .unwrap_or(strongest.size),
    };
    Some(size.max(least))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::Place;

    /// What a shader that declares `size` bytes asks for.
    fn declared(size: u64) -> RootSize {
        need(size, size, Sizing::Declared)
    }

    /// What a shader asks for whose array was set at `place`, or never when it is 0.
    fn open(size: u64, least: u64, place: u64) -> RootSize {
        let sizing = match place {
            0 => Sizing::Unset,
            place => Sizing::Set(Place::at(place)),
        };
        need(size, least, sizing)
    }

    fn need(size: u64, least: u64, sizing: Sizing) -> RootSize {
        let claims = Claims {
            sizing,
            ..Claims::default()
        };
        RootSize {
            size,
            least,
            claims,
        }
    }

    /// The size and the origin of the buffer each shader binds, and the size the renderer keeps.
    fn sizes(held: Option<RootSize>, needs: &[RootSize]) -> (Vec<(u64, Origin)>, u64) {
        let plan = plan(held.map(|held| (held.size, held.claims)), needs);
        let bound = plan.bound.iter().map(|index| plan.drafts[*index]);
        let kept = plan.drafts[plan.kept].size;
        (
            bound.map(|draft| (draft.size, draft.origin)).collect(),
            kept,
        )
    }

    // Story: the latest bytes give the root its length, whichever shader comes first,
    // and a shader that never set the array follows.
    #[test]
    fn the_latest_length_serves_every_shader() {
        let [older, newer, unset] = [open(40, 4, 1), open(8, 4, 2), open(4, 4, 0)];
        for needs in [
            [older, newer, unset],
            [newer, unset, older],
            [unset, older, newer],
        ] {
            let (bound, kept) = sizes(None, &needs);
            assert_eq!(kept, 8, "{needs:?}");
            assert!(bound.iter().all(|(size, _)| *size == 8), "{bound:?}");
            let (bound, _) = sizes(Some(open(40, 4, 1)), &needs);
            assert!(
                bound.iter().all(|draft| *draft == (8, Origin::Resized)),
                "{bound:?}"
            );
        }
        let (bound, _) = sizes(Some(newer), &[older, unset]);
        assert_eq!(bound, [(8, Origin::Held); 2], "nothing new to size");
    }

    // Story: a shader with wider items binds more than the newest bytes fill,
    // so the buffer grows to its least size and stays there.
    #[test]
    fn the_buffer_grows_to_the_least_every_shader_binds() {
        let (wide, narrow) = (open(160, 16, 1), open(4, 4, 2));
        for needs in [[wide, narrow], [narrow, wide]] {
            let (bound, kept) = sizes(None, &needs);
            assert_eq!((bound.len(), kept), (2, 16));
            assert!(bound.iter().all(|(size, _)| *size == 16), "{bound:?}");
            let grown = need(16, 4, Sizing::Set(Place::at(2)));
            let (bound, _) = sizes(Some(grown), &needs);
            assert_eq!(bound, [(16, Origin::Held); 2], "the next render keeps it");
        }
    }

    // Story: an open array takes the length another shader declares until bytes give it
    // another one. Then each keeps a buffer of its own size, and the draft says they conflict.
    #[test]
    fn declared_sizes_keep_their_own_buffer() {
        let (fixed, unset, set) = (declared(16), open(4, 4, 0), open(24, 4, 3));
        let (bound, kept) = sizes(None, &[unset, fixed]);
        assert_eq!((bound, kept), (vec![(16, Origin::New); 2], 16));

        let (bound, kept) = sizes(Some(fixed), &[fixed, set]);
        assert_eq!(bound, [(16, Origin::Held), (24, Origin::Resized)]);
        assert_eq!(kept, 24);
        let plan = plan(Some((24, set.claims)), &[fixed, set]);
        assert_eq!(plan.drafts[plan.bound[0]].conflict, Some(24));
        assert_eq!(plan.drafts[plan.bound[1]].origin, Origin::Held);

        let (bound, kept) = sizes(None, &[declared(16), declared(32), declared(16)]);
        assert_eq!(
            bound,
            [(16, Origin::New), (32, Origin::New), (16, Origin::New)]
        );
        assert_eq!(kept, 16);
    }

    // Story: the shaders that leave the length open bind the latest bytes in every order of the
    // passes, also when a shader that declares another size comes after them.
    #[test]
    fn a_declared_size_never_redirects_an_open_array() {
        let needs = [open(16, 4, 1), open(24, 4, 2), open(4, 4, 0), declared(16)];
        for turn in 0..needs.len() {
            let mut order = needs;
            order.rotate_left(turn);
            for held in [
                None,
                Some(open(24, 4, 2)),
                Some(declared(16)),
                Some(open(4, 4, 0)),
            ] {
                let (bound, kept) = sizes(held, &order);
                assert_eq!(kept, 24, "{held:?} {order:?}");
                for (need, (size, _)) in order.iter().zip(bound) {
                    let expected = match need.claims.sizing {
                        Sizing::Declared => 16,
                        _ => 24,
                    };
                    assert_eq!(size, expected, "{held:?} {order:?}");
                }
            }
        }
    }

    // Story: every render of up to three shaders, over every buffer the renderer can hold, keeps
    // the rules. Each shader binds a buffer it fits, a buffer holds no claim that nobody can
    // upload, the open arrays share one, and the next render finds it as it was left.
    #[test]
    fn every_small_render_keeps_the_rules() {
        let mut kinds: Vec<RootSize> = [4, 8, 16, 24].map(declared).to_vec();
        for least in [4, 16] {
            kinds.push(open(least, least, 0));
            for size in [4, 8, 16, 24].into_iter().filter(|size| *size >= least) {
                kinds.extend([1, 2, 3].map(|place| open(size, least, place)));
            }
        }
        let is_open = |need: &RootSize| need.claims.sizing != Sizing::Declared;
        let check = |held: Option<RootSize>, needs: &[RootSize]| {
            let held = held.map(|held| (held.size, held.claims));
            let plan = plan(held, needs);
            let kept = plan.drafts[plan.kept];
            for (need, index) in needs.iter().zip(&plan.bound) {
                let draft = plan.drafts[*index];
                match is_open(need) {
                    true => {
                        assert_eq!(*index, plan.kept, "{held:?} {needs:?}");
                        assert!(draft.size >= need.least, "{held:?} {needs:?}");
                    }
                    false => assert_eq!(draft.size, need.size, "{held:?} {needs:?}"),
                }
            }
            for (index, draft) in plan.drafts.iter().enumerate() {
                let mut users = needs.iter().zip(&plan.bound);
                let brought = users.any(|(need, bound)| {
                    *bound == index && need.claims.sizing == draft.claims.sizing
                });
                let came = draft.origin != Origin::New
                    && held.is_some_and(|(_, claims)| claims.sizing == draft.claims.sizing);
                assert!(brought || came, "{held:?} {needs:?}");
            }
            // The same render again takes the buffer as it is, for every shader that kept it.
            let again = super::plan(Some((kept.size, kept.claims)), needs);
            let same = again.drafts[again.kept];
            assert_eq!(same.size, kept.size, "{held:?} {needs:?}");
            assert_eq!(same.origin, Origin::Held, "{held:?} {needs:?}");
        };
        for held in kinds.iter().copied().map(Some).chain([None]) {
            for one in &kinds {
                check(held, &[*one]);
                for two in &kinds {
                    check(held, &[*one, *two]);
                    for three in &kinds {
                        check(held, &[*one, *two, *three]);
                    }
                }
            }
        }
    }

    // Story: equal sizes share a buffer, whose claims are the newest of each shader's.
    #[test]
    fn a_buffer_holds_the_newest_claims() {
        let plan = plan(None, &[declared(16), open(16, 4, 5), open(16, 4, 2)]);
        assert_eq!(plan.bound, [0, 0, 0]);
        assert_eq!(plan.drafts[0].claims.sizing, Sizing::Set(Place::at(5)));
    }
}
