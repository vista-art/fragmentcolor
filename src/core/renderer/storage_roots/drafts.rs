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
    /// The buffers in the order the shaders asked for them. The renderer keeps the last one.
    pub drafts: Vec<Draft>,
    /// The draft each shader binds, in the order of their needs.
    pub bound: Vec<usize>,
}

impl Draft {
    /// Whether a shader that asks for `need` binds this buffer as it is.
    /// Declared types take only their own size. A runtime-sized array also takes
    /// the length a claim at least as strong as its own gave the buffer.
    fn fits(&self, need: &RootSize) -> bool {
        self.size == need.size || (self.leads(need) && self.size >= need.least)
    }

    /// Whether a runtime-sized array that asks for `need` takes its length from this buffer.
    fn leads(&self, need: &RootSize) -> bool {
        need.claims.sizing != Sizing::Declared && self.claims.sizing >= need.claims.sizing
    }

    /// The buffer for a shader that asks for `need`, which this one doesn't fit.
    ///
    /// A runtime-sized array gives the root another length. When its items lost
    /// to newer ones, it only needs room for the least it binds.
    fn follow(&self, need: &RootSize) -> Self {
        let resized = matches!(
            (self.claims.sizing, need.claims.sizing),
            (Sizing::Set(_), Sizing::Set(_)) | (Sizing::Unset, _)
        );
        let declared = need.claims.sizing == Sizing::Declared;
        let origin = match (declared, self.origin) {
            (true, _) | (false, Origin::New) => Origin::New,
            (false, Origin::Held | Origin::Resized) => Origin::Resized,
        };
        Self {
            size: match self.leads(need) {
                true => self.size.max(need.least),
                false => need.size,
            },
            claims: match declared {
                true => need.claims,
                false => self.claims.merge(need.claims),
            },
            origin,
            conflict: (!resized).then_some(self.size),
        }
    }
}

/// Plans the buffers of a storage root that the renderer holds with the size and the claims
/// in `held`, for shaders that ask for `needs`, in the order their passes run.
///
/// Shaders whose sizes agree bind one buffer, whichever of them comes first.
/// Declared types of another size take a buffer of their own.
pub(super) fn plan(held: Option<(u64, Claims)>, needs: &[RootSize]) -> Plan {
    let first = |need: &RootSize| Draft {
        size: need.size,
        claims: need.claims,
        origin: Origin::New,
        conflict: None,
    };
    let mut drafts: Vec<Draft> = held
        .map(|(size, claims)| Draft {
            size,
            claims,
            origin: Origin::Held,
            conflict: None,
        })
        .into_iter()
        .collect();
    for need in needs {
        match drafts.last_mut() {
            Some(last) if last.fits(need) => last.claims = last.claims.merge(need.claims),
            Some(last) => {
                let next = last.follow(need);
                drafts.push(next);
            }
            None => drafts.push(first(need)),
        }
    }
    // Newer bytes can fill less than a shader before them binds at least.
    for need in needs {
        if let Some(last) = drafts.last()
            && last.leads(need)
            && !last.fits(need)
        {
            let next = last.follow(need);
            drafts.push(next);
        }
    }
    let bind = |need: &RootSize| {
        let fitting = drafts.iter().rposition(|draft| draft.fits(need));
        fitting.unwrap_or(drafts.len().saturating_sub(1))
    };
    let bound: Vec<usize> = needs.iter().map(bind).collect();
    // A buffer holds what it came with and what the shaders that bind it bring.
    let base = held.map_or(Claims::default(), |(_, claims)| claims);
    for draft in &mut drafts {
        draft.claims = match draft.origin {
            Origin::Held | Origin::Resized => base,
            Origin::New => Claims::default(),
        };
    }
    for (need, index) in needs.iter().zip(&bound) {
        if let Some(draft) = drafts.get_mut(*index) {
            draft.claims = draft.claims.merge(need.claims);
        }
    }
    Plan { drafts, bound }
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

    /// The size and the origin of the buffer each shader binds, and of the one the renderer keeps.
    fn sizes(held: Option<RootSize>, needs: &[RootSize]) -> (Vec<(u64, Origin)>, u64) {
        let plan = plan(held.map(|held| (held.size, held.claims)), needs);
        let bound = plan.bound.iter().map(|index| plan.drafts[*index]);
        let kept = plan.drafts.last().expect("a draft").size;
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
        let plan = plan(Some((16, fixed.claims)), &[fixed, set]);
        assert_eq!(plan.drafts[1].conflict, Some(16));

        let (bound, kept) = sizes(None, &[declared(16), declared(32), declared(16)]);
        assert_eq!(
            bound,
            [(16, Origin::New), (32, Origin::New), (16, Origin::New)]
        );
        assert_eq!(kept, 16);
    }

    // Story: equal sizes share a buffer, whose claims are the newest of each shader's.
    #[test]
    fn a_buffer_holds_the_newest_claims() {
        let plan = plan(None, &[declared(16), open(16, 4, 5), open(16, 4, 2)]);
        assert_eq!(plan.bound, [0, 0, 0]);
        assert_eq!(plan.drafts[0].claims.sizing, Sizing::Set(Place::at(5)));
    }
}
