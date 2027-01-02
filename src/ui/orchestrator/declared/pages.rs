//! The pages an extension's surfaces open: what a press may open, what the
//! person is told before and after, and the sites each engine may link to.
//!
//! A link is a thing drawn like any other, so what it opens can change under
//! the pointer or the keys: a press opens only the address the frame has
//! been showing there for as long as it takes to read.

use uze_application::SiteRefused;
use uze_contract::WebAddress;
use uze_extensions::contract::Opening;
use uze_extensions::declared::{DeclaredExtension, Page, RELAYOUT_GUARD};
use uze_extensions::view::NodeAct;

use super::*;
use crate::ui::extension_view::page::{NamedPage, address_within};
use crate::ui::orchestrator::reads::PageResolution;
use crate::ui::worker::PageAnswer;
use uze_platform::desktop::WebPage;

/// How long after the last press on an address, or of a key that opened one,
/// another is the same press still held, in a terminal that reports no
/// repeats.
const SAME_PRESS: Duration = Duration::from_secs(1);

/// The columns a toast's second line has beside its offer.
const TOLD_IN: usize = 44;

/// What the last frames drew that opens a page, and the one being opened.
#[derive(Debug, Default)]
pub(in crate::ui::orchestrator) struct Pages {
    /// The clock every engine is told, as of the last pass.
    now: Option<Instant>,
    drawn: Vec<Drawn>,
    keyed: Vec<Keyed>,
    /// What the keys would open were each row drawn the chosen one.
    rows: Vec<RowKeyed>,
    /// The rows the last frame drew the keys on.
    drawn_on: Vec<KeysOn>,
    /// The rows that the keys act on because the person moved there.
    by_hand: Vec<KeysOn>,
    opening: Vec<Underway>,
    /// The key going down now, when it is one.
    key: Option<uze_keys::Chord>,
    /// The key that last opened a page, while it keeps arriving.
    held: Option<(uze_keys::Chord, Instant)>,
    /// The surface beside which a page is named in the frame being drawn,
    /// and in the last one.
    telling: std::cell::Cell<Option<SlotId>>,
    told: Option<SlotId>,
    /// The page a question was about in the frame being drawn, and in the
    /// last one.
    asking: std::cell::RefCell<Option<PageAskedOf>>,
    asked_of: Option<PageAskedOf>,
    /// What a toast's `Copy` copies, by the number its hit carries.
    offered: Vec<(u64, String)>,
    last_offer: u64,
    /// Every address handed to be opened, for a test to read.
    #[cfg(test)]
    pub(in crate::ui::orchestrator) asked: Vec<String>,
}

/// A target the last frame drew that opens a page.
#[derive(Debug)]
struct Drawn {
    slot: SlotId,
    rect: Rect,
    page: Page,
    /// When the person could first see it there; `None` until the clock is
    /// told after the frame that drew it.
    since: Option<Instant>,
}

/// The page a key would open on a surface the last frame drew, whether or
/// not something drawn there shows it.
#[derive(Debug)]
struct Keyed {
    slot: SlotId,
    key: PageKey,
    address: WebAddress,
    since: Option<Instant>,
}

/// The page an action's key would open on a row the last frame drew, chosen
/// or not.
#[derive(Debug)]
struct RowKeyed {
    slot: SlotId,
    row: usize,
    action: String,
    address: WebAddress,
    since: Option<Instant>,
}

/// The row that a key acts on, on the surface in `slot`. An action's key
/// acts on the surface's first list, Enter on the one the keys were last on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::ui::orchestrator) struct KeysOn {
    slot: SlotId,
    enter: bool,
    node: usize,
    row: usize,
}

impl KeysOn {
    fn hit(self) -> ViewHit {
        ViewHit::Node {
            node: self.node,
            act: NodeAct::Row(self.row),
        }
    }
}

/// A key that may open a page of the surface it is pressed on.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::ui::orchestrator) enum PageKey {
    Enter,
    /// The one of an action, by the action's id.
    Of(String),
}

