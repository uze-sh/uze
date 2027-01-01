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
use crate::ui::extension_view::page::address_within;
use crate::ui::orchestrator::reads::PageResolution;
use crate::ui::worker::PageAnswer;
use uze_platform::desktop::WebPage;

/// How long after the last press on an address another is the same press
/// still held, in a terminal that reports no repeats.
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
    opening: Option<Underway>,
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

/// The address last pressed.
#[derive(Debug)]
struct Underway {
    address: WebAddress,
    last: Instant,
    /// Whether its opener has yet to answer.
    out: bool,
}

/// How what opens a page was reached.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui::orchestrator) enum Reached {
    /// By the pointer, on this.
    At(ViewHit),
    /// By a key: the control's that has the keys, or an action's own.
    ByKey,
    /// By accepting the question that showed its whole address.
    Accepted,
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
    /// Whether `page` is the one drawn here. What the person is typing
    /// changes the address of the form that sends it, and is theirs.
    fn shows(&self, page: &WebAddress) -> bool {
        match self.page.typed {
            true => self.page.address.host() == page.host(),
            false => self.page.address == *page,
        }
    }

    fn settled(&self, now: Instant) -> bool {
        self.since
            .is_some_and(|since| now.saturating_duration_since(since) >= RELAYOUT_GUARD)
    }
}

impl Pages {
    /// The clock every engine is told, once a turn.
    pub(in crate::ui::orchestrator) fn pass(&mut self, now: Instant) {
        self.now = Some(now);
        for drawn in &mut self.drawn {
            drawn.since.get_or_insert(now);
        }
    }

    /// Has everything drawn stood where it is for as long as it takes.
    #[cfg(test)]
    pub(in crate::ui::orchestrator) fn look(&mut self) {
        let now = *self.now.get_or_insert_with(Instant::now);
        for drawn in &mut self.drawn {
            drawn.since = now.checked_sub(RELAYOUT_GUARD);
        }
    }

    /// Whether an opening has yet to answer.
    #[cfg(test)]
    pub(in crate::ui::orchestrator) fn is_out(&self) -> bool {
        self.opening.as_ref().is_some_and(|opening| opening.out)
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
                    .find(|was| was.slot == slot && was.rect == rect && was.shows(&page.address))
                    .and_then(|was| was.since);
                Some(Drawn {
                    slot,
                    rect,
                    page,
                    since,
                })
            })
            .collect();
        self.pages.drawn = drawn;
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

    /// How a command told the surface in `slot` by a key reaches a page.
    pub(in crate::ui::orchestrator) fn reached_by_key(&self, slot: SlotId) -> Reached {
        let declared = &self.remembered.declared;
        let asking = declared.slot(slot).is_some_and(|slot| {
            declared
                .engine(&slot.owner)
                .is_some_and(|engine| engine.asks(&slot.surface.id))
        });
        match asking {
            true => Reached::Accepted,
            false => Reached::ByKey,
        }
    }

    /// What the surface in `slot` answered, or nothing where it is a page
    /// the person was not being shown there yet.
    pub(in crate::ui::orchestrator) fn once_seen(
        &self,
        slot: SlotId,
        reached: Reached,
        outcome: Outcome,
    ) -> Outcome {
        match outcome {
            Outcome::OpenUrl(opening) if !self.was_shown(slot, reached, opening.address()) => {
                Outcome::Stay
            }
            outcome => outcome,
        }
    }

    fn was_shown(&self, slot: SlotId, reached: Reached, address: &WebAddress) -> bool {
        let Some(now) = self.pages.now else {
            return matches!(reached, Reached::Accepted);
        };
        match reached {
            Reached::Accepted | Reached::At(ViewHit::Answer(_)) => true,
            Reached::At(hit) => self
                .pages
                .drawn_at(slot, hit)
                .any(|drawn| drawn.shows(address) && drawn.settled(now)),
            Reached::ByKey => {
                let mut here = self.pages.drawn.iter().filter(|drawn| drawn.slot == slot);
                let mut shown = here.clone().filter(|drawn| drawn.shows(address)).peekable();
                match shown.peek() {
                    Some(_) => shown.any(|drawn| drawn.settled(now)),
                    // An action's key opens what no control shows, save
                    // where one that showed another page now gives this one.
                    None => !here.any(|drawn| {
                        self.page_now(slot, drawn.page.hit)
                            .is_some_and(|page| page.address == *address)
                    }),
                }
            }
        }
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
            let hosted = self.remembered.declared.slot(slot)?;
            let engine = self.remembered.declared.engine(&hosted.owner)?.declared()?;
            let page = engine.page_of_enter(&hosted.surface.id)?;
            Some(PageNamed {
                slot,
                address: page.address,
            })
        })
    }

    /// The page to name beside the surface in `slot`.
    pub(in crate::ui::orchestrator) fn page_named_on(&self, slot: SlotId) -> Option<WebAddress> {
        self.page_named()
            .filter(|named| named.slot == slot)
            .map(|named| named.address)
    }

    /// Puts the whole address being named on the clipboard.
    pub(in crate::ui::orchestrator) fn copy_the_page(&mut self) {
        if let Some(named) = self.page_named() {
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
    /// or right after, is that press still held.
    pub(in crate::ui::orchestrator) fn open_page(&mut self, slot: SlotId, opening: Opening) {
        let now = self.pages.now.unwrap_or_else(Instant::now);
        if let Some(underway) = &mut self.pages.opening
            && underway.address == *opening.address()
            && (underway.out || now.saturating_duration_since(underway.last) < SAME_PRESS)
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
        self.pages.opening = Some(Underway {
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
        if let Some(underway) = &mut self.pages.opening
            && underway.address == address
        {
            underway.out = false;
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
