//! The Marketplace screen's state: which kind of thing it lists, from which
//! marketplace, how far the list is narrowed, and where the keyboard is.
//!
//! One list answers both what can be had and what runs here: an extension is
//! installed, allowed and switched from the same card it was found on.

use std::cell::RefCell;

use uze_application::application::{
    MarketplacePluginSummary, MarketplaceSummary, PluginCapability, PluginSummary,
    offers::ActionOffer,
};
use uze_application::{BUILT_IN_MARKETPLACE, CapabilityKind};
use uze_keys::Action;

use super::agent_support::resource_groups;
use super::model::{
    Confirmation, ExtensionEntry, Focus, ListScreen, Overlay, Route, TuiModel, step_within,
};
use super::worker::{ExtensionVerb, Intent};

/// The name the plugins no marketplace lists are grouped under.
pub(crate) const LOCAL: &str = "local";

/// A kind of thing a marketplace offers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Kind {
    #[default]
    Plugins,
    Extensions,
}

impl Kind {
    pub(crate) const ALL: [Self; 2] = [Self::Plugins, Self::Extensions];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Plugins => "plugins",
            Self::Extensions => "extensions",
        }
    }
}

/// How far the list is narrowed by where its entries stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Shown {
    #[default]
    All,
    Installed,
    Updates,
}

impl Shown {
    pub(crate) const ALL: [Self; 3] = [Self::All, Self::Installed, Self::Updates];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Installed => "installed",
            Self::Updates => "updates",
        }
    }

    fn turned(self, forward: bool) -> Self {
        let at = Self::ALL.iter().position(|shown| *shown == self);
        let step = if forward { 1 } else { Self::ALL.len() - 1 };
        Self::ALL[(at.unwrap_or(0) + step) % Self::ALL.len()]
    }
}

/// A row of the menu: a kind, or where its entries are from, `None` being
/// every marketplace.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MenuRow {
    Kind(Kind),
    From(Option<String>),
}

impl Default for MenuRow {
    fn default() -> Self {
        Self::Kind(Kind::default())
    }
}

/// The part of the screen the keyboard is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Pane {
    #[default]
    Menu,
    /// The choice of [`Shown`] over the cards.
    Shown,
    Cards,
    /// One resource of the plugin selected, read in the drawer.
    Resource,
}

/// Where the drawer's text is scrolled to, for the thing it was scrolled
/// for: another starts from its top.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DrawerScroll {
    pub(crate) subject: String,
    pub(crate) first: usize,
}

#[derive(Default)]
pub(crate) struct MarketScreen {
    pub(crate) kind: Kind,
    pub(crate) from: Option<String>,
    pub(crate) shown: Shown,
    pub(crate) pane: Pane,
    /// The menu row the keyboard is on, which Enter chooses: walking past a
    /// kind on the way to a marketplace must not change what is listed.
    pub(crate) cursor: MenuRow,
    /// The resource being read, by identity.
    pub(crate) resource: Option<String>,
    /// The cards. Its selection is a position in [`TuiModel::listed`].
    pub(crate) list: ListScreen,
    /// Settled by the frame, which alone knows how long the text is.
    pub(crate) drawer: RefCell<DrawerScroll>,
}

impl MarketScreen {
    /// Moves the drawer's text by `rows`; the frame holds it within its end.
    pub(crate) fn scroll_drawer(&self, rows: isize) {
        let mut drawer = self.drawer.borrow_mut();
        drawer.first = drawer.first.saturating_add_signed(rows);
    }
}