/// The page a question asks about, and whether its address was all there to
/// be read.
#[derive(Debug)]
struct PageAskedOf {
    address: WebAddress,
    whole: bool,
}

/// An address pressed lately.
#[derive(Debug)]
struct Underway {
    address: WebAddress,
    last: Instant,
    /// Whether its opener has yet to answer.
    out: bool,
}

/// How what opens a page was reached.
#[derive(Clone, Debug)]
pub(in crate::ui::orchestrator) enum Reached {
    /// By the pointer, on this.
    At(ViewHit),
    By(PageKey),
    /// By the answer to the question that stood there.
    Answered,
}

/// A page to open, once the operator's record says it may.
#[derive(Debug)]
pub(in crate::ui::orchestrator) struct PageAsked {
    pub(in crate::ui::orchestrator) identity: ExtensionIdentity,
    pub(in crate::ui::orchestrator) place: PathBuf,
    pub(in crate::ui::orchestrator) opening: Opening,
}

/// The page the host names beside the surface in `slot`.
pub(in crate::ui::orchestrator) struct PageNamed {
    pub(in crate::ui::orchestrator) slot: SlotId,
    pub(in crate::ui::orchestrator) address: WebAddress,
}

impl Drawn {
    fn settled(&self, now: Instant) -> bool {
        settled(self.since, now)
    }
}

/// Whether what was first seen at `since` has been seen for long enough to
/// be read.
fn settled(since: Option<Instant>, now: Instant) -> bool {
    since.is_some_and(|since| now.saturating_duration_since(since) >= RELAYOUT_GUARD)
}

impl Pages {
    /// The clock every engine is told, once a turn.
    pub(in crate::ui::orchestrator) fn pass(&mut self, now: Instant) {
        self.now = Some(now);
        for since in self.sinces() {
            since.get_or_insert(now);
        }
    }

    fn sinces(&mut self) -> impl Iterator<Item = &mut Option<Instant>> {
        let drawn = self.drawn.iter_mut().map(|drawn| &mut drawn.since);
        drawn
            .chain(self.keyed.iter_mut().map(|keyed| &mut keyed.since))
            .chain(self.rows.iter_mut().map(|row| &mut row.since))
    }

    /// Notes the key going down, or that what goes down is none: another
    /// than the one that opened a page ends that one's being held.
    pub(in crate::ui::orchestrator) fn goes_down(&mut self, key: Option<uze_keys::Chord>) {
        let now = self.now.unwrap_or_else(Instant::now);
        self.key = key;
        self.held = self.held.filter(|(held, last)| {
            Some(*held) == key && now.saturating_duration_since(*last) < SAME_PRESS
        });
        if let Some((_, last)) = &mut self.held {
            *last = now;
        }
    }

    /// Has everything drawn stood where it is for as long as it takes.
    #[cfg(test)]
    pub(in crate::ui::orchestrator) fn look(&mut self) {
        let now = *self.now.get_or_insert_with(Instant::now);
        for since in self.sinces() {
            *since = now.checked_sub(RELAYOUT_GUARD);
        }
    }

    /// Whether an opening has yet to answer.
    #[cfg(test)]
    pub(in crate::ui::orchestrator) fn is_out(&self) -> bool {
        self.opening.iter().any(|opening| opening.out)
    }

    /// The first thing drawn that opens a page.
    #[cfg(test)]
    pub(in crate::ui::orchestrator) fn first(&self) -> Option<(SlotId, ViewHit)> {
        self.drawn.first().map(|drawn| (drawn.slot, drawn.page.hit))
    }

    fn drawn_at(&self, slot: SlotId, hit: ViewHit) -> impl Iterator<Item = &Drawn> {
        self.drawn
            .iter()
            .filter(move |drawn| drawn.slot == slot && drawn.page.hit == hit)
    }
}

