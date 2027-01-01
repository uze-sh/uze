//! A view's `header`: what it puts in the regions its surface's header has,
//! and whether the host can keep what it promises there.
//!
//! The first pass reads each region into a [`Fill`] and refuses what is not
//! written the one way it is. What a node there may be depends on the
//! surfaces that draw the view and on the manifest's actions, and it may
//! come through a template, so it is judged with the whole view in hand.

use kdl::{KdlDocument, KdlNode, KdlValue};
use uze_contract::{
    Binding, Clean, CompiledView, Fill, HEADER, HEADER_NODE_MAX, HEADER_REFUSED_PROPS, Item, Node,
    NodeName, Output, REGIONS, Region, RegionSpec, Slot, SourceKind, SurfaceDecl, region_of,
};

use super::{Compiler, Within};
use crate::capability::extension::document::{
    Place, accepts, count, entries, nearest, refuse_extra, spelled,
};

/// What is wrong, and what to write instead.
type Fault = (String, String);

/// A node standing in the header, where to say what is wrong with it, and
/// the template that places it there.
struct Standing<'v> {
    node: &'v Node,
    offset: usize,
    template: Option<&'v str>,
}

impl Compiler<'_, '_> {
    pub(super) fn header(&mut self, node: &KdlNode) {
        let parts = entries(node, self.report);
        for arg in &parts.args {
            self.report.on(
                *arg,
                format!("`{HEADER}` takes no arguments"),
                Some("write `title #false` inside it to leave the title out".to_owned()),
            );
        }
        refuse_extra(node, &parts, usize::MAX, &[], true, self.report);
        if self.header.replace(node.offset()).is_some() {
            self.report.on(
                node,
                format!("a view has one `{HEADER}`"),
                Some("keep one, holding every region".to_owned()),
            );
            return;
        }
        let Some(regions) = held(node) else {
            self.report.on(
                node,
                format!("`{HEADER}` holds nothing"),
                Some(format!(
                    "write `title` or `trailing` in it, or remove it: a view without a `{HEADER}` \
                     is headed by its surface's title"
                )),
            );
            return;
        };
        self.refuse_answered_views(node);
        for written in regions {
            let name = written.name().value();
            let Some(region) = Region::in_header(name) else {
                self.unknown_region(written, name);
                continue;
            };
            if self.view.regions.contains_key(&region) {
                self.report.on(
                    written,
                    format!("`{name}` is written twice in this `{HEADER}`"),
                    Some("keep one".to_owned()),
                );
                continue;
            }
            self.refuse_surfaces_without(region, written);
            let Some(spec) = REGIONS.iter().find(|spec| spec.region == region) else {
                continue;
            };
            if let Some(fill) = self.fill(written, spec) {
                self.view.regions.insert(region, fill);
            }
        }
    }

    fn unknown_region(&mut self, node: &KdlNode, name: &str) {
        let mut known: Vec<&str> = REGIONS.iter().map(|spec| spec.region.name()).collect();
        known.dedup();
        self.report.on(
            node,
            format!("`{HEADER}` has no `{name}`"),
            Some(match nearest(name, &known) {
                Some(near) => format!("did you mean `{near}`?"),
                None => accepts(&known),
            }),
        );
    }

    fn drawn_by(&self) -> impl Iterator<Item = &SurfaceDecl> {
        let file = self.view.file.as_str();
        self.manifest
            .surfaces
            .iter()
            .filter(move |surface| surface.view == file)
    }

    /// What a source answers as a whole view replaces this one, its header
    /// with it.
    fn refuse_answered_views(&mut self, node: &KdlNode) {
        let answered = self.drawn_by().find_map(|surface| {
            let source = self.manifest.source(&surface.source)?;
            let composed = source.output == Output::View;
            let resident = matches!(source.kind, SourceKind::Resident(_));
            (composed || resident).then(|| (surface.id.clone(), source.id.clone()))
        });
        if let Some((surface, source)) = answered {
            self.report.on(
                node,
                format!(
                    "the surface `{surface}` draws the view its source `{source}` answers, and a \
                     `{HEADER}` in this one would never be drawn"
                ),
                Some(format!("remove the `{HEADER}`")),
            );
        }
    }

    /// Refuses a region one of the view's surfaces does not have: drawing
    /// it on the others alone would change that one the day it gains it.
    fn refuse_surfaces_without(&mut self, region: Region, written: &KdlNode) {
        let without = self
            .drawn_by()
            .find(|surface| region_of(region, surface.slot).is_none())
            .map(|surface| (surface.id.clone(), surface.slot));
        let Some((surface, slot)) = without else {
            return;
        };
        let having: Vec<String> = REGIONS
            .iter()
            .filter(|spec| spec.region == region)
            .map(|spec| format!("`slot=\"{}\"`", spec.slot.name()))
            .collect();
        self.report.on(
            written,
            format!(
                "this view is drawn by the surface `{surface}`, and a {} has no `{}` in its header",
                slot_named(slot),
                region.name()
            ),
            Some(format!(
                "only a surface with {} has one: give `{surface}` a view of its own",
                having.join(" or ")
            )),
        );
    }