/// One card of the screen.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Entry<'a> {
    Plugin(&'a MarketplacePluginSummary),
    Extension(ExtensionEntry<'a>),
}

impl<'a> Entry<'a> {
    pub(crate) fn market(&self) -> &'a str {
        match self {
            Self::Plugin(plugin) => &plugin.marketplace,
            Self::Extension(ExtensionEntry::Builtin(_)) => BUILT_IN_MARKETPLACE,
            Self::Extension(ExtensionEntry::Declared(summary)) => &summary.identity.marketplace,
        }
    }

    pub(crate) fn installed(&self) -> bool {
        match self {
            Self::Plugin(plugin) => plugin.installed,
            Self::Extension(ExtensionEntry::Builtin(_)) => true,
            Self::Extension(ExtensionEntry::Declared(summary)) => summary.installed,
        }
    }

    pub(crate) fn behind(&self) -> bool {
        match self {
            Self::Plugin(plugin) => plugin.installed && plugin.freshness.behind(),
            Self::Extension(ExtensionEntry::Builtin(_)) => false,
            Self::Extension(ExtensionEntry::Declared(summary)) => summary.freshness.behind(),
        }
    }

    fn shown(&self, shown: Shown) -> bool {
        match shown {
            Shown::All => true,
            Shown::Installed => self.installed(),
            Shown::Updates => self.behind(),
        }
    }

    /// Whether `needle`, already lowercased, is in anything that names it.
    fn matches(&self, needle: &str) -> bool {
        let says = |text: &str| text.to_lowercase().contains(needle);
        says(self.market())
            || match self {
                Self::Plugin(plugin) => {
                    says(&plugin.name)
                        || plugin.category.as_deref().is_some_and(says)
                        || plugin.keywords.iter().any(|keyword| says(keyword))
                }
                Self::Extension(extension) => {
                    says(&extension.id())
                        || says(extension.name())
                        || says(extension.description())
                        || extension.slots().iter().any(|slot| says(slot.name()))
                }
            }
    }
}

/// The plugins installed from no marketplace on this machine, as the cards
/// of a group of their own: a direct install never disappears from the
/// screen.
fn installed_directly(
    plugins: &[PluginSummary],
    offered: &[MarketplacePluginSummary],
) -> Vec<MarketplacePluginSummary> {
    let offered: std::collections::HashSet<String> = offered
        .iter()
        .map(|plugin| format!("{}@{}", plugin.name, plugin.marketplace))
        .collect();
    plugins
        .iter()
        .filter(|plugin| !offered.contains(&plugin.id))
        .map(|plugin| MarketplacePluginSummary {
            marketplace: LOCAL.to_owned(),
            name: plugin.active_name.clone(),
            description: None,
            keywords: Vec::new(),
            brings: Default::default(),
            category: None,
            installed: true,
            freshness: plugin.freshness.clone(),
            installed_at_unix: plugin.installed_at_unix,
            is_default: false,
        })
        .collect()
}

impl TuiModel {
    pub(crate) fn market(&self) -> &MarketScreen {
        &self.remembered.market
    }

    /// Takes `offered`, what the marketplaces offer, as the plugins listed,
    /// with those [`installed_directly`].
    pub(crate) fn offer_plugins(&mut self, mut offered: Vec<MarketplacePluginSummary>) {
        offered.extend(installed_directly(&self.remembered.plugins, &offered));
        self.remembered.marketplace_plugins = offered;
    }

    /// Every marketplace with a section here: the registered ones in the
    /// order the machine lists them, then any only an entry names.
    pub(crate) fn markets(&self) -> Vec<&str> {
        let mut markets: Vec<&str> = self
            .remembered
            .marketplaces
            .iter()
            .map(|market| market.name.as_str())
            .collect();
        for kind in Kind::ALL {
            for entry in self.entries(kind) {
                if !markets.contains(&entry.market()) {
                    markets.push(entry.market());
                }
            }
        }
        markets
    }