impl WorkspaceModel {
    /// Notes what the frame just drawn has in front that opens a page,
    /// keeping since when each has stood where it is.
    pub(in crate::ui::orchestrator) fn pages_drawn(&mut self) {
        let declared = &self.remembered.declared;
        let drawn = self
            .answering_hits()
            .filter_map(|(rect, hit)| match hit {
                WorkspaceHit::Extension(ExtensionHit { slot, hit }) => Some((*rect, *slot, *hit)),
                _ => None,
            })
            .filter_map(|(rect, slot, hit)| {
                let hosted = declared.slot(slot)?;
                let engine = declared.engine(&hosted.owner)?.declared()?;
                let page = engine.page_at(&hosted.surface.id, hit)?;
                let since = self
                    .pages
                    .drawn
                    .iter()
                    .find(|was| was.slot == slot && was.rect == rect && page.is_still(&was.page))
                    .and_then(|was| was.since);
                Some(Drawn {
                    slot,
                    rect,
                    page,
                    since,
                })
            })
            .collect();
        let keyed = self.keyed_pages();
        let rows = self.pages_of_rows();
        let on = self.rows_of_the_keys();
        self.pages.by_hand.retain(|row| on.contains(row));
        self.pages.drawn_on = on;
        self.pages.rows = rows;
        self.pages.told = self.pages.telling.take();
        self.pages.asked_of = self.pages.asking.take();
        self.pages.drawn = drawn;
        self.pages.keyed = keyed;
    }

    /// The surfaces that may have the keys.
    fn slots_of_keys(&self) -> impl Iterator<Item = SlotId> {
        [self.open_overlay, self.open_drawer(), self.open_slot]
            .into_iter()
            .flatten()
    }

    /// The surface a key would act on now, what it asks aside: the only one
    /// whose pages are being read for the keys.
    fn read_for_the_keys(&self) -> Option<(SlotId, &str, &DeclaredExtension)> {
        let slot = self.surface_with_the_keys()?;
        let declared = &self.remembered.declared;
        let hosted = declared.slot(slot)?;
        let surface = hosted.surface.id.as_str();
        let engine = declared.engine(&hosted.owner)?;
        let engine = engine.declared().filter(|_| !engine.asks(surface))?;
        Some((slot, surface, engine))
    }

    /// The rows the keys act on now, on each surface that may have them.
    pub(in crate::ui::orchestrator) fn rows_of_the_keys(&self) -> Vec<KeysOn> {
        let declared = &self.remembered.declared;
        self.slots_of_keys()
            .filter_map(|slot| {
                let hosted = declared.slot(slot)?;
                let engine = declared.engine(&hosted.owner)?.declared()?;
                let surface = &hosted.surface.id;
                let of_action = engine
                    .list_of_keys(surface)
                    .and_then(|(node, row)| Some((false, node, row?)));
                let of_enter = match engine.hit_of_enter(surface) {
                    Some(ViewHit::Node {
                        node,
                        act: NodeAct::Row(row),
                    }) => Some((true, node, row)),
                    _ => None,
                };
                Some((slot, [of_action, of_enter]))
            })
            .flat_map(|(slot, rows)| {
                let rows = rows.into_iter().flatten();
                rows.map(move |(enter, node, row)| KeysOn {
                    slot,
                    enter,
                    node,
                    row,
                })
            })
            .collect()
    }

    /// Notes the rows a press of the person moved the keys to, `before`
    /// being where they were until it. A move is the person's only from the
    /// row the last frame drew the keys on, or from one they moved to since:
    /// from one that data put under the keys, it is none they could mean.
    pub(in crate::ui::orchestrator) fn rows_moved_by_hand(&mut self, before: &[KeysOn]) {
        let pages = &self.pages;
        let mut by_hand = self.rows_of_the_keys();
        by_hand.retain(|row| {
            let of_the_key = |of: &&KeysOn| (of.slot, of.enter) == (row.slot, row.enter);
            let from = before.iter().find(of_the_key);
            let was_by_hand = from.is_some_and(|from| pages.by_hand.contains(from));
            let moved = from != Some(row);
            was_by_hand || (moved && from == pages.drawn_on.iter().find(of_the_key))
        });
        self.pages.by_hand = by_hand;
    }