    fn fill(&mut self, node: &KdlNode, spec: &RegionSpec) -> Option<Fill> {
        let name = spec.region.name();
        let parts = entries(node, self.report);
        refuse_extra(node, &parts, usize::MAX, &[], true, self.report);
        let clean = parts.props.is_empty();
        let mut refuse = |place: &dyn Fn() -> usize, said: String, write: String| {
            self.report.at(place(), said, Some(write));
            None
        };
        if let Some(extra) = parts.args.get(1) {
            return refuse(
                &|| extra.offset(),
                format!("`{name}` takes at most {}", count(1, "argument")),
                format!("remove {}", spelled(extra.value())),
            );
        }
        let block = node.children();
        let Some(arg) = parts.args.first() else {
            let Some(nodes) = held(node) else {
                let (said, write) = nothing_held(spec, block.is_some());
                return refuse(&|| node.offset(), said, write);
            };
            return self.region_nodes(nodes, spec).filter(|_| clean);
        };
        if block.is_some() {
            return refuse(
                &|| node.offset(),
                format!("`{name}` has both {} and a block", spelled(arg.value())),
                "keep one: the text, or the node that stands in its place".to_owned(),
            );
        }
        match arg.value() {
            KdlValue::Bool(false) if spec.hides => clean.then_some(Fill::Hidden),
            KdlValue::Bool(false) => refuse(
                &|| node.offset(),
                format!("`{name}` is empty unless the view fills it"),
                format!("remove `{name}`"),
            ),
            KdlValue::String(text) if spec.text => match self.text(text, arg) {
                Ok(Binding::Literal(_)) if Clean::label(text).as_str().trim().is_empty() => {
                    let (said, write) = nothing_held(spec, false);
                    self.report.on(node, said, Some(write));
                    None
                }
                Ok(Binding::Literal(_)) => {
                    clean.then(|| Fill::Text(Clean::label(text).into_string()))
                }
                Ok(_) => {
                    self.report.on(
                        *arg,
                        format!("a `{name}` is fixed text, and `{text}` reads data"),
                        Some(
                            "write the name here, and what changes in a `Text` inside `trailing`"
                                .to_owned(),
                        ),
                    );
                    None
                }
                Err((said, write)) => {
                    self.report.on(*arg, said, write);
                    None
                }
            },
            other => refuse(
                &|| arg.offset(),
                format!("`{name}` is not {}", spelled(other)),
                written_as(spec),
            ),
        }
    }

    fn region_nodes(&mut self, nodes: &[KdlNode], spec: &RegionSpec) -> Option<Fill> {
        let within = Within {
            each: 0,
            template: None,
        };
        let mut items = Vec::new();
        for node in nodes {
            let text_in_a_title = spec.text && node.name().value() == NodeName::Text.as_str();
            if text_in_a_title {
                self.report.on(
                    node,
                    format!(
                        "a `{}` is drawn in one style, the host's",
                        spec.region.name()
                    ),
                    Some("write `title \"…\"`, with no `Text` around it".to_owned()),
                );
                continue;
            }
            let parent = Some((spec.region.name(), spec.nodes));
            items.extend(self.item(node, &within, parent));
        }
        Some(Fill::Nodes(items))
    }

    /// The header's nodes, each `use` walked: one placed by a template is
    /// judged where the template is used.
    pub(super) fn judge_header(&mut self) {
        let mut faults: Vec<(usize, Fault)> = Vec::new();
        let mut tabs = 0;
        for standing in standing(&self.view) {
            let node = standing.node;
            let mut said = self.node_faults(node);
            if node.name == NodeName::Tabs {
                tabs += 1;
                if tabs > 1 {
                    said.push((
                        "a header has one `Tabs`: the tab keys would reach only the first"
                            .to_owned(),
                        "keep one, and move the other to the body".to_owned(),
                    ));
                }
            }
            faults.extend(said.into_iter().map(|(said, write)| {
                let said = match standing.template {
                    Some(template) => format!("through the template `{template}`, {said}"),
                    None => said,
                };
                (standing.offset, (said, write))
            }));
        }
        for (offset, (said, write)) in faults {
            self.report.at(offset, said, Some(write));
        }
    }

    fn node_faults(&self, node: &Node) -> Vec<Fault> {
        let name = node.name;
        let mut faults: Vec<Fault> = HEADER_REFUSED_PROPS
            .iter()
            .filter(|prop| match **prop {
                "each" => node.each.is_some(),
                prop => node.props.contains_key(prop),
            })
            .map(|prop| refused_prop(name, prop))
            .collect();
        match node.props.get("min-width") {
            Some(_) if name == NodeName::Tabs => faults.push((
                "`Tabs` in a header takes no `min-width`: its tabs are what it is wide".to_owned(),
                "remove `min-width`".to_owned(),
            )),
            Some(Binding::Literal(width)) if width.as_u64() > Some(HEADER_NODE_MAX.into()) => {
                faults.push((
                    format!("`{name}` in a header is at most {HEADER_NODE_MAX} cells wide"),
                    format!("write `min-width={HEADER_NODE_MAX}` or less"),
                ));
            }
            _ => {}
        }
        if name == NodeName::Tabs && !node.props.contains_key("id") {
            faults.push((
                "`Tabs` in a header needs an `id`, which the body shows itself by".to_owned(),
                "write `id=\"tab\"`, and `show=\"ui.tab=…\"` on what each tab draws".to_owned(),
            ));
        }
        if name == NodeName::Button {
            faults.extend(self.button_faults(node));
        }
        faults
    }

