//! The pages a surface may open: the sites the operator allowed, and what
//! each thing drawn on it would open now.
//!
//! Every address is judged here against the sites the host handed over, and
//! the host hands over none until the operator allowed some. It judges again
//! when one is about to open.

use std::collections::{BTreeMap, BTreeSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use serde_json::Value;
use uze_contract::{ActionDecl, AddressRefused, Does, WebAddress};

use super::DeclaredExtension;
use super::action::reads_the_item;
use super::bind::{Act, Built};
use crate::view::{Node, NodeAct, NodeKind, ViewHit};

/// Something drawn on a surface that opens a page when it is pressed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page {
    /// The press that opens it.
    pub hit: ViewHit,
    pub address: WebAddress,
    /// The address with the values of its form left blank, where a form
    /// sends it: what of it is not the person's own typing.
    pub untyped: Option<String>,
}

impl Page {
    /// Whether this is the page `was` is, but for what the person typed
    /// since.
    pub fn is_still(&self, was: &Page) -> bool {
        match (&self.untyped, &was.untyped) {
            (Some(now), Some(before)) => now == before && self.address.host() == was.address.host(),
            _ => self.address == was.address,
        }
    }
}

impl DeclaredExtension {
    /// The sites it may open a page of from now on, in place of those
    /// before: a link to any other is text.
    pub fn allow_sites(&mut self, sites: BTreeSet<String>) {
        if self.sites != sites {
            self.sites = sites;
            self.generation += 1;
        }
    }