    /// The pages the keys would open on each row the last frame drew with
    /// nothing over it.
    fn pages_of_rows(&self) -> Vec<RowKeyed> {
        let Some((slot, surface, engine)) = self.read_for_the_keys() else {
            return Vec::new();
        };
        let Some((list, _)) = engine.list_of_keys(surface) else {
            return Vec::new();
        };
        let drawn: BTreeSet<usize> = self
            .answering_hits()
            .filter_map(|(_, hit)| match hit {
                WorkspaceHit::Extension(ExtensionHit {
                    slot: of,
                    hit:
                        ViewHit::Node {
                            node,
                            act: NodeAct::Row(row),
                        },
                }) if *of == slot && *node == list => Some(*row),
                _ => None,
            })
            .collect();
        let pages = drawn.into_iter().flat_map(|row| {
            let pages = engine.pages_of_row(surface, row).into_iter();
            pages.map(move |(action, address)| (row, action, address))
        });
        pages
            .map(|(row, action, address)| RowKeyed {
                since: self
                    .pages
                    .rows
                    .iter()
                    .find(|was| {
                        (was.slot, was.row) == (slot, row)
                            && was.action == action
                            && was.address == address
                    })
                    .and_then(|was| was.since),
                slot,
                row,
                action,
                address,
            })
            .collect()
    }

    /// The pages the keys would open now.
    fn keyed_pages(&self) -> Vec<Keyed> {
        let Some((slot, surface, engine)) = self.read_for_the_keys() else {
            return Vec::new();
        };
        let enter = engine.page_of_enter(surface);
        let enter = enter.map(|page| (PageKey::Enter, page.address));
        let actions = engine.pages_of_keys(surface).into_iter();
        let actions = actions.map(|(action, address)| (PageKey::Of(action), address));
        enter
            .into_iter()
            .chain(actions)
            .map(|(key, address)| Keyed {
                since: self
                    .pages
                    .keyed
                    .iter()
                    .find(|was| was.slot == slot && was.key == key && was.address == address)
                    .and_then(|was| was.since),
                slot,
                key,
                address,
            })
            .collect()
    }

    /// Hands every extension's engine the sites it may link to where the agent
    /// in front stands: those that stand accepted, while it is enabled there.
    pub(in crate::ui::orchestrator) fn hand_over_sites(&mut self) {
        let place = self.place_of_pages();
        let allowed: Vec<(Owner, BTreeSet<String>)> = self
            .remembered
            .declared
            .engines
            .iter()
            .filter_map(|(owner, engine)| {
                engine.declared()?;
                let may = self.offers_declared(owner)
                    && place
                        .as_deref()
                        .is_some_and(|place| self.enabled_in(owner, place));
                let accepted = owner
                    .declared()
                    .filter(|_| may)
                    .and_then(|identity| self.remembered.declared.extensions.get(identity))
                    .map(|extension| extension.sites.clone());
                Some((owner.clone(), accepted.unwrap_or_default()))
            })
            .collect();
        for (owner, sites) in allowed {
            if let Some(engine) = self
                .remembered
                .declared
                .engines
                .get_mut(&owner)
                .and_then(|engine| engine.declared_mut())
            {
                engine.allow_sites(sites);
            }
        }
    }

    /// Where a page is asked for: the place of the agent in front, and none
    /// while it is still being found.
    fn place_of_pages(&self) -> Option<PathBuf> {
        let directory = named_checkout(&self.focused_cwd()?);
        self.found_place(&directory).map(Path::to_path_buf)
    }

    /// The page the question standing on the surface in `slot` is about.
    pub(in crate::ui::orchestrator) fn page_asked(&self, slot: SlotId) -> Option<WebAddress> {
        let hosted = self.remembered.declared.slot(slot)?;
        let engine = self.remembered.declared.engine(&hosted.owner)?.declared()?;
        engine.page_asked(&hosted.surface.id).cloned()
    }

    /// Notes that the question about `address` was drawn, `whole` or with a
    /// copy of it in place of its opening.
    pub(in crate::ui::orchestrator) fn page_asked_drawn(&self, address: WebAddress, whole: bool) {
        self.pages
            .asking
            .replace(Some(PageAskedOf { address, whole }));
    }