    /// Everything of `kind`, in the order it was listed.
    pub(crate) fn entries(&self, kind: Kind) -> Vec<Entry<'_>> {
        match kind {
            Kind::Plugins => self
                .remembered
                .marketplace_plugins
                .iter()
                .map(Entry::Plugin)
                .collect(),
            Kind::Extensions => self
                .extension_entries()
                .into_iter()
                .map(Entry::Extension)
                .collect(),
        }
    }

    /// The cards on screen: the chosen kind, from the chosen marketplace,
    /// as far as the filters narrow them, a marketplace's together.
    pub(crate) fn listed(&self) -> Vec<Entry<'_>> {
        let screen = self.market();
        let needle = screen.list.filter.trim().to_lowercase();
        let markets = self.markets();
        let mut listed: Vec<Entry<'_>> = self
            .entries(screen.kind)
            .into_iter()
            .filter(|entry| {
                screen
                    .from
                    .as_deref()
                    .is_none_or(|from| from == entry.market())
                    && entry.shown(screen.shown)
                    && (needle.is_empty() || entry.matches(&needle))
            })
            .collect();
        listed.sort_by_key(|entry| markets.iter().position(|market| *market == entry.market()));
        listed
    }

    pub(crate) fn selected_entry(&self) -> Option<Entry<'_>> {
        self.listed().get(self.market().list.selected).copied()
    }

    pub(crate) fn selected_plugin(&self) -> Option<&MarketplacePluginSummary> {
        match self.selected_entry()? {
            Entry::Plugin(plugin) => Some(plugin),
            Entry::Extension(_) => None,
        }
    }

    pub(crate) fn selected_extension(&self) -> Option<ExtensionEntry<'_>> {
        match self.selected_entry()? {
            Entry::Extension(extension) => Some(extension),
            Entry::Plugin(_) => None,
        }
    }

    /// The marketplace the drawer describes: the one chosen, while the
    /// keyboard is on the menu that chose it.
    pub(crate) fn market_in_front(&self) -> Option<&str> {
        (self.market().pane == Pane::Menu)
            .then_some(self.market().from.as_deref())
            .flatten()
    }

    /// The registration of [`Self::market_in_front`]; the direct installs
    /// have none.
    pub(crate) fn market_summary(&self) -> Option<&MarketplaceSummary> {
        let name = self.market_in_front()?;
        self.summary_of(name)
    }

    pub(crate) fn summary_of(&self, market: &str) -> Option<&MarketplaceSummary> {
        self.remembered
            .marketplaces
            .iter()
            .find(|summary| summary.name == market)
    }

    /// What `plugin` is installed and inspected by: `name@market`, except
    /// for a direct install, whose identity is its package's own.
    pub(crate) fn marketplace_plugin_id(&self, plugin: &MarketplacePluginSummary) -> String {
        if plugin.marketplace != LOCAL {
            return format!("{}@{}", plugin.name, plugin.marketplace);
        }
        self.remembered
            .plugins
            .iter()
            .find(|installed| installed.active_name == plugin.name)
            .map(|installed| installed.id.clone())
            .unwrap_or_else(|| plugin.name.clone())
    }

    fn entry_id(&self, entry: Entry<'_>) -> String {
        match entry {
            Entry::Plugin(plugin) => self.marketplace_plugin_id(plugin),
            Entry::Extension(extension) => extension.id(),
        }
    }

    pub(crate) fn selected_id(&self) -> Option<String> {
        Some(self.entry_id(self.selected_entry()?))
    }

    /// Selects the card `id` names, wherever a new list put it; one it no
    /// longer holds leaves the selection as near as it can stand.
    pub(crate) fn select_id(&mut self, id: Option<&str>) {
        match id.and_then(|id| self.position_of(id)) {
            Some(position) => self.remembered.market.list.selected = position,
            None => self.clamp_list_selection(Route::Marketplace),
        }
    }

    fn position_of(&self, id: &str) -> Option<usize> {
        self.listed()
            .into_iter()
            .position(|entry| self.entry_id(entry) == id)
    }

    /// What the selected plugin brings, a kind at a time, once it was read.
    pub(crate) fn selected_resources(
        &self,
    ) -> Option<Vec<(CapabilityKind, Vec<&PluginCapability>)>> {
        let id = self.marketplace_plugin_id(self.selected_plugin()?);
        self.plugin_resources
            .get(&id)
            .map(|resources| resource_groups(resources))
    }

    /// The resource being read, while the plugin selected still brings it.
    pub(crate) fn resource_in_front(&self) -> Option<&PluginCapability> {
        let screen = self.market();
        let identity = screen
            .resource
            .as_deref()
            .filter(|_| screen.pane == Pane::Resource)?;
        self.selected_resources()?
            .into_iter()
            .flat_map(|(_, resources)| resources)
            .find(|resource| resource.identity == identity)
    }

    /// Whether there is more than one marketplace to choose from.
    pub(crate) fn chooses_marketplace(&self) -> bool {
        self.markets().len() > 1
    }

    pub(crate) fn menu_rows(&self) -> Vec<MenuRow> {
        let mut rows = Kind::ALL.map(MenuRow::Kind).to_vec();
        if self.chooses_marketplace() {
            rows.push(MenuRow::From(None));
            rows.extend(
                self.markets()
                    .into_iter()
                    .map(|market| MenuRow::From(Some(market.to_owned()))),
            );
        }
        rows
    }

    pub(crate) fn menu_chosen(&self, row: &MenuRow) -> bool {
        match row {
            MenuRow::Kind(kind) => *kind == self.market().kind,
            MenuRow::From(from) => *from == self.market().from,
        }
    }

    /// Chooses `row` of the menu and leaves the keyboard on it.
    pub(crate) fn choose_menu_row(&mut self, row: MenuRow) {
        let screen = &mut self.remembered.market;
        match &row {
            MenuRow::Kind(kind) => screen.kind = *kind,
            MenuRow::From(from) => screen.from.clone_from(from),
        }
        screen.cursor = row;
        screen.pane = Pane::Menu;
        screen.list.selected = 0;
    }

    pub(crate) fn show(&mut self, shown: Shown) {
        let screen = &mut self.remembered.market;
        screen.shown = shown;
        screen.pane = Pane::Shown;
        screen.list.selected = 0;
    }

    pub(crate) fn select_card(&mut self, position: usize) {
        let screen = &mut self.remembered.market;
        screen.list.selected = position;
        screen.pane = Pane::Cards;
    }

    /// Reads `identity` in the drawer, or puts the one being read away.
    pub(crate) fn read_resource(&mut self, identity: Option<String>) {
        let screen = &mut self.remembered.market;
        screen.pane = if identity.is_some() {
            Pane::Resource
        } else {
            Pane::Cards
        };
        screen.resource = identity;
    }

    /// `↑↓`.
    pub(crate) fn market_move(&mut self, delta: isize) {
        match self.market().pane {
            Pane::Menu => {
                let rows = self.menu_rows();
                let here = rows.iter().position(|row| *row == self.market().cursor);
                let next = step_within(here.unwrap_or(0), delta, rows.len());
                self.remembered.market.cursor = rows[next].clone();
            }
            Pane::Shown => self.remembered.market.pane = Pane::Cards,
            Pane::Cards => {
                self.move_selection(delta);
                self.selection_moved_at = Some(std::time::Instant::now());
            }
            Pane::Resource => {
                let all: Vec<String> = self
                    .selected_resources()
                    .unwrap_or_default()
                    .into_iter()
                    .flat_map(|(_, resources)| resources)
                    .map(|resource| resource.identity.clone())
                    .collect();
                let here = all
                    .iter()
                    .position(|identity| Some(identity) == self.market().resource.as_ref());
                let next = step_within(here.unwrap_or(0), delta, all.len());
                self.read_resource(all.get(next).cloned());
            }
        }
    }

    /// `→`: the menu hands the keys to its cards, and a plugin's card to
    /// what it brings.
    pub(crate) fn market_step_in(&mut self) {
        match self.market().pane {
            Pane::Menu if !self.listed().is_empty() => self.remembered.market.pane = Pane::Cards,
            Pane::Shown => self.show(self.market().shown.turned(true)),
            Pane::Cards => {
                let first = self
                    .selected_resources()
                    .and_then(|groups| Some(groups.first()?.1.first()?.identity.clone()));
                if first.is_some() {
                    self.read_resource(first);
                }
            }
            Pane::Menu | Pane::Resource => {}
        }
    }

    /// `←`: back out the way `→` walked in, and on to the screens' tabs.
    pub(crate) fn market_step_back(&mut self) {
        match self.market().pane {
            Pane::Menu => self.focus = Focus::Sidebar,
            Pane::Shown => self.show(self.market().shown.turned(false)),
            Pane::Cards => self.remembered.market.pane = Pane::Menu,
            Pane::Resource => self.read_resource(None),
        }
    }

    /// `tab`: to the choice over the cards and then the screens' tabs, and
    /// `shift+tab` back.
    pub(crate) fn market_next_field(&mut self, forward: bool) {
        let screen = &mut self.remembered.market;
        match (screen.pane, forward) {
            (Pane::Shown, true) | (Pane::Menu | Pane::Cards | Pane::Resource, false) => {
                self.focus = Focus::Sidebar;
            }
            (Pane::Shown, false) => screen.pane = Pane::Cards,
            (_, true) => screen.pane = Pane::Shown,
        }
    }

    pub(crate) fn market_activate(&mut self) -> Intent {
        match self.market().pane {
            Pane::Menu => {
                let row = self.market().cursor.clone();
                self.choose_menu_row(row);
                Intent::None
            }
            Pane::Shown => {
                if !self.listed().is_empty() {
                    self.remembered.market.pane = Pane::Cards;
                }
                Intent::None
            }
            Pane::Cards | Pane::Resource => match self.primary_offer() {
                Some(offer) => self.act(offer.action),
                None => Intent::None,
            },
        }
    }

    /// What Enter does, in the footer's word, or `None` where it does nothing.
    pub(crate) fn market_activate_label(&self) -> Option<String> {
        match self.market().pane {
            Pane::Menu => (!self.menu_chosen(&self.market().cursor)).then(|| "choose".to_owned()),
            Pane::Shown => (!self.listed().is_empty()).then(|| "cards".to_owned()),
            Pane::Cards | Pane::Resource => self
                .primary_offer()
                .filter(ActionOffer::is_available)
                .map(|offer| offer.action.label().to_lowercase()),
        }
    }

    /// The first thing the drawer offers, which Enter does. Where all an
    /// extension offers is its removal, Enter does nothing: it would mean
    /// enabling it, which is not known to be possible yet.
    fn primary_offer(&self) -> Option<ActionOffer> {
        let offers = self.selected_offers();
        let first = *super::view::drawer_buttons(&offers).first()?;
        let instead_of_enabling =
            self.selected_extension().is_some() && first.action == Action::RemovePlugin;
        (!instead_of_enabling).then(|| first.clone())
    }

    pub(crate) fn market_offers(&self) -> Vec<ActionOffer> {
        if self.market_in_front().is_some() {
            return self
                .market_summary()
                .map(MarketplaceSummary::offers)
                .unwrap_or_default();
        }
        match self.selected_entry() {
            Some(Entry::Plugin(plugin)) => plugin.offers(),
            Some(Entry::Extension(extension)) => self.extension_offers(extension),
            None => Vec::new(),
        }
    }

    /// Whether `action` can be done to what is selected, saying why not when
    /// it cannot: a key that answers nothing reads as a broken one.
    pub(crate) fn can(&mut self, action: Action) -> bool {
        let offer = self
            .market_offers()
            .into_iter()
            .find(|offer| offer.action == action);
        match offer {
            Some(offer) => {
                let refused = offer.reason().map(str::to_owned);
                if let Some(reason) = &refused {
                    self.say(reason.clone());
                }
                refused.is_none()
            }
            None => false,
        }
    }

    /// Installing, updating or removing what is selected. What may run
    /// something, or destroys, is asked about first: a plugin always, and an
    /// extension when it goes, since installing one runs nothing.
    pub(crate) fn act_on_entry(&mut self, action: Action) -> Intent {
        if !self.can(action) {
            return Intent::None;
        }
        if let Some(ExtensionEntry::Declared(summary)) = self.selected_extension() {
            let identity = summary.identity.clone();
            let verb = match action {
                Action::InstallPlugin => ExtensionVerb::Install {
                    recommended_by: self
                        .extension_project
                        .clone()
                        .filter(|_| self.recommended(&identity)),
                },
                Action::UpdatePlugin => ExtensionVerb::Update,
                _ => {
                    self.ask(Confirmation::RemoveExtension(identity), Some(1));
                    return Intent::None;
                }
            };
            return Intent::Extension(verb, identity);
        }
        if let Some(plugin) = self.selected_plugin() {
            let id = self.marketplace_plugin_id(plugin);
            let (kind, focus) = match action {
                Action::InstallPlugin => (
                    Confirmation::InstallPlugin {
                        name: plugin.name.clone(),
                        marketplace: plugin.marketplace.clone(),
                    },
                    None,
                ),
                Action::UpdatePlugin => (Confirmation::UpdatePlugin(id), None),
                _ => (Confirmation::RemovePlugin(id), Some(1)),
            };
            self.ask(kind, focus);
        }
        Intent::None
    }

    fn ask(&mut self, kind: Confirmation, focus: Option<usize>) {
        self.overlay = Overlay::Confirm { kind, focus };
    }

    /// Reading again what the marketplace in front offers.
    pub(crate) fn fetch_market(&mut self) -> Intent {
        if !self.can(Action::FetchMarketplace) {
            return Intent::None;
        }
        self.market_in_front().map_or(Intent::None, |market| {
            Intent::FetchMarketplace(market.to_owned())
        })
    }

    /// Removing a marketplace is asked about, like removing a plugin.
    pub(crate) fn confirm_market_removal(&mut self) {
        if self.can(Action::RemoveMarketplace)
            && let Some(market) = self.market_in_front()
        {
            let kind = Confirmation::RemoveMarketplace(market.to_owned());
            self.ask(kind, Some(1));
        }
    }

    /// Opens the screen on `id` of `kind` (a plugin's `name@market`, an
    /// extension's identity): now if it is listed, else as soon as the list
    /// that holds it arrives.
    pub(crate) fn reveal(&mut self, kind: Kind, id: &str) -> Intent {
        let entering = self.set_route(Route::Marketplace);
        self.focus = Focus::Content;
        let screen = &mut self.remembered.market;
        screen.kind = kind;
        screen.cursor = MenuRow::Kind(kind);
        screen.from = None;
        screen.shown = Shown::All;
        screen.list.filter.clear();
        self.revealing = Some((kind, id.to_owned()));
        self.reveal_pending();
        entering
    }

    pub(crate) fn reveal_pending(&mut self) {
        let Some((kind, id)) = &self.revealing else {
            return;
        };
        if self.market().kind != *kind {
            return;
        }
        if let Some(position) = self.position_of(id) {
            self.select_card(position);
            self.revealing = None;
        }
    }

    /// The detail the drawer is missing for the plugin selected, or
    /// `Intent::None`: an installed one's deliveries come from its package,
    /// another's from its marketplace.
    pub(crate) fn plugin_inspect_intent(&self) -> Intent {
        let Some(plugin) = self.selected_plugin() else {
            return Intent::None;
        };
        if plugin.installed {
            let id = self.marketplace_plugin_id(plugin);
            let known = self
                .plugin_detail
                .as_ref()
                .is_some_and(|detail| detail.plugin.id == id);
            return if known {
                Intent::None
            } else {
                Intent::InspectPlugin(id)
            };
        }
        let known = self.marketplace_detail.as_ref().is_some_and(|detail| {
            detail.summary.name == plugin.name && detail.summary.marketplace == plugin.marketplace
        });
        if known {
            Intent::None
        } else {
            Intent::InspectMarketplacePlugin {
                name: plugin.name.clone(),
                marketplace: plugin.marketplace.clone(),
            }
        }
    }
}
