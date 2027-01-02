//! The pages a plugin's surfaces open: what a press may open, what the
//! person is told before and after, and the sites each engine may link to.
//!
//! A link is a thing drawn like any other, so what it opens can change under
//! the pointer or the keys: a press opens only the address the frame has
//! been showing there for as long as it takes to read.

use uze_application::SiteAnswer;
use uze_contract::WebAddress;
use uze_extensions::contract::Opening;
use uze_extensions::declared::{Page, RELAYOUT_GUARD};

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

/// The most addresses kept for toasts still up to copy.
const OFFERED: usize = 8;

/// What the last frames drew that opens a page, and the one being opened.
#[derive(Debug, Default)]
pub(in crate::ui::orchestrator) struct Pages {
    /// The clock every engine is told, as of the last pass.
    now: Option<Instant>,
    drawn: Vec<Drawn>,
    keyed: Vec<Keyed>,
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
    offered: VecDeque<(u64, String)>,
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
        drawn.chain(self.keyed.iter_mut().map(|keyed| &mut keyed.since))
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

    /// The offer that copies `address`, for a toast to carry.
    fn offer(&mut self, address: &WebAddress) -> (String, WorkspaceHit) {
        self.last_offer += 1;
        if self.offered.len() == OFFERED {
            self.offered.pop_front();
        }
        self.offered
            .push_back((self.last_offer, address.as_str().to_owned()));
        ("Copy".to_owned(), WorkspaceHit::CopyPage(self.last_offer))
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
        self.pages.told = self.pages.telling.take();
        self.pages.asked_of = self.pages.asking.take();
        self.pages.drawn = drawn;
        self.pages.keyed = keyed;
    }

    /// The pages the keys would open now on each surface that may have them.
    fn keyed_pages(&self) -> Vec<Keyed> {
        let declared = &self.remembered.declared;
        [self.open_overlay, self.open_drawer(), self.open_slot]
            .into_iter()
            .flatten()
            .filter_map(|slot| {
                let hosted = declared.slot(slot)?;
                let engine = declared.engine(&hosted.owner)?.declared()?;
                let surface = &hosted.surface.id;
                let enter = engine.page_of_enter(surface);
                let enter = enter.map(|page| (PageKey::Enter, page.address));
                let actions = engine.pages_of_keys(surface).into_iter();
                let actions = actions.map(|(action, address)| (PageKey::Of(action), address));
                Some((slot, enter.into_iter().chain(actions).collect::<Vec<_>>()))
            })
            .flat_map(|(slot, pages)| {
                pages.into_iter().map(move |(key, address)| Keyed {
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
            })
            .collect()
    }

    /// Hands every plugin's engine the sites it may link to where the agent
    /// in front stands: what it wants and the operator accepted, while it is
    /// enabled there.
    pub(in crate::ui::orchestrator) fn hand_over_sites(&mut self) {
        let place = self.place_of_pages();
        let allowed: Vec<(Owner, BTreeSet<String>)> = self
            .remembered
            .declared
            .engines
            .iter()
            .filter_map(|(owner, engine)| {
                let wanted = engine.declared()?.compiled().manifest.sites();
                let may = !wanted.is_empty()
                    && self.offers_declared(owner)
                    && self.accepted_as_it_is(owner)
                    && place
                        .as_deref()
                        .is_some_and(|place| self.enabled_in(owner, place));
                Some((owner.clone(), if may { wanted } else { BTreeSet::new() }))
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

    /// Whether the operator accepted everything `owner` wants now.
    fn accepted_as_it_is(&self, owner: &Owner) -> bool {
        let declared = &self.remembered.declared;
        let accepted = owner
            .declared()
            .and_then(|identity| declared.extensions.get(identity))
            .and_then(|extension| extension.record.as_ref()?.as_ref());
        let wants = declared
            .engine(owner)
            .and_then(|engine| engine.declared())
            .map(|engine| &engine.compiled().manifest.wants);
        match (accepted, wants) {
            (Some(accepted), Some(wants)) => wants
                .iter()
                .all(|wanted| accepted.accepted_grants.contains(&wanted.to_string())),
            _ => false,
        }
    }

    /// Where a page is asked for: the place of the agent in front.
    fn place_of_pages(&self) -> Option<PathBuf> {
        let directory = named_checkout(&self.focused_cwd()?);
        self.place_of_directory(&directory)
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

    /// Whether `key` has stood for `address` for long enough: on what it
    /// presses, or as what it would open with nothing drawn that says so.
    fn was_there_for(
        &self,
        slot: SlotId,
        key: &PageKey,
        address: &WebAddress,
        now: Instant,
    ) -> bool {
        let pressed = self.page_of_enter(slot).map(|page| page.hit);
        pressed.is_some_and(|hit| self.was_shown_at(slot, hit, address, now))
            || self.pages.keyed.iter().any(|keyed| {
                keyed.slot == slot
                    && keyed.key == *key
                    && keyed.address == *address
                    && settled(keyed.since, now)
            })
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
        let underway = self.pages.opening.iter_mut();
        if let Some(underway) = underway
            .into_iter()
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
            PageAnswer::Refused(answer) => {
                self.raise_toast(
                    ToastKind::Failed,
                    "the page did not open",
                    format!("{by}: {}", why_not(answer)),
                    None,
                );
                return;
            }
        };
        let offer = self.pages.offer(&address);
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
fn why_not(answer: SiteAnswer) -> &'static str {
    match answer {
        SiteAnswer::MayOpen => "",
        SiteAnswer::NotAllowed => "not allowed to open that site",
        SiteAnswer::Undecided => "waits for your review",
        SiteAnswer::Held => "its update waits for your review",
        SiteAnswer::NotEnabledHere => "not enabled here",
        SiteAnswer::Unreadable => "its permission could not be read",
    }
}