    /// What the surface in `slot` answered, or nothing where it is a page
    /// the person was not being shown there yet. The answer to a question
    /// that could not show the address whole is a copy of it, which is what
    /// that one offered.
    pub(in crate::ui::orchestrator) fn once_seen(
        &self,
        slot: SlotId,
        reached: Reached,
        outcome: Outcome,
    ) -> Outcome {
        let (Outcome::OpenUrl(opening), Some(now)) = (&outcome, self.pages.now) else {
            return match outcome {
                Outcome::OpenUrl(_) => Outcome::Stay,
                outcome => outcome,
            };
        };
        let address = opening.address();
        let shown = match reached {
            Reached::Answered | Reached::At(ViewHit::Answer(_)) => match &self.pages.asked_of {
                Some(asked) if asked.address == *address && !asked.whole => {
                    return Outcome::Copy(address.as_str().to_owned());
                }
                asked => asked
                    .as_ref()
                    .is_some_and(|asked| asked.address == *address),
            },
            Reached::At(hit) => self.was_shown_at(slot, hit, address, now),
            Reached::By(key) => self.was_there_for(slot, &key, address, now),
        };
        match shown {
            true => outcome,
            false => Outcome::Stay,
        }
    }

    /// Whether `key` has stood for `address` for long enough: on the control
    /// that has the keys, as what it would open with nothing drawn that says
    /// so, or on a row the person moved to.
    fn was_there_for(
        &self,
        slot: SlotId,
        key: &PageKey,
        address: &WebAddress,
        now: Instant,
    ) -> bool {
        // How long a row was drawn is not how long the keys were on it.
        let control = self.hit_of_enter(slot).filter(|hit| {
            !matches!(
                hit,
                ViewHit::Node {
                    act: NodeAct::Row(_),
                    ..
                }
            )
        });
        control.is_some_and(|hit| self.was_shown_at(slot, hit, address, now))
            || self.pages.keyed.iter().any(|keyed| {
                keyed.slot == slot
                    && keyed.key == *key
                    && keyed.address == *address
                    && settled(keyed.since, now)
            })
            || self.was_there_on_the_row(slot, key, address, now)
    }

    /// Whether the person moved the keys to the row they are on, and `key`
    /// would have opened `address` on it for long enough before they did.
    fn was_there_on_the_row(
        &self,
        slot: SlotId,
        key: &PageKey,
        address: &WebAddress,
        now: Instant,
    ) -> bool {
        let enter = *key == PageKey::Enter;
        let mut on = self.rows_of_the_keys().into_iter();
        let Some(on) = on.find(|on| on.slot == slot && on.enter == enter) else {
            return false;
        };
        self.pages.by_hand.contains(&on)
            && match key {
                PageKey::Enter => self.was_shown_at(slot, on.hit(), address, now),
                PageKey::Of(action) => self.pages.rows.iter().any(|row| {
                    (row.slot, row.row) == (slot, on.row)
                        && row.action == *action
                        && row.address == *address
                        && settled(row.since, now)
                }),
            }
    }

    /// Whether what was drawn for `hit` has shown `address` for long enough.
    fn was_shown_at(&self, slot: SlotId, hit: ViewHit, address: &WebAddress, now: Instant) -> bool {
        self.pages
            .drawn_at(slot, hit)
            .any(|drawn| drawn.settled(now) && self.opens_still(drawn, address))
    }

    /// How a command told to the surface in `slot` reaches what it opens.
    pub(in crate::ui::orchestrator) fn reached_by_enter(&self, slot: SlotId) -> Reached {
        let declared = &self.remembered.declared;
        let asks = declared.slot(slot).is_some_and(|hosted| {
            let engine = declared.engine(&hosted.owner);
            engine.is_some_and(|engine| engine.asks(&hosted.surface.id))
        });
        match asks {
            true => Reached::Answered,
            false => Reached::By(PageKey::Enter),
        }
    }

    fn hit_of_enter(&self, slot: SlotId) -> Option<ViewHit> {
        let hosted = self.remembered.declared.slot(slot)?;
        let engine = self.remembered.declared.engine(&hosted.owner)?.declared()?;
        engine.hit_of_enter(&hosted.surface.id)
    }