    /// Everything `surface` last drew that opens a page, and the page.
    pub fn pages(&self, surface: &str) -> Vec<Page> {
        if self.sites.is_empty() {
            return Vec::new();
        }
        self.with_built(surface, self.last_space(surface), |built| {
            built
                .acts
                .iter()
                .flat_map(|(node, act)| presses_of(*node, act))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
        .into_iter()
        .filter_map(|hit| self.page_at(surface, hit))
        .collect()
    }

    /// The page `hit` would open on `surface` as it was last drawn, when it
    /// would open one.
    pub fn page_at(&self, surface: &str, hit: ViewHit) -> Option<Page> {
        let ViewHit::Node { node, act: how } = hit else {
            return None;
        };
        if self.sites.is_empty() {
            return None;
        }
        let opens = self.with_built(surface, self.last_space(surface), |built| {
            let act = built.acts.get(&node)?;
            // Asked of every row at each frame: a row's item is copied only
            // for an action that opens a page.
            match action_of(act, how) {
                Some(action) if self.opens_a_page(action).is_none() => None,
                _ => Opens::of(act, how),
            }
        })??;
        let mut untyped = None;
        let address = match opens {
            Opens::Link(address) => address,
            Opens::OnChosen { action } => {
                let item = self.selected_item(surface).unwrap_or_default();
                self.page_of(surface, &action, &item, &Value::Null)?
            }
            Opens::Action { action, item, form } => {
                let (declared, template) = self.opens_a_page(&action)?;
                let form = form.map_or(Value::Null, |fields| {
                    let typed = self.form_read(surface, declared, &fields);
                    let blank = typed.keys().map(|id| (id.clone(), Value::from("")));
                    let blank = Value::Object(blank.collect());
                    let scope = self.reading_scope(surface, declared, &item, &blank);
                    untyped = Some(self.resolve_scoped(surface, template, &scope));
                    Value::Object(typed)
                });
                self.page_of(surface, &action, &item, &form)?
            }
        };
        Some(Page {
            hit,
            address,
            untyped,
        })
    }

    /// The page Enter would open on `surface`.
    pub fn page_of_enter(&self, surface: &str) -> Option<Page> {
        self.page_at(surface, self.hit_of_enter(surface)?)
    }

    /// What Enter would press on `surface`: the control that has the keys,
    /// or the row chosen where none has.
    pub fn hit_of_enter(&self, surface: &str) -> Option<ViewHit> {
        let space = self.last_space(surface);
        let hit = self.with_built(surface, space, |built| {
            match self.focused_node(surface, built) {
                Some(node) => Some(ViewHit::Node {
                    node,
                    act: NodeAct::Press,
                }),
                None => {
                    let last = self.ui.get(surface).and_then(|ui| ui.get(super::LAST_LIST));
                    match built.list_of_the_keys(last)? {
                        (
                            node,
                            Act::Rows {
                                selected: Some(row),
                                ..
                            },
                        ) => Some(ViewHit::Node {
                            node,
                            act: NodeAct::Row(*row),
                        }),
                        _ => None,
                    }
                }
            }
        });
        hit.flatten()
    }

    /// The page each action of `surface` would open now if its key were
    /// pressed, by the action, for those that would open one.
    pub fn pages_of_keys(&self, surface: &str) -> Vec<(String, WebAddress)> {
        let item = self.selected_item(surface).unwrap_or_default();
        let mut pages = self.pages_on(surface, &item);
        pages.retain(|(action, _)| self.answers(surface, action));
        pages
    }

    /// [`Self::pages_of_keys`], were `row` the one chosen in the list whose
    /// chosen row an action's key acts on.
    pub fn pages_of_row(&self, surface: &str, row: usize) -> Vec<(String, WebAddress)> {
        let item = self.with_built(surface, self.last_space(surface), |built| {
            match built
                .acts
                .values()
                .find(|act| matches!(act, Act::Rows { .. }))
            {
                Some(Act::Rows { items, .. }) => items.get(row).cloned(),
                _ => None,
            }
        });
        item.flatten()
            .map_or_else(Vec::new, |item| self.pages_on(surface, &item))
    }

    /// The list whose chosen row an action's key acts on, by its node, and
    /// the row chosen in it.
    pub fn list_of_keys(&self, surface: &str) -> Option<(usize, Option<usize>)> {
        self.with_built(surface, self.last_space(surface), |built| {
            built.acts.iter().find_map(|(node, act)| match act {
                Act::Rows { selected, .. } => Some((*node, *selected)),
                _ => None,
            })
        })?
    }

    /// The page each action offered on `surface` would open on `item`.
    fn pages_on(&self, surface: &str, item: &Value) -> Vec<(String, WebAddress)> {
        if self.sites.is_empty() {
            return Vec::new();
        }
        self.compiled
            .manifest
            .actions
            .iter()
            .filter(|action| action.on == surface && matches!(action.does, Does::OpenUrl(_)))
            .filter_map(|action| {
                let address = self.page_of(surface, &action.id, item, &Value::Null)?;
                Some((action.id.clone(), address))
            })
            .collect()
    }

    /// The template of the address `action` opens, when it opens one.
    fn opens_a_page(&self, action: &str) -> Option<(&ActionDecl, &str)> {
        let declared = self.compiled.manifest.action(action)?;
        match &declared.does {
            Does::OpenUrl(template) => Some((declared, template)),
            _ => None,
        }
    }

    fn page_of(
        &self,
        surface: &str,
        action: &str,
        item: &Value,
        form: &Value,
    ) -> Option<WebAddress> {
        let (declared, template) = self.opens_a_page(action)?;
        if (item.is_null() && reads_the_item(declared)) || self.rows_of_another_directory(surface) {
            return None;
        }
        let scope = self.reading_scope(surface, declared, item, form);
        self.address_of(surface, template, &scope).ok()
    }

    /// The address `template` gives against `scope`, or why it is none this
    /// extension may open.
    pub(super) fn address_of(
        &self,
        surface: &str,
        template: &str,
        scope: &Value,
    ) -> Result<WebAddress, AddressRefused> {
        WebAddress::read(&self.resolve_scoped(surface, template, scope), &self.sites)
    }

    /// Says on each link of `surface` what it is known by from one frame to
    /// the next, for a terminal to take its cells as one link.
    pub(super) fn name_the_links(&self, surface: &str, built: &mut Built) {
        let links: BTreeMap<usize, u64> = built
            .controls
            .iter()
            .filter(|control| matches!(built.acts.get(&control.node), Some(Act::Link { .. })))
            .map(|control| {
                let mut digest = DefaultHasher::new();
                let whose = self.compiled.identity.to_string();
                (whose, surface, &control.name).hash(&mut digest);
                (control.node, digest.finish())
            })
            .collect();
        if !links.is_empty() {
            known_by(&mut built.root, &links);
        }
    }
}

fn known_by(node: &mut Node, links: &BTreeMap<usize, u64>) {
    if let NodeKind::Text {
        link: Some(link), ..
    } = &mut node.kind
        && let Some(named) = links.get(&node.id)
    {
        link.known_by = *named;
    }
    for child in &mut node.children {
        known_by(child, links);
    }
}

/// What a press opens, if what it runs turns out to open a page.
enum Opens {
    Link(WebAddress),
    Action {
        action: String,
        item: Value,
        /// The fields a form would send with it, by id and key.
        form: Option<Vec<(String, String)>>,
    },
    OnChosen {
        action: String,
    },
}

impl Opens {
    /// What `how` on `act` opens or runs.
    fn of(act: &Act, how: NodeAct) -> Option<Opens> {
        let runs = |action: &str, item: &Value| Opens::Action {
            action: action.to_owned(),
            item: item.clone(),
            form: None,
        };
        match (act, how) {
            (Act::Link { address }, NodeAct::Press) => Some(Opens::Link(address.clone())),
            (Act::Button { action, item }, NodeAct::Press) => Some(runs(action, item)),
            (Act::OnChosen { action }, NodeAct::Press) => Some(Opens::OnChosen {
                action: action.clone(),
            }),
            (
                Act::Form {
                    action,
                    item,
                    fields,
                },
                NodeAct::Press,
            ) => Some(Opens::Action {
                action: action.clone(),
                item: item.clone(),
                form: Some(fields.clone()),
            }),
            (Act::Cells { regions }, NodeAct::Region(index)) => {
                regions.get(index).map(|(action, item)| runs(action, item))
            }
            (
                Act::Rows {
                    action: Some(action),
                    items,
                    ..
                },
                NodeAct::Row(index),
            ) => items.get(index).map(|item| runs(action, item)),
            _ => None,
        }
    }
}

/// The action `how` on `act` runs, when it runs one.
fn action_of(act: &Act, how: NodeAct) -> Option<&str> {
    match (act, how) {
        (
            Act::Button { action, .. } | Act::OnChosen { action } | Act::Form { action, .. },
            NodeAct::Press,
        ) => Some(action),
        (Act::Cells { regions }, NodeAct::Region(index)) => {
            regions.get(index).map(|(action, _)| action.as_str())
        }
        (Act::Rows { action, .. }, NodeAct::Row(_)) => action.as_deref(),
        _ => None,
    }
}

/// Every press `act`, the meaning of `node`, may open a page with.
fn presses_of(node: usize, act: &Act) -> Vec<ViewHit> {
    let hows = match act {
        Act::Cells { regions } => (0..regions.len()).map(NodeAct::Region).collect(),
        Act::Rows { items, .. } => (0..items.len()).map(NodeAct::Row).collect(),
        _ => vec![NodeAct::Press],
    };
    hows.into_iter()
        .map(|act| ViewHit::Node { node, act })
        .collect()
}