    /// A button that leaves a narrow row is reached by its action's key, so
    /// the action has one, and the two do the same thing.
    fn button_faults(&self, node: &Node) -> Vec<Fault> {
        let mut faults = Vec::new();
        if node.props.contains_key("item") {
            faults.push((
                "a `Button` in a header takes no `item`: its key runs the action on the row \
                 chosen in the surface, and a click does the same"
                    .to_owned(),
                "remove `item`".to_owned(),
            ));
        }
        let Some(Binding::Literal(serde_json::Value::String(id))) = node.props.get("action") else {
            faults.push((
                "a `Button` in a header names no action".to_owned(),
                "write `action=\"…\"`, one the manifest declares with a `key`".to_owned(),
            ));
            return faults;
        };
        let Some(action) = self.manifest.action(id) else {
            faults.push((
                format!("the manifest declares no action `{id}`"),
                format!("declare it with a key: `action \"{id}\" … key=\"ctrl-r\"`"),
            ));
            return faults;
        };
        if let Some(other) = self.drawn_by().find(|surface| surface.id != action.on) {
            faults.push((
                format!(
                    "the action `{id}` is on the surface `{}`, and this view is drawn by `{}`",
                    action.on, other.id
                ),
                format!("declare an action with `on=\"{}\"`", other.id),
            ));
        }
        match &action.key {
            None => faults.push((
                format!(
                    "the action `{id}` has no key, and a button that does not fit the row has to \
                     be reached by one"
                ),
                format!("write `key=\"ctrl-r\"` on the action `{id}` in the manifest"),
            )),
            Some(key) if key.is_bare() => faults.push((
                format!(
                    "the action `{id}` has the key `{key}`, which is typed to the agent beside a \
                     drawer"
                ),
                format!(
                    "write a function key or one with ctrl or alt, such as `key=\"ctrl-{key}\"`"
                ),
            )),
            Some(_) => {}
        }
        faults
    }
}

/// Every node standing in `view`'s header, through its templates.
fn standing(view: &CompiledView) -> Vec<Standing<'_>> {
    fn walk<'v>(
        view: &'v CompiledView,
        items: &'v [Item],
        through: Option<(&'v str, usize)>,
        into: &mut Vec<Standing<'v>>,
    ) {
        for item in items {
            match item {
                Item::Node(node) => into.push(Standing {
                    node,
                    offset: through.map_or(node.span.offset, |(_, offset)| offset),
                    template: through.map(|(template, _)| template),
                }),
                Item::Use { template, span } => {
                    let held = view.templates.get(template).map_or(&[][..], Vec::as_slice);
                    let through = through.unwrap_or((template, span.offset));
                    walk(view, held, Some(through), into);
                }
            }
        }
    }
    let mut into = Vec::new();
    for (region, items) in view.parts() {
        if region.is_some() {
            walk(view, items, None, &mut into);
        }
    }
    into
}

fn held(node: &KdlNode) -> Option<&[KdlNode]> {
    node.children()
        .map(KdlDocument::nodes)
        .filter(|nodes| !nodes.is_empty())
}

fn nothing_held(spec: &RegionSpec, block: bool) -> Fault {
    let name = spec.region.name();
    let said = match block {
        true => format!("`{name}` holds nothing"),
        false => format!("`{name}` says nothing"),
    };
    (said, format!("{}, or remove `{name}`", written_as(spec)))
}

fn written_as(spec: &RegionSpec) -> String {
    let name = spec.region.name();
    let mut ways = Vec::new();
    if spec.text {
        ways.push(format!("`{name} \"…\"`"));
    }
    if spec.hides {
        ways.push(format!("`{name} #false`"));
    }
    ways.push(format!("`{name} {{ {} … }}`", spec.nodes[0]));
    format!("write {}", ways.join(", "))
}

fn refused_prop(name: NodeName, prop: &str) -> Fault {
    let said = match prop {
        "each" => "how many nodes stand there never depends on data",
        "grow" => "the host shares the row",
        "sticky" => "a header never scrolls",
        "primary" => "the button a surface means to be pressed next belongs to its body",
        _ => "the host cuts what does not fit",
    };
    (
        format!("`{name}` in a header takes no `{prop}`: {said}"),
        match prop {
            "each" => "write each node, with `when` on one drawn only at times".to_owned(),
            prop => format!("remove `{prop}`"),
        },
    )
}

fn slot_named(slot: Slot) -> String {
    match slot {
        Slot::Status => "status row".to_owned(),
        Slot::Bar => "bar item".to_owned(),
        slot => slot.name().to_owned(),
    }
}