    /// The page Enter would open now on the surface in `slot`.
    fn page_of_enter(&self, slot: SlotId) -> Option<Page> {
        let hosted = self.remembered.declared.slot(slot)?;
        let engine = self.remembered.declared.engine(&hosted.owner)?.declared()?;
        engine.page_of_enter(&hosted.surface.id)
    }

    /// Whether `address` is the page `drawn` showed, as it was drawn or with
    /// what was typed into its form since.
    fn opens_still(&self, drawn: &Drawn, address: &WebAddress) -> bool {
        drawn.page.address == *address
            || self
                .page_now(drawn.slot, drawn.page.hit)
                .is_some_and(|page| page.address == *address && page.is_still(&drawn.page))
    }

    fn page_now(&self, slot: SlotId, hit: ViewHit) -> Option<Page> {
        let hosted = self.remembered.declared.slot(slot)?;
        self.remembered
            .declared
            .engine(&hosted.owner)?
            .declared()?
            .page_at(&hosted.surface.id, hit)
    }

    /// The page to name now: that of what the pointer is on, else of what
    /// Enter would press.
    pub(in crate::ui::orchestrator) fn page_named(&self) -> Option<PageNamed> {
        let pointed = match self.hovered {
            Some(WorkspaceHit::Extension(ExtensionHit { slot, hit })) => self
                .pages
                .drawn_at(slot, hit)
                .next()
                .map(|drawn| PageNamed {
                    slot,
                    address: drawn.page.address.clone(),
                }),
            _ => None,
        };
        pointed.or_else(|| {
            let slot = self.surface_with_the_keys()?;
            let page = self.page_of_enter(slot)?;
            Some(PageNamed {
                slot,
                address: page.address,
            })
        })
    }

    /// The page to name beside the surface in `slot`.
    pub(in crate::ui::orchestrator) fn page_named_on(&self, slot: SlotId) -> Option<NamedPage> {
        self.page_named()
            .filter(|named| named.slot == slot)
            .map(|named| NamedPage::new(named.address))
    }

    /// Notes that the surface in `slot` was drawn with `page` to name.
    pub(in crate::ui::orchestrator) fn page_told(&self, slot: SlotId, page: Option<&NamedPage>) {
        if page.is_some_and(NamedPage::was_drawn) {
            self.pages.telling.set(Some(slot));
        }
    }

    /// The page the last frame named beside a surface nothing stands over:
    /// what the key that copies an address copies, and is the surface's or
    /// the pane's without.
    pub(in crate::ui::orchestrator) fn page_in_sight(&self) -> Option<PageNamed> {
        let in_front = |slot| match self.front() {
            Front::Overlay(overlay) => overlay == slot,
            Front::View(_) | Front::Overview | Front::Pane => true,
            _ => false,
        };
        self.page_named()
            .filter(|named| self.pages.told == Some(named.slot) && in_front(named.slot))
    }

    /// Puts the whole address being named on the clipboard.
    pub(in crate::ui::orchestrator) fn copy_the_page(&mut self) {
        if let Some(named) = self.page_in_sight() {
            self.copy_answered_by(named.address.as_str().to_owned(), Some(named.slot));
        }
    }

    /// Puts on the clipboard the address a toast offered.
    pub(in crate::ui::orchestrator) fn copy_offered_page(&mut self, offer: u64) {
        let offered = self.pages.offered.iter().find(|(id, _)| *id == offer);
        if let Some((_, address)) = offered {
            self.copy_answered_by(address.clone(), None);
        }
    }

    /// The offer that copies `address`, for a toast to carry: the one it
    /// already has, when a toast offers it. An address is held for as long
    /// as a toast does.
    fn offer_a_copy(&mut self, address: &WebAddress) -> (String, WorkspaceHit) {
        let toasts = &self.remembered.toasts;
        self.pages.offered.retain(|(id, _)| {
            let copies = WorkspaceHit::CopyPage(*id);
            let mut offers = toasts.iter().filter_map(|toast| toast.offer.as_ref());
            offers.any(|(_, hit)| *hit == copies)
        });
        let mut offered = self.pages.offered.iter();
        let held = offered
            .find(|(_, held)| held == address.as_str())
            .map(|(id, _)| *id);
        let id = held.unwrap_or_else(|| {
            self.pages.last_offer += 1;
            let offer = (self.pages.last_offer, address.as_str().to_owned());
            self.pages.offered.push(offer);
            self.pages.last_offer
        });
        ("Copy".to_owned(), WorkspaceHit::CopyPage(id))
    }

    /// Opens the page the surface in `slot` was pressed for, once its
    /// record is read again. The same one pressed while it is being opened,
    /// or right after, is that press still held, and so is whatever the key
    /// that opened one comes to while it keeps arriving.
    pub(in crate::ui::orchestrator) fn open_page(&mut self, slot: SlotId, opening: Opening) {
        let now = self.pages.now.unwrap_or_else(Instant::now);
        if self.pages.held.is_some() {
            return;
        }
        self.pages.opening.retain(|underway| {
            underway.out || now.saturating_duration_since(underway.last) < SAME_PRESS
        });
        if let Some(underway) = self
            .pages
            .opening
            .iter_mut()
            .find(|underway| underway.address == *opening.address())
        {
            underway.last = now;
            return;
        }
        let identity = self
            .remembered
            .declared
            .slot(slot)
            .and_then(|slot| slot.owner.declared().cloned());
        let (Some(identity), Some(place)) = (identity, self.place_of_pages()) else {
            return;
        };
        self.pages.held = self.pages.key.map(|key| (key, now));
        self.pages.opening.push(Underway {
            address: opening.address().clone(),
            last: now,
            out: true,
        });
        #[cfg(test)]
        self.pages.asked.push(opening.address().as_str().to_owned());
        self.pages_asked.push(PageAsked {
            identity,
            place,
            opening,
        });
    }

    /// Says what came of opening a page.
    pub(in crate::ui::orchestrator) fn absorb_page(&mut self, resolution: PageResolution) {
        let PageResolution {
            identity,
            address,
            answer,
        } = resolution;
        for underway in &mut self.pages.opening {
            underway.out &= underway.address != address;
        }
        let by = crate::ui::extension_view::tree::attribution(&identity);
        let (kind, title) = match answer {
            PageAnswer::Asked(WebPage::Opened(_)) => (ToastKind::Done, "opening in your browser"),
            PageAnswer::Asked(WebPage::NoBrowser) => {
                (ToastKind::Failed, "no browser here to open it with")
            }
            PageAnswer::Asked(WebPage::Remote) => {
                (ToastKind::Warned, "this session is remote, nothing opened")
            }
            PageAnswer::Refused(refused) => {
                self.raise_toast(
                    ToastKind::Failed,
                    "the page did not open",
                    format!("{by}: {}", why_not(refused)),
                    None,
                );
                return;
            }
        };
        let offer = self.offer_a_copy(&address);
        let said = opened_line(&address, &by);
        match kind {
            ToastKind::Done => self.raise_passing_toast(kind, title, said, offer),
            _ => self.raise_toast(kind, title, said, Some(offer)),
        }
    }
}

/// The address and who asked for it, on a toast's second line: the site is
/// whole there however long the rest is.
fn opened_line(address: &WebAddress, by: &str) -> String {
    let left = TOLD_IN.saturating_sub(text::columns(by) + 3);
    let room = left.max(text::columns(address.host()) + 1).min(TOLD_IN);
    format!("{} · {by}", address_within(address, room))
}

/// What stands in the way of a page, in the words of who decides it.
fn why_not(refused: SiteRefused) -> &'static str {
    match refused {
        SiteRefused::NotAllowed => "not allowed to open that site",
        SiteRefused::Undecided => "waits for your review",
        SiteRefused::Held => "its update waits for your review",
        SiteRefused::NotEnabledHere => "not enabled here",
        SiteRefused::Unreadable => "its permission could not be read",
    }
}
