//! The binder: a compiled view, its data and the UI state, into a tree of
//! [`view::Node`]s, with what each interactive node means and the trace of
//! how it was reached.
//!
//! One walk over the compiled items does all three, so what is drawn, what
//! a click on it does and what the inspector says about it can never
//! disagree.

use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use serde_json::Value;
use uze_contract::binding::is_present;
use uze_contract::compiled::Node as Compiled;
use uze_contract::{
    Binding, Clean, CompiledView, Condition, EXPANSION_MAX, Fill, Item, NodeName, Path, Region,
    Scope, TextPart, WebAddress,
};

use super::media::{Held, Lookup, MediaKey, Playing};
use super::time::since_ms;
use super::trace::{Absence, TraceNode};
use super::value::{Env, Scopes, as_count, as_flag, as_number, as_role, path_text, scalar_text};
use crate::view::{
    self, Align, CellGlyph, CellRegion, ChartKind, Header, Heading, NodeKind, Role, Segment, Tab,
};

/// The most nodes one tree holds. Past it the build stops and says so:
/// two nested `each` over a large answer would otherwise draw (and cost)
/// without bound (D28).
pub const NODE_CAP: usize = 2_000;

/// The most rows and columns a `Cells` grid draws, and regions it binds:
/// past them the rest is left out, as a log's lines are counted.
const CELLS_ROWS_MAX: usize = 200;
const CELLS_COLUMNS_MAX: usize = 400;
const REGIONS_MAX: usize = 1_000;

/// The property that makes a `Text` a link.
const HREF: &str = "href";

/// The rows an `Image` takes when it names no `height`, and the most a
/// picture or a sprite is given.
const IMAGE_ROWS: u16 = 8;
const MEDIA_ROWS_MAX: u16 = 64;

/// How deep `use` may nest. The compiler refuses a cycle; this keeps a
/// view compiled by something else from recursing without end.
const TEMPLATE_DEPTH: usize = 16;

/// What a gesture on a node means, by the node's id.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Act {
    /// A tab sets `key` to its value.
    Tabs {
        key: String,
        values: Vec<String>,
        active: usize,
    },
    /// Flipping sets `key` to the other of `true` and `false`.
    Toggle { key: String, on: bool },
    /// Pressing records `action` with the `item` it would receive.
    Button { action: String, item: Value },
    /// Pressing opens the page at `address`, as it was bound.
    Link { address: WebAddress },
    /// Pressing records `action` on the row chosen in the surface, as the
    /// action's key does.
    OnChosen { action: String },
    /// A click in a region of a `Cells` records its `action` with its
    /// `item`, by the region's index.
    Cells { regions: Vec<(String, Value)> },
    /// Rows to choose, a list's or a table's: choosing one sets `key` to
    /// its index.
    Rows {
        key: String,
        rows: usize,
        selected: Option<usize>,
        /// What a click on a row runs, handed that row's item.
        action: Option<String>,
        /// The item each row was drawn from, `null` for a row no `each`
        /// repeated: what an action on the selection receives.
        items: Vec<Value>,
    },
    /// Stepping sets `key` to the next (or previous) of `values`.
    Select {
        key: String,
        values: Vec<String>,
        chosen: usize,
    },
    /// Typing sets `key`; Enter inside a form sends the form whose node
    /// is `form`.
    Field { key: String, form: Option<usize> },
    /// Sending records `action` with `item` and the values of `fields`,
    /// by each field's id and the key its value is held under.
    Form {
        action: String,
        item: Value,
        fields: Vec<(String, String)>,
    },
}

impl Act {
    /// Whether a gesture on it runs `action` as its key would: with
    /// something of its own to hand over, only while a row is chosen whose
    /// item, `chosen`, the key hands over instead.
    pub(super) fn is_the_control_of(&self, action: &str, chosen: Option<&Value>) -> bool {
        let holds = chosen.is_some_and(|item| !item.is_null());
        let on_its_own = |own: &str, item: &Value| own == action && (holds || item.is_null());
        match self {
            Self::OnChosen { action: own } => own == action,
            Self::Button { action: own, item } => on_its_own(own, item),
            Self::Cells { regions } => regions.iter().any(|(own, item)| on_its_own(own, item)),
            Self::Rows { action: own, .. } => chosen.is_some() && own.as_deref() == Some(action),
            // A key has none of what a form holds: it is sent through itself.
            Self::Form { .. }
            | Self::Link { .. }
            | Self::Tabs { .. }
            | Self::Toggle { .. }
            | Self::Select { .. }
            | Self::Field { .. } => false,
        }
    }
}

/// A node focus stops at: a link, a `Button`, a `Toggle`, a `Select`, a
/// `Field` or the button of a `Form`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Control {
    pub node: usize,
    /// What focus remembers it by. Never where it stands among the others: a
    /// row that comes, goes or moves leaves every other control its name.
    pub name: String,
}

/// A control as the walk met it, its name not yet its own.
struct Met<'a> {
    node: usize,
    name: String,
    about: About<'a>,
}

/// What parts a control from another of the same name.
enum About<'a> {
    /// All it is about: the items it stands in and its own.
    Items(Vec<Rc<Mark<'a>>>),
    /// Nothing but its turn: two fields of one key show one text, and a row
    /// that changed under what is typed changes neither.
    Turn,
}

/// An item controls are about, entered once however many there are. It is
/// read through only when something needs to know all it holds.
struct Mark<'a> {
    item: Cow<'a, Value>,
    digest: OnceCell<u64>,
}

impl<'a> Mark<'a> {
    fn of(item: Cow<'a, Value>) -> Rc<Self> {
        Rc::new(Self {
            item,
            digest: OnceCell::new(),
        })
    }

    fn id(&self) -> Option<String> {
        id_of(&self.item)
    }

    /// What the item is known by: its `id` when it has one, else all it
    /// holds.
    fn identity(&self) -> String {
        self.id()
            .unwrap_or_else(|| format!("{:016x}", self.digest()))
    }

    fn digest(&self) -> u64 {
        *self.digest.get_or_init(|| digest_of(&self.item))
    }
}

fn id_of(item: &Value) -> Option<String> {
    match item.get("id") {
        Some(id @ (Value::String(_) | Value::Number(_))) => Some(id.to_string()),
        _ => None,
    }
}

#[cfg(test)]
thread_local! {
    /// The bytes [`digest_of`] read on this thread: what naming a view's
    /// controls costs, as a number no machine changes.
    pub(super) static DIGESTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn digest_of(item: &Value) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let text = item.to_string();
    #[cfg(test)]
    DIGESTED.with(|digested| digested.set(digested.get() + text.len()));
    text.hash(&mut hasher);
    hasher.finish()
}

/// Gives every control a name of its own. Two of one name are parted by all
/// they are about; two about the very same are numbered out of how many
/// there are, so that one more or one fewer is none of those before.
fn told_apart(mut controls: Vec<Met<'_>>) -> Vec<Control> {
    part(&mut controls, |met, (nth, _)| match &met.about {
        About::Items(items) => {
            let all = items
                .iter()
                .fold(0_u64, |digest, item| digest.rotate_left(1) ^ item.digest());
            format!("#{all:016x}")
        }
        About::Turn if nth == 0 => String::new(),
        About::Turn => format!("#{nth}"),
    });
    part(&mut controls, |_, (nth, of)| format!("#{nth}/{of}"));
    let named = controls.into_iter().map(|met| Control {
        node: met.node,
        name: met.name,
    });
    named.collect()
}

fn part(controls: &mut [Met<'_>], mark: impl Fn(&Met<'_>, (usize, usize)) -> String) {
    let mut of: BTreeMap<String, usize> = BTreeMap::new();
    for control in controls.iter() {
        *of.entry(control.name.clone()).or_default() += 1;
    }
    let mut met: BTreeMap<String, usize> = BTreeMap::new();
    for control in controls.iter_mut().filter(|control| of[&control.name] > 1) {
        let nth = met.entry(control.name.clone()).or_default();
        let marked = mark(control, (*nth, of[&control.name]));
        *nth += 1;
        control.name.push_str(&marked);
    }
}

/// The UI key the engine keeps for itself: the list or table a row was last
/// chosen from. A `#` is no field name, so no view can read it back as
/// `ui.`.
pub(super) const LAST_LIST: &str = "#list";

/// One build of a surface.
#[derive(Clone, Debug)]
pub(super) struct Built {
    pub header: Option<Header>,
    pub root: view::Node,
    pub acts: BTreeMap<usize, Act>,
    /// The actions its view has a node for, drawn or not.
    pub named_actions: BTreeSet<String>,
    pub regions: BTreeMap<Region, Vec<TraceNode>>,
    /// What focus may stop at, in the order bound; none in a slot the keys
    /// are never in. Where it does stop is for the frame to say.
    pub controls: Vec<Control>,
    pub items: Vec<TraceNode>,
    pub templates: BTreeMap<String, Vec<TraceNode>>,
    pub folded: bool,
    /// How many nodes the tree holds.
    pub count: usize,
    /// The pictures it named, held or not: what the next read is chosen
    /// from.
    pub media: BTreeSet<MediaKey>,
    /// The sprites it plays, by where they stand in the view.
    pub playing: BTreeMap<String, Playing>,
}

impl Built {
    /// The list or table the keys act on, by node id: the one a row was
    /// last chosen from, kept under `last`, while it has rows, else the
    /// first that has.
    pub fn list_of_the_keys(&self, last: Option<&String>) -> Option<(usize, &Act)> {
        let mut lists = self.acts.iter().filter_map(|(node, act)| match act {
            Act::Rows { key, rows, .. } if *rows > 0 => Some((*node, act, key)),
            _ => None,
        });
        let first = lists.next()?;
        std::iter::once(first)
            .chain(lists)
            .find(|(_, _, key)| Some(*key) == last)
            .or(Some(first))
            .map(|(node, act, _)| (node, act))
    }

    /// How many of `ring`, nodes focus stops at, are drawn ahead of row
    /// `row` of the list `list`.
    pub fn controls_ahead(&self, ring: &[usize], list: usize, row: usize) -> usize {
        fn reached(
            node: &view::Node,
            row: (usize, usize),
            ring: &[usize],
            ahead: &mut usize,
        ) -> bool {
            for (index, child) in node.children.iter().enumerate() {
                if (node.id, index) == row || reached(child, row, ring, ahead) {
                    return true;
                }
            }
            // After its children, where a form draws its button; no other
            // control has any.
            *ahead += usize::from(ring.contains(&node.id));
            false
        }
        let mut ahead = 0;
        match reached(&self.root, (list, row), ring, &mut ahead) {
            true => ahead,
            false => 0,
        }
    }

    /// A tree that is only something the engine has to say, such as why
    /// there is no data. Headed by the surface's own title, whatever the
    /// view says: what is said needs its subject.
    pub fn notice(view: &CompiledView, text: &str, role: Role) -> Self {
        Self::said(view, notice_kind(text, role))
    }

    /// [`Self::notice`], for why its source is told nothing: with the way to
    /// where that is answered.
    pub fn withheld(view: &CompiledView, text: &str) -> Self {
        let text = Clean::label(text).into_string();
        Self::said(view, NodeKind::Withheld { text })
    }

    fn said(view: &CompiledView, kind: NodeKind) -> Self {
        Self {
            header: Some(Header::default()),
            root: view::Node::new(0, kind),
            acts: BTreeMap::new(),
            named_actions: BTreeSet::new(),
            regions: TraceNode::regions(view),
            controls: Vec::new(),
            items: TraceNode::skeleton(&view.items),
            templates: skeletons(view),
            folded: false,
            count: 1,
            media: BTreeSet::new(),
            playing: BTreeMap::new(),
        }
    }
}

fn notice_kind(text: &str, role: Role) -> NodeKind {
    NodeKind::Notice {
        text: Clean::label(text).into_string(),
        role,
    }
}

fn skeletons(view: &CompiledView) -> BTreeMap<String, Vec<TraceNode>> {
    view.templates
        .iter()
        .map(|(name, items)| (name.clone(), TraceNode::skeleton(items)))
        .collect()
}

/// The UI state a view reads: what the host holds, and for every `Tabs`
/// with an `id` the host holds nothing for, its first tab, so `show`
/// agrees with the tab drawn as active.
pub(super) fn effective_ui(
    view: &CompiledView,
    held: Option<&BTreeMap<String, String>>,
) -> BTreeMap<String, String> {
    let mut ui = held.cloned().unwrap_or_default();
    let mut defaults = Vec::new();
    for items in view.lists() {
        tab_defaults(items, &mut defaults);
    }
    for (id, value) in defaults {
        ui.entry(id).or_insert(value);
    }
    ui
}

fn tab_defaults(items: &[Item], out: &mut Vec<(String, String)>) {
    for item in items {
        let Item::Node(node) = item else { continue };
        // The first tab, as `tabs` draws it active with nothing held: not
        // the first that happens to name a value.
        if matches!(node.name, NodeName::Tabs | NodeName::Select)
            && let Some(id) = literal(node, "id")
            && let Some(Item::Node(first)) = node.children.first()
            && let Some(value) = tab_value(first)
        {
            out.push((id, value));
        }
        tab_defaults(&node.children, out);
    }
}

/// What a tab's choice is held as, when the view says it outright: its
/// `value`, else its label when that is a literal, as `make_tab` takes it.
pub(super) fn tab_value(tab: &Compiled) -> Option<String> {
    if !matches!(tab.name, NodeName::Tab | NodeName::Choice) {
        return None;
    }
    literal(tab, "value").or_else(|| match tab.args.first()? {
        Binding::Literal(value) => value
            .as_str()
            .map(|label| Clean::label(label).into_string()),
        _ => None,
    })
}

/// Every `id` a view declares, so a newer compile keeps only the state
/// whose ids still exist.
pub(super) fn declared_ids(view: &CompiledView) -> Vec<String> {
    fn walk(items: &[Item], out: &mut Vec<String>) {
        for item in items {
            let Item::Node(node) = item else { continue };
            out.extend(literal(node, "id"));
            walk(&node.children, out);
        }
    }
    let mut ids = Vec::new();
    for items in view.lists() {
        walk(items, &mut ids);
    }
    ids
}

/// An identity property: always a literal, checked by the compiler.
fn literal(node: &Compiled, prop: &str) -> Option<String> {
    match node.props.get(prop)? {
        Binding::Literal(value) => value.as_str().map(str::to_owned),
        _ => None,
    }
}

/// Binds `view` to `data` under `env`: its header first and its body
/// after, in one id space, so the first `Tabs` the keys move is a header's.
pub(super) fn build<'a>(
    view: &'a CompiledView,
    data: &'a Value,
    env: Env<'a>,
    lookup: Lookup<'a>,
) -> Built {
    let mut builder = Builder::new(view, env, lookup);
    let mut regions = TraceNode::regions(view);
    let mut scopes = vec![data];
    let header = builder.header(&mut scopes, &mut regions, make_heading);
    let mut items = TraceNode::skeleton(&view.items);
    let nodes = builder.expand(&view.items, &mut scopes, &mut items, make_node);
    let root = builder.root(nodes);
    builder.built(header, root, regions, items)
}

/// `view` before its source has answered anything: `text` in the body's
/// place, under a header of what no answer changes. Its tabs already
/// answer, since their choice is the host's and not the data's.
pub(super) fn waiting<'a>(
    view: &'a CompiledView,
    env: Env<'a>,
    lookup: Lookup<'a>,
    text: &str,
) -> Built {
    let mut builder = Builder::new(view, env, lookup);
    let mut regions = TraceNode::regions(view);
    let mut scopes = vec![&Value::Null];
    let mut header = builder.header(&mut scopes, &mut regions, make_literal_tabs);
    if let Some(header) = &mut header
        && matches!(view.regions.get(&Region::HeaderTitle), Some(Fill::Nodes(_)))
        && header.title == Heading::Hidden
    {
        header.title = Heading::Surface;
    }
    let root = view::Node::new(builder.id(), notice_kind(text, Role::Muted));
    let items = TraceNode::skeleton(&view.items);
    builder.built(header, root, regions, items)
}

impl<'a> Builder<'a> {
    fn new(view: &'a CompiledView, env: Env<'a>, lookup: Lookup<'a>) -> Self {
        Self {
            env,
            lookup,
            media: BTreeSet::new(),
            playing: BTreeMap::new(),
            view,
            next_id: 0,
            count: 0,
            steps: 0,
            folded: false,
            spent: false,
            acts: BTreeMap::new(),
            controls: Vec::new(),
            within: Vec::new(),
            region: None,
            cursor: Vec::new(),
            depth: 0,
            templates: skeletons(view),
            forms: Vec::new(),
        }
    }

    fn built(
        self,
        header: Option<Header>,
        root: view::Node,
        regions: BTreeMap<Region, Vec<TraceNode>>,
        items: Vec<TraceNode>,
    ) -> Built {
        Built {
            header,
            root,
            acts: self.acts,
            controls: told_apart(self.controls),
            named_actions: self
                .view
                .named_actions()
                .into_iter()
                .map(str::to_owned)
                .collect(),
            regions,
            items,
            templates: self.templates,
            folded: self.folded,
            count: self.count,
            media: self.media,
            playing: self.playing,
        }
    }

    /// The view's header, or `None` when it is written to have no row.
    fn header(
        &mut self,
        scopes: &mut Scopes<'a>,
        traces: &mut BTreeMap<Region, Vec<TraceNode>>,
        make: Make<'a, view::Node>,
    ) -> Option<Header> {
        let view = self.view;
        if !view.has_header_row() {
            return None;
        }
        let mut header = Header::default();
        for (region, fill) in &view.regions {
            self.region = Some(*region);
            let mut none = Vec::new();
            let traces = traces.get_mut(region).unwrap_or(&mut none);
            let mut nodes = self.expand(fill.items(), scopes, traces, make);
            match region {
                Region::HeaderTitle => {
                    header.title = match fill {
                        Fill::Hidden => Heading::Hidden,
                        Fill::Text(text) => Heading::Text(Clean::label(text).into_string()),
                        Fill::Nodes(_) if nodes.is_empty() => Heading::Hidden,
                        Fill::Nodes(_) => Heading::Node(Box::new(nodes.swap_remove(0))),
                    }
                }
                Region::HeaderTrailing => header.trailing = nodes,
            }
        }
        self.region = None;
        Some(header)
    }
}

/// Turns one compiled node, in scope, into what its parent collects.
type Make<'a, T> = fn(&mut Builder<'a>, &'a Compiled, &mut Scopes<'a>, &mut TraceNode) -> Option<T>;

/// A form being built.
struct FormBuilt {
    node: usize,
    /// What it is known by as a control ([`Builder::form_named`]), and its
    /// fields by it.
    named: String,
    /// The fields found in it so far, by id and key.
    fields: Vec<(String, String)>,
}

struct Builder<'a> {
    env: Env<'a>,
    lookup: Lookup<'a>,
    media: BTreeSet<MediaKey>,
    playing: BTreeMap<String, Playing>,
    view: &'a CompiledView,
    next_id: usize,
    count: usize,
    /// Every entry the walk considered, drawn or not: what the build
    /// spent, held to [`EXPANSION_MAX`] (`spent` once it was).
    steps: usize,
    folded: bool,
    spent: bool,
    acts: BTreeMap<usize, Act>,
    /// The region being built, `None` in the body.
    region: Option<Region>,
    controls: Vec<Met<'a>>,
    /// The items of the `each`es the walk is in, outermost first. The
    /// answer itself, which every control of the view is about, is none.
    within: Vec<Rc<Mark<'a>>>,
    /// Where in the compiled view the walk is, as child indexes: the key a
    /// `Tabs`, `Toggle` or `List` without an `id` keeps its state under.
    cursor: Vec<usize>,
    depth: usize,
    templates: BTreeMap<String, Vec<TraceNode>>,
    /// The forms being built, innermost last.
    forms: Vec<FormBuilt>,
}

impl<'a> Builder<'a> {
    fn expand<T>(
        &mut self,
        items: &'a [Item],
        scopes: &mut Scopes<'a>,
        traces: &mut [TraceNode],
        make: Make<'a, T>,
    ) -> Vec<T> {
        let mut out = Vec::new();
        for (index, (item, trace)) in items.iter().zip(traces.iter_mut()).enumerate() {
            if self.spent {
                break;
            }
            self.cursor.push(index);
            match item {
                Item::Node(node) => self.instances(node, scopes, trace, make, &mut out),
                Item::Use { template, .. } => {
                    self.use_template(template, scopes, trace, make, &mut out)
                }
            }
            self.cursor.pop();
        }
        out
    }

    /// A template's items, bound against the current item. Its trace is
    /// taken out of the map while it is walked, which an acyclic `use`
    /// graph never notices.
    fn use_template<T>(
        &mut self,
        template: &str,
        scopes: &mut Scopes<'a>,
        trace: &mut TraceNode,
        make: Make<'a, T>,
        out: &mut Vec<T>,
    ) {
        if !self.spend(trace) {
            return;
        }
        let Some(items) = self.view.templates.get(template) else {
            trace.absent(Absence::UnknownTemplate);
            return;
        };
        if self.depth >= TEMPLATE_DEPTH {
            trace.absent(Absence::UnknownTemplate);
            return;
        }
        let mut traces = self.templates.remove(template).unwrap_or_default();
        self.depth += 1;
        let made = self.expand(items, scopes, &mut traces, make);
        self.depth -= 1;
        self.templates.insert(template.to_owned(), traces);
        trace.drawn += u32::from(!made.is_empty());
        out.extend(made);
    }

    /// The node once, or once per item of its `each`. A `List` or a
    /// `Table` is drawn once and repeats its rows instead.
    fn instances<T>(
        &mut self,
        node: &'a Compiled,
        scopes: &mut Scopes<'a>,
        trace: &mut TraceNode,
        make: Make<'a, T>,
        out: &mut Vec<T>,
    ) {
        let Some(each) = node.each.as_ref().filter(|_| !node.name.repeats_rows()) else {
            self.instance(node, scopes, trace, make, out);
            return;
        };
        match self.list(scopes, each) {
            Ok(elements) => {
                for element in elements {
                    if self.spent {
                        break;
                    }
                    scopes.push(element);
                    self.within.push(Mark::of(Cow::Borrowed(element)));
                    self.instance(node, scopes, trace, make, out);
                    self.within.pop();
                    scopes.pop();
                }
            }
            Err(reason) => {
                trace.reached += 1;
                trace.absent(reason);
            }
        }
    }

    fn instance<T>(
        &mut self,
        node: &'a Compiled,
        scopes: &mut Scopes<'a>,
        trace: &mut TraceNode,
        make: Make<'a, T>,
        out: &mut Vec<T>,
    ) {
        if !self.spend(trace) {
            return;
        }
        if let Some(reason) = self.excluded(node, scopes) {
            trace.absent(reason);
            return;
        }
        if self.count >= NODE_CAP {
            self.folded = true;
            trace.absent(Absence::CapReached);
            return;
        }
        self.count += 1;
        if let Some(made) = make(self, node, scopes, trace) {
            trace.drawn += 1;
            out.push(made);
        }
    }

    /// One step of the build's budget, taken for `trace`'s entry: false
    /// once the budget is spent, when the build stops walking and folds.
    fn spend(&mut self, trace: &mut TraceNode) -> bool {
        trace.reached = trace.reached.saturating_add(1);
        if self.step() {
            return true;
        }
        trace.absent(Absence::CapReached);
        false
    }

    /// One step of the build's budget, for what no trace entry stands
    /// for (a row a list's filter leaves out).
    fn step(&mut self) -> bool {
        if self.steps >= EXPANSION_MAX {
            self.spent = true;
            self.folded = true;
            return false;
        }
        self.steps += 1;
        true
    }

    /// The items of the list `each` names, or why there are none.
    fn list(&self, scopes: &[&'a Value], each: &Path) -> Result<&'a [Value], Absence> {
        let field = || path_text(each);
        match self.env.resolve(scopes, each) {
            None => Err(Absence::EachMissing { field: field() }),
            Some(Cow::Borrowed(Value::Array(elements))) if elements.is_empty() => {
                Err(Absence::EachEmpty { field: field() })
            }
            Some(Cow::Borrowed(Value::Array(elements))) => Ok(elements),
            Some(_) => Err(Absence::EachNotList { field: field() }),
        }
    }

    /// Why `node` is not drawn here, if it is not.
    fn excluded(&self, node: &Compiled, scopes: &[&'a Value]) -> Option<Absence> {
        if let Some(condition) = &node.condition
            && let Some(reason) = self.unmet(condition, scopes)
        {
            return Some(reason);
        }
        node.args
            .iter()
            .chain(
                node.props
                    .iter()
                    .filter(|(prop, _)| *prop != HREF)
                    .map(|(_, binding)| binding),
            )
            .find_map(|binding| self.env.missing(scopes, binding))
            .map(|field| Absence::Missing { field })
    }

    /// The page `node`'s `href` makes a link to, when it has one. Where it
    /// makes none the text is drawn all the same, and `trace` says why.
    fn link(
        &self,
        node: &Compiled,
        scopes: &[&'a Value],
        trace: &mut TraceNode,
    ) -> Option<WebAddress> {
        let binding = node.props.get(HREF)?;
        if let Some(field) = self.env.missing(scopes, binding) {
            trace.absent(Absence::Missing { field });
            return None;
        }
        let address = scalar_text(self.env.bind(scopes, binding)?.as_ref());
        WebAddress::read(&address, self.lookup.sites)
            .map_err(|why| trace.absent(Absence::NotALink { why }))
            .ok()
            .filter(|_| self.takes_controls())
    }

    fn unmet(&self, condition: &Condition, scopes: &[&'a Value]) -> Option<Absence> {
        match condition {
            Condition::When(path) => {
                let value = self.env.resolve(scopes, path);
                (!is_present(value.as_deref())).then(|| Absence::When {
                    field: path_text(path),
                    missing: value.is_none(),
                })
            }
            Condition::Unless(path) => {
                is_present(self.env.resolve(scopes, path).as_deref()).then(|| Absence::Unless {
                    field: path_text(path),
                })
            }
            Condition::Show { id, value } => {
                let actual = self.ui(id);
                (actual != Some(value.as_str())).then(|| Absence::Show {
                    id: id.clone(),
                    value: value.clone(),
                    actual: actual.map(str::to_owned),
                })
            }
            Condition::ShowAny(pairs) => (!pairs
                .iter()
                .any(|(id, value)| self.ui(id) == Some(value.as_str())))
            .then_some(Absence::ShowAny),
        }
    }

    /// Whether the slot the view is drawn in scrolls, so a head has
    /// something to stay over: the same slots the keys may be in.
    fn scrolls(&self) -> bool {
        ["view", "drawer", "overlay"]
            .iter()
            .any(|slot| self.env.context["slot"] == *slot)
    }

    /// A UI value, named with or without its `ui.` prefix.
    fn ui(&self, id: &str) -> Option<&str> {
        let id = id.strip_prefix("ui.").unwrap_or(id);
        self.env.ui.get(id).map(String::as_str)
    }

    /// Notes node `id`, its state kept under `key` and about `item`, as the
    /// next control focus may stop at; one that runs an action names it in
    /// `key`, since a composed tree may put another where it stood. It is
    /// known by that and by the items it stands in and hands over.
    fn control(&mut self, id: usize, key: &str, item: Option<&Cow<'a, Value>>) {
        if !self.takes_controls() {
            return;
        }
        let mut about = self.within.clone();
        about.extend(item.and_then(|item| self.marked(item)));
        let name = about.iter().fold(key.to_owned(), |name, item| {
            format!("{name}/{}", item.identity())
        });
        self.controls.push(Met {
            node: id,
            name,
            about: About::Items(about),
        });
    }

    /// Notes node `id` as a link to `address`, which is part of what focus
    /// knows it by: another address is another link.
    fn linked(&mut self, id: usize, node: &Compiled, address: WebAddress) -> Box<view::Link> {
        let key = self.key(node);
        self.control(id, &format!("{key}:{}", address.as_str()), None);
        self.acts.insert(
            id,
            Act::Link {
                address: address.clone(),
            },
        );
        Box::new(view::Link {
            address,
            known_by: 0,
            focused: false,
        })
    }

    /// What `item`, handed over by a control here, is known by. `None` for
    /// nothing.
    fn marked(&self, item: &Cow<'a, Value>) -> Option<Rc<Mark<'a>>> {
        // A row's control most often hands over the row.
        let entered = self
            .within
            .iter()
            .find(|mark| std::ptr::eq(mark.item.as_ref(), item.as_ref()));
        (!item.is_null()).then(|| entered.cloned().unwrap_or_else(|| Mark::of(item.clone())))
    }

    /// Notes node `id`, a field whose text is kept under `key`, as the next
    /// control: known by that key and by the form it is sent with, never by
    /// what its row holds, which may change under what is typed.
    fn field_control(&mut self, id: usize, key: &str) {
        let form = self.forms.last().map(|form| form.named.as_str());
        let name = format!("{}>{}", self.in_its_rows(key), form.unwrap_or_default());
        self.typed_control(id, name);
    }

    /// Notes node `id`, the form `named`, as the next control: known as its
    /// fields know it, so that it is another form to both at once.
    fn form_control(&mut self, id: usize, named: &str) {
        self.typed_control(id, self.in_its_rows(named));
    }

    fn typed_control(&mut self, node: usize, name: String) {
        if self.takes_controls() {
            self.controls.push(Met {
                node,
                name,
                about: About::Turn,
            });
        }
    }

    /// `name` in the rows it stands in, by the `id` of each that has one.
    fn in_its_rows(&self, name: &str) -> String {
        let ids = self.within.iter().filter_map(|item| item.id());
        ids.fold(name.to_owned(), |name, id| format!("{name}/{id}"))
    }

    /// What a form is known by: its `id`, what it runs and the `item` it
    /// runs it on, so that nothing typed for one item is sent for another.
    /// Never where it stands, since a composed tree may put rows above it or
    /// another form in its place.
    fn form_named(&self, node: &Compiled, item: Option<&Cow<'a, Value>>) -> String {
        let (id, action) = (literal(node, "id"), literal(node, "action"));
        let item = item.filter(|_| self.takes_controls());
        let item = item.and_then(|item| self.marked(item));
        format!(
            "{}:{}:{}",
            id.unwrap_or_default(),
            action.unwrap_or_default(),
            item.map(|item| item.identity()).unwrap_or_default()
        )
    }

    /// Whether a control here is one focus stops at. One in a header is
    /// none: its button always has a key of its own and its tabs have Tab.
    fn takes_controls(&self) -> bool {
        self.scrolls() && self.region.is_none()
    }

    /// Notes an input with an `id` as a field of the innermost form being
    /// built, and answers that form's node.
    fn in_form(&mut self, node: &Compiled, key: &str) -> Option<usize> {
        let form = self.forms.last_mut()?;
        if let Some(id) = literal(node, "id") {
            form.fields.push((id, key.to_owned()));
        }
        Some(form.node)
    }

    fn id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    /// Where a stateful node keeps its state: its `id`, or where it sits in
    /// the compiled view when it has none. A `#` key is no field name, so
    /// no reference can read it back as `ui.`.
    fn key(&self, node: &Compiled) -> String {
        literal(node, "id").unwrap_or_else(|| {
            let at: Vec<String> = self.cursor.iter().map(usize::to_string).collect();
            let at = at.join(".");
            match self.region {
                Some(region) => format!("#{}.{}.{at}", region.directive(), region.name()),
                None => format!("#{at}"),
            }
        })
    }

    fn prop(&self, node: &'a Compiled, scopes: &[&'a Value], name: &str) -> Option<Cow<'a, Value>> {
        self.env.bind(scopes, node.props.get(name)?)
    }

    fn arg(
        &self,
        node: &'a Compiled,
        scopes: &[&'a Value],
        index: usize,
    ) -> Option<Cow<'a, Value>> {
        self.env.bind(scopes, node.args.get(index)?)
    }

    fn label(&self, node: &'a Compiled, scopes: &[&'a Value]) -> String {
        self.clean_label(node, scopes).into_string()
    }

    fn clean_label(&self, node: &'a Compiled, scopes: &[&'a Value]) -> Clean {
        let text = self.arg(node, scopes, 0).map(|value| scalar_text(&value));
        Clean::label(&text.unwrap_or_default())
    }

    /// A `Text` that wraps is a paragraph, not a label: it is bounded as a
    /// block of text rather than cut at a label's length, and its breaks
    /// read as spaces, since the host wraps it to the room it has.
    fn paragraph(&self, node: &'a Compiled, scopes: &[&'a Value]) -> Clean {
        let text = self.arg(node, scopes, 0).map(|value| scalar_text(&value));
        Clean::text(&text.unwrap_or_default()).one_line()
    }

    /// A block of text that keeps its lines: Markdown or code, bounded as
    /// a block and cleaned like every other string.
    fn block(&self, node: &'a Compiled, scopes: &[&'a Value]) -> String {
        let text = self.arg(node, scopes, 0).map(|value| scalar_text(&value));
        Clean::text(&text.unwrap_or_default()).into_string()
    }

    fn text_prop(&self, node: &'a Compiled, scopes: &[&'a Value], name: &str) -> Option<String> {
        self.prop(node, scopes, name)
            .map(|value| Clean::label(&scalar_text(&value)).into_string())
    }

    fn count_prop(&self, node: &'a Compiled, scopes: &[&'a Value], name: &str) -> u16 {
        self.prop(node, scopes, name)
            .and_then(|value| as_count(&value))
            .unwrap_or(0)
    }

    fn flag_prop(&self, node: &'a Compiled, scopes: &[&'a Value], name: &str) -> bool {
        self.prop(node, scopes, name)
            .is_some_and(|value| as_flag(&value))
    }

    /// A word property's value, as the view or the data spells it.
    fn word_prop(&self, node: &'a Compiled, scopes: &[&'a Value], name: &str) -> Option<String> {
        self.prop(node, scopes, name)
            .and_then(|value| value.as_str().map(str::to_owned))
    }

    /// A role property other than `role`, when it is given.
    fn named_role(&self, node: &'a Compiled, scopes: &[&'a Value], name: &str) -> Option<Role> {
        self.prop(node, scopes, name).map(|value| as_role(&value))
    }

    fn role_prop(&self, node: &'a Compiled, scopes: &[&'a Value]) -> Role {
        self.prop(node, scopes, "role")
            .map(|value| as_role(&value))
            .unwrap_or_default()
    }

    /// A `List`'s or `Table`'s rows: its children, once per item of its
    /// `each` when it has one. An item whose children make more than one
    /// node is one row of them stacked, so a row's index is its item's.
    fn rows(
        &mut self,
        node: &'a Compiled,
        scopes: &mut Scopes<'a>,
        trace: &mut TraceNode,
    ) -> (Vec<view::Node>, Vec<Value>) {
        let Some(each) = &node.each else {
            let rows = self.expand(&node.children, scopes, &mut trace.children, make_node);
            let items = vec![Value::Null; rows.len()];
            return (rows, items);
        };
        let elements = match self.list(scopes, each) {
            Ok(elements) => elements,
            Err(reason) => {
                trace.absent(reason);
                return (Vec::new(), Vec::new());
            }
        };
        let filter = literal(node, "filter")
            .and_then(|named| self.ui(&named).map(|typed| typed.trim().to_lowercase()))
            .filter(|typed| !typed.is_empty());
        let mut rows = Vec::new();
        let mut items = Vec::new();
        for element in elements {
            if !self.step() {
                break;
            }
            if let Some(typed) = &filter
                && !holds_text(element, typed, FILTER_DEPTH)
            {
                continue;
            }
            scopes.push(element);
            self.within.push(Mark::of(Cow::Borrowed(element)));
            let mut made = self.expand(&node.children, scopes, &mut trace.children, make_node);
            self.within.pop();
            scopes.pop();
            match made.len() {
                0 => continue,
                1 => rows.extend(made.pop()),
                _ => {
                    let mut row = view::Node::new(self.id(), NodeKind::Stack { gap: 0 });
                    row.children = made;
                    rows.push(row);
                }
            }
            items.push(element.clone());
        }
        (rows, items)
    }

    /// The tree's root: the one top-level `Stack` as it is, anything else
    /// stacked, with the fold notice last when the cap was reached.
    fn root(&mut self, mut nodes: Vec<view::Node>) -> view::Node {
        let mut root = match nodes.len() {
            1 if matches!(nodes[0].kind, NodeKind::Stack { .. }) => nodes.remove(0),
            _ => {
                let mut stack = view::Node::new(self.id(), NodeKind::Stack { gap: 0 });
                stack.children = nodes;
                stack
            }
        };
        if self.folded {
            let text = if self.spent {
                format!("Folded: this view expands to more than {EXPANSION_MAX} nodes")
            } else {
                format!("Folded: this view has more than {NODE_CAP} nodes")
            };
            root.children.push(view::Node::new(
                self.id(),
                NodeKind::Notice {
                    text,
                    role: Role::Warning,
                },
            ));
        }
        root
    }
}

/// How deep a list's `filter` looks into a row's item for its text.
const FILTER_DEPTH: usize = 3;

/// Whether some text or number in `value`, `depth` levels down at most,
/// holds `typed` (already lowercase), ignoring case: what a list's
/// `filter` keeps a row by.
fn holds_text(value: &Value, typed: &str, depth: usize) -> bool {
    match value {
        Value::String(text) => text.to_lowercase().contains(typed),
        Value::Number(number) => number.to_string().contains(typed),
        Value::Array(values) if depth > 0 => values
            .iter()
            .any(|value| holds_text(value, typed, depth - 1)),
        Value::Object(fields) if depth > 0 => fields
            .values()
            .any(|value| holds_text(value, typed, depth - 1)),
        _ => false,
    }
}

fn make_node<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
) -> Option<view::Node> {
    if matches!(
        node.name,
        NodeName::Mark | NodeName::Segment | NodeName::Tab | NodeName::Entry | NodeName::Choice
    ) {
        trace.absent(Absence::Misplaced);
        return None;
    }
    let id = builder.id();
    let mut children = Vec::new();
    let kind = match node.name {
        NodeName::Stack => {
            children = builder.expand(&node.children, scopes, &mut trace.children, make_node);
            NodeKind::Stack {
                gap: builder.count_prop(node, scopes, "gap"),
            }
        }
        NodeName::Row => {
            children = builder.expand(&node.children, scopes, &mut trace.children, make_node);
            NodeKind::Row {
                gap: builder.count_prop(node, scopes, "gap"),
                align: align(builder.prop(node, scopes, "align").as_deref()),
            }
        }
        NodeName::List => {
            let items;
            (children, items) = builder.rows(node, scopes, trace);
            NodeKind::List {
                selected: rows_to_choose(builder, node, id, items),
                empty: builder.text_prop(node, scopes, "empty"),
                gap: builder.count_prop(node, scopes, "gap"),
            }
        }
        NodeName::Table => {
            let items;
            (children, items) = builder.rows(node, scopes, trace);
            // One that names neither registers nothing: over a list, it
            // would take that list's keys.
            let choosable = node.props.contains_key("action") || node.props.contains_key("id");
            NodeKind::Table {
                selected: choosable
                    .then(|| rows_to_choose(builder, node, id, items))
                    .flatten(),
                choosable,
                columns: (0..node.args.len())
                    .map(|at| column(builder, node, scopes, at))
                    .collect(),
                empty: builder.text_prop(node, scopes, "empty"),
            }
        }
        NodeName::Icon => icon(builder, node, scopes, trace),
        NodeName::Marks => {
            NodeKind::Marks(builder.expand(&node.children, scopes, &mut trace.children, make_mark))
        }
        NodeName::Progress => progress(builder, node, scopes, trace),
        NodeName::Tabs => tabs(builder, node, scopes, trace, id),
        NodeName::Select => select(builder, node, scopes, trace, id),
        NodeName::Form => {
            let item = builder.prop(node, scopes, "item");
            trace.for_an_unnamed_item |=
                (item.as_deref()).is_some_and(|item| item.is_object() && id_of(item).is_none());
            builder.forms.push(FormBuilt {
                node: id,
                named: builder.form_named(node, item.as_ref()),
                fields: Vec::new(),
            });
            children = builder.expand(&node.children, scopes, &mut trace.children, make_node);
            let built = builder.forms.pop()?;
            form(builder, node, scopes, built, item)
        }
        NodeName::Details => {
            children = builder.expand(&node.children, scopes, &mut trace.children, make_entry);
            NodeKind::Details
        }
        NodeName::Box => {
            children = builder.expand(&node.children, scopes, &mut trace.children, make_node);
            box_layout(builder, node, scopes)
        }
        NodeName::Grid => {
            children = builder.expand(&node.children, scopes, &mut trace.children, make_node);
            NodeKind::Grid {
                gap: builder.count_prop(node, scopes, "gap"),
            }
        }
        _ => leaf(builder, node, scopes, id, trace),
    };
    let mut built = view::Node::new(id, kind);
    built.grow = builder.flag_prop(node, scopes, "grow");
    built.min_width = builder.count_prop(node, scopes, "min-width");
    built.sticky = builder.scrolls() && builder.flag_prop(node, scopes, "sticky");
    built.children = children;
    Some(built)
}

/// A node of the header's row, noted by the entry that put it there.
fn make_heading<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
) -> Option<view::Node> {
    let made = make_node(builder, node, scopes, trace)?;
    trace.heads.push(made.id);
    Some(made)
}

/// A `Tabs` no answer changes; anything else waits for one.
fn make_literal_tabs<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
) -> Option<view::Node> {
    let literal = node.name == NodeName::Tabs
        && !reads_data(node)
        && node.children.iter().all(|child| match child {
            Item::Node(tab) => !reads_data(tab),
            Item::Use { .. } => false,
        });
    literal.then(|| make_node(builder, node, scopes, trace))?
}

/// Whether anything written on `node` itself is the data's to decide.
fn reads_data(node: &Compiled) -> bool {
    let from_data = |path: &Path| matches!(path.scope, Scope::Item | Scope::Parent);
    let bound = |binding: &Binding| match binding {
        Binding::Literal(_) | Binding::Label { .. } => false,
        Binding::Ref(path) | Binding::Lookup { path, .. } => from_data(path),
        Binding::Text(parts) => parts.iter().any(|part| match part {
            TextPart::Ref(path) | TextPart::Lookup { path, .. } => from_data(path),
            TextPart::Literal(_) | TextPart::Label { .. } => false,
        }),
    };
    let condition = match &node.condition {
        Some(Condition::When(path) | Condition::Unless(path)) => from_data(path),
        Some(Condition::Show { .. } | Condition::ShowAny(_)) | None => false,
    };
    node.each.is_some() || condition || node.args.iter().chain(node.props.values()).any(bound)
}

/// One pair of a `Details`; anything else there is misplaced.
fn make_entry<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
) -> Option<view::Node> {
    if node.name != NodeName::Entry {
        trace.absent(Absence::Misplaced);
        return None;
    }
    let id = builder.id();
    Some(view::Node::new(id, leaf(builder, node, scopes, id, trace)))
}

fn leaf<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &Scopes<'a>,
    id: usize,
    trace: &mut TraceNode,
) -> NodeKind {
    match node.name {
        NodeName::Text => {
            let address = builder.link(node, scopes, trace);
            let truncate = builder.flag_prop(node, scopes, "truncate");
            let said = match truncate {
                true => builder.clean_label(node, scopes),
                false => builder.paragraph(node, scopes),
            };
            let toned = address.is_none() || node.props.contains_key("role");
            let role = match toned {
                true => builder.role_prop(node, scopes),
                false => Role::Secondary,
            };
            let mut span = view::Span::clean(said, role);
            span.bold = builder.flag_prop(node, scopes, "strong");
            NodeKind::Text {
                spans: vec![span],
                truncate,
                still: builder
                    .prop(node, scopes, "marquee")
                    .is_some_and(|value| !as_flag(&value)),
                link: address.map(|address| builder.linked(id, node, address)),
            }
        }
        NodeName::Badge => NodeKind::Badge {
            text: builder.label(node, scopes),
            role: builder.role_prop(node, scopes),
        },
        NodeName::Pips => NodeKind::Pips {
            done: builder.count_prop(node, scopes, "done"),
            total: builder.count_prop(node, scopes, "total"),
        },
        NodeName::Toggle => {
            let key = builder.key(node);
            let on = match builder.env.ui.get(&key) {
                Some(held) => held == "true",
                None => builder.flag_prop(node, scopes, "on"),
            };
            builder.control(id, &key, None);
            builder.acts.insert(id, Act::Toggle { key, on });
            NodeKind::Toggle {
                label: control_label(builder.label(node, scopes)),
                on,
                focused: false,
            }
        }
        NodeName::Button => {
            let action = literal(node, "action").unwrap_or_default();
            let item = builder.prop(node, scopes, "item");
            let key = builder.key(node);
            builder.control(id, &format!("{key}:{action}"), item.as_ref());
            let item = item.map_or(Value::Null, Cow::into_owned);
            let act = match builder.region {
                Some(_) => Act::OnChosen { action },
                None => Act::Button { action, item },
            };
            builder.acts.insert(id, act);
            NodeKind::Button {
                label: control_label(builder.label(node, scopes)),
                primary: builder.flag_prop(node, scopes, "primary"),
                focused: false,
            }
        }
        NodeName::Activity => NodeKind::Activity {
            busy: builder.flag_prop(node, scopes, "busy"),
        },
        NodeName::Elapsed => NodeKind::Elapsed {
            since_ms: builder
                .prop(node, scopes, "since")
                .and_then(|value| since_ms(&value)),
            until_ms: builder
                .prop(node, scopes, "until")
                .and_then(|value| since_ms(&value)),
            role: builder.role_prop(node, scopes),
        },
        NodeName::Digits => NodeKind::Digits {
            text: builder.label(node, scopes),
            until_ms: builder
                .prop(node, scopes, "until")
                .and_then(|value| since_ms(&value)),
            role: builder.role_prop(node, scopes),
        },
        NodeName::Log => {
            let lines = builder
                .prop(node, scopes, "lines")
                .map(|value| log_lines(&value))
                .unwrap_or_default();
            // Each line is a row drawn, so it counts against the cap as a
            // node would: a log under an `each` cannot multiply a large
            // list past what one tree may hold.
            builder.count = builder.count.saturating_add(lines.len().saturating_sub(1));
            NodeKind::Log { lines }
        }
        NodeName::Rule => NodeKind::Rule {
            label: Some(builder.label(node, scopes)).filter(|label| !label.is_empty()),
            role: builder.role_prop(node, scopes),
        },
        NodeName::Entry => NodeKind::Entry {
            key: builder.label(node, scopes),
            value: builder
                .arg(node, scopes, 1)
                .map(|value| Clean::label(&scalar_text(&value)).into_string())
                .unwrap_or_default(),
            role: builder.role_prop(node, scopes),
        },
        NodeName::Markdown => NodeKind::Markdown {
            text: builder.block(node, scopes),
        },
        NodeName::Code => NodeKind::Code {
            text: builder.block(node, scopes),
            language: builder
                .text_prop(node, scopes, "language")
                .unwrap_or_default(),
        },
        NodeName::Gauge => gauge(builder, node, scopes),
        NodeName::Chart => chart(builder, node, scopes),
        NodeName::Stat => NodeKind::Stat {
            value: builder.label(node, scopes),
            label: builder
                .arg(node, scopes, 1)
                .map(|value| Clean::label(&scalar_text(&value)).into_string())
                .unwrap_or_default(),
            delta: builder
                .text_prop(node, scopes, "delta")
                .filter(|delta| !delta.is_empty()),
            role: builder.role_prop(node, scopes),
        },
        NodeName::Kbd => NodeKind::Kbd {
            key: builder.label(node, scopes),
        },
        NodeName::Cells => cells(builder, node, scopes, id),
        NodeName::Field => field(builder, node, scopes, id),
        NodeName::Image => image(builder, node, scopes),
        NodeName::Sprite => sprite(builder, node, scopes, id),
        // Containers are built by `make_node`, and parts of a container by
        // their container; neither reaches here.
        _ => NodeKind::Stack { gap: 0 },
    }
}

/// A grid of characters in roles, and the regions of it that run an
/// action. A role it does not know, a colour value among them, is the
/// default one: a declared extension never sends a colour.
fn cells<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &Scopes<'a>,
    id: usize,
) -> NodeKind {
    let rows = builder
        .prop(node, scopes, "rows")
        .map(|value| cell_rows(&value))
        .unwrap_or_default();
    // Each row is drawn, so it counts against the cap as a log's lines do.
    builder.count = builder.count.saturating_add(rows.len().saturating_sub(1));
    let mut regions = Vec::new();
    let mut meant = Vec::new();
    if let Some(Value::Array(declared)) = builder.prop(node, scopes, "regions").as_deref() {
        for region in declared.iter().take(REGIONS_MAX) {
            let side = |field: &str| region.get(field).and_then(as_count).unwrap_or(0);
            let Some(action) = region.get("action").and_then(Value::as_str) else {
                continue;
            };
            let (width, height) = (side("w"), side("h"));
            if width == 0 || height == 0 {
                continue;
            }
            regions.push(CellRegion {
                x: side("x"),
                y: side("y"),
                width,
                height,
            });
            meant.push((
                action.to_owned(),
                region.get("item").cloned().unwrap_or(Value::Null),
            ));
        }
    }
    builder.acts.insert(id, Act::Cells { regions: meant });
    NodeKind::Cells { rows, regions }
}

/// `rows`, each a string or a list of `{ch, role}` (or of strings).
fn cell_rows(value: &Value) -> Vec<Vec<CellGlyph>> {
    let Value::Array(rows) = value else {
        return Vec::new();
    };
    let cell = |cell: &Value| match cell {
        Value::String(text) => glyph(text.chars().next(), Role::Default),
        Value::Object(_) => glyph(
            cell.get("ch")
                .and_then(Value::as_str)
                .and_then(|text| text.chars().next()),
            cell.get("role").map(as_role).unwrap_or_default(),
        ),
        _ => glyph(None, Role::Default),
    };
    rows.iter()
        .take(CELLS_ROWS_MAX)
        .map(|row| match row {
            Value::String(text) => text
                .chars()
                .take(CELLS_COLUMNS_MAX)
                .map(|ch| glyph(Some(ch), Role::Default))
                .collect(),
            Value::Array(cells) => cells.iter().take(CELLS_COLUMNS_MAX).map(cell).collect(),
            _ => Vec::new(),
        })
        .collect()
}

/// One cell: a character one column wide, or a blank. A control
/// character would reach the terminal as a byte, and a wide one would
/// push every cell after it out of its column.
fn glyph(ch: Option<char>, role: Role) -> CellGlyph {
    let ch = ch
        .filter(|ch| !ch.is_control() && unicode_width::UnicodeWidthChar::width(*ch) == Some(1))
        .unwrap_or(' ');
    CellGlyph { ch, role }
}

/// A picture as the shelf holds it, named for the next read when it holds
/// none.
fn image<'a>(builder: &mut Builder<'a>, node: &'a Compiled, scopes: &Scopes<'a>) -> NodeKind {
    let name = builder
        .arg(node, scopes, 0)
        .map(|value| scalar_text(&value))
        .unwrap_or_default();
    let height = match builder.count_prop(node, scopes, "height") {
        0 => IMAGE_ROWS,
        rows => rows.min(MEDIA_ROWS_MAX),
    };
    let key = MediaKey::Image(name);
    let (picture, refused) = match builder.lookup.shelf.get(&key) {
        Some(Held::Picture(picture)) => (Some(picture.clone()), None),
        Some(Held::Refused(why)) => (None, Some(Clean::label(why).into_string())),
        _ => (None, None),
    };
    builder.media.insert(key);
    NodeKind::Image {
        picture,
        alt: builder.text_prop(node, scopes, "alt").unwrap_or_default(),
        refused,
        height,
    }
}

/// An icon by the name its argument gives: the host's, or one the manifest
/// declares; another name draws nothing and is kept in the trace.
fn icon<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &Scopes<'a>,
    trace: &mut TraceNode,
) -> NodeKind {
    let named = builder
        .arg(node, scopes, 0)
        .map(|value| scalar_text(&value))
        .unwrap_or_default();
    let glyph = if uze_contract::icons::is_vocabulary(&named) {
        view::IconGlyph::Host(named)
    } else {
        match builder.lookup.icons.iter().find(|icon| icon.name == named) {
            Some(icon) => view::IconGlyph::Declared {
                nerd: icon.nerd.clone(),
                unicode: icon.unicode.clone(),
                ascii: icon.ascii.clone(),
            },
            None => {
                if !named.is_empty() {
                    trace.absent(Absence::UnknownIcon { name: named });
                }
                view::IconGlyph::Unknown
            }
        }
    };
    NodeKind::Icon {
        glyph,
        role: builder.role_prop(node, scopes),
    }
}

/// A declared sprite playing the state `state` names, or its fallback,
/// from when the build first saw it play that state.
fn sprite<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &Scopes<'a>,
    id: usize,
) -> NodeKind {
    let named = builder
        .arg(node, scopes, 0)
        .map(|value| scalar_text(&value))
        .unwrap_or_default();
    let Some(decl) = builder
        .lookup
        .sprites
        .iter()
        .find(|sprite| sprite.id == named)
    else {
        return NodeKind::Sprite {
            frames: Vec::new(),
            fps: 0,
            looped: false,
            since: None,
            height: 1,
            refused: Some(format!(
                "it declares no sprite `{}`",
                Clean::label(&named).as_str()
            )),
        };
    };
    let asked = builder.text_prop(node, scopes, "state").unwrap_or_default();
    let state = decl
        .states
        .iter()
        .find(|state| state.name == asked)
        .or_else(|| decl.states.iter().find(|state| state.name == decl.fallback));
    let height = match builder.count_prop(node, scopes, "height") {
        0 => u16::try_from(decl.frame.1.div_ceil(2))
            .unwrap_or(u16::MAX)
            .clamp(1, IMAGE_ROWS),
        rows => rows.min(MEDIA_ROWS_MAX),
    };
    let key = MediaKey::Sheet(decl.id.clone());
    let (sheet, refused): (&[view::Picture], _) = match builder.lookup.shelf.get(&key) {
        Some(Held::Frames(frames)) => (frames, None),
        Some(Held::Refused(why)) => (&[], Some(Clean::label(why).into_string())),
        _ => (&[], None),
    };
    let frames: Vec<view::Picture> = state
        .map(|state| {
            state
                .frames
                .iter()
                .filter_map(|frame| sheet.get(usize::try_from(*frame).ok()?).cloned())
                .collect()
        })
        .unwrap_or_default();
    builder.media.insert(key);
    let playing = state.map(|state| state.name.clone()).unwrap_or_default();
    let at = format!("{}#{id}", builder.key(node));
    let since = match builder.lookup.before.and_then(|before| before.get(&at)) {
        Some(before) if before.state == playing => before.since,
        _ => builder.lookup.now,
    };
    builder.playing.insert(
        at,
        Playing {
            state: playing,
            since,
        },
    );
    NodeKind::Sprite {
        frames,
        fps: state.map_or(0, |state| u16::try_from(state.fps).unwrap_or(u16::MAX)),
        looped: state.is_some_and(|state| state.looped),
        since,
        height,
        refused,
    }
}

/// Registers `node`'s rows, each drawn from its item of `items`, as rows to
/// choose, and answers which one is.
fn rows_to_choose<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    id: usize,
    items: Vec<Value>,
) -> Option<usize> {
    let rows = items.len();
    let key = builder.key(node);
    let selected = builder
        .env
        .ui
        .get(&key)
        .and_then(|held| held.parse::<usize>().ok())
        .filter(|row| *row < rows)
        // A picker is for choosing: it opens on its first row, so its keys
        // act at once.
        .or_else(|| (rows > 0 && builder.env.context["slot"] == "overlay").then_some(0));
    builder.acts.insert(
        id,
        Act::Rows {
            key,
            rows,
            selected,
            action: literal(node, "action"),
            items,
        },
    );
    selected
}

fn column<'a>(builder: &Builder<'a>, node: &'a Compiled, scopes: &Scopes<'a>, at: usize) -> String {
    let text = builder
        .arg(node, scopes, at)
        .map(|value| scalar_text(&value));
    Clean::label(&text.unwrap_or_default()).into_string()
}

fn progress<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
) -> NodeKind {
    let mut segments = builder.expand(&node.children, scopes, &mut trace.children, make_segment);
    if segments.is_empty()
        && let Some(ratio) = builder
            .prop(node, scopes, "ratio")
            .and_then(|value| as_number(&value))
    {
        segments.push(Segment {
            weight: 1,
            filled: thousandths(ratio),
            role: builder.role_prop(node, scopes),
        });
    }
    NodeKind::Progress {
        segments,
        line: builder.word_prop(node, scopes, "style").as_deref() == Some("line"),
    }
}

/// A `Box`'s layout, every value resolved: a size or a role the data names
/// that is not one is left out, so the box is drawn as if it named none.
fn box_layout<'a>(builder: &Builder<'a>, node: &'a Compiled, scopes: &[&'a Value]) -> NodeKind {
    let padding = builder.count_prop(node, scopes, "padding");
    let side = |name: &str| match builder.prop(node, scopes, name) {
        Some(_) => builder.count_prop(node, scopes, name),
        None => padding,
    };
    // An empty ground is none: a lookup's default names no ground for the
    // rows it leaves bare.
    let ground = builder
        .prop(node, scopes, "ground")
        .filter(|value| !matches!(&**value, Value::Null) && value.as_str() != Some(""))
        .map(|value| as_role(&value))
        .map(|role| view::Ground {
            role,
            soft: builder.word_prop(node, scopes, "tone").as_deref() == Some("soft"),
        });
    let border = match builder.word_prop(node, scopes, "border").as_deref() {
        Some("line") => Some(view::BorderStyle::Line),
        Some("round") => Some(view::BorderStyle::Round),
        Some("heavy") => Some(view::BorderStyle::Heavy),
        _ => None,
    }
    .map(|style| view::Border {
        style,
        role: builder
            .named_role(node, scopes, "border-role")
            .unwrap_or(Role::Faint),
    });
    NodeKind::Box(view::BoxLayout {
        row: builder.word_prop(node, scopes, "direction").as_deref() == Some("row"),
        wrap: builder.flag_prop(node, scopes, "wrap"),
        gap: builder.count_prop(node, scopes, "gap"),
        width: builder
            .prop(node, scopes, "width")
            .and_then(|value| uze_contract::catalog::Size::parse(&value)),
        height: builder
            .prop(node, scopes, "height")
            .and_then(|value| as_count(&value)),
        pad_x: side("padding-x"),
        pad_y: side("padding-y"),
        justify: match builder.word_prop(node, scopes, "justify").as_deref() {
            Some("center") => view::Justify::Center,
            Some("end") => view::Justify::End,
            Some("between") => view::Justify::Between,
            _ => view::Justify::Start,
        },
        ground,
        border,
    })
}

fn tabs<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
    id: usize,
) -> NodeKind {
    let declared = builder.expand(&node.children, scopes, &mut trace.children, make_tab);
    let key = builder.key(node);
    let held = builder.env.ui.get(&key);
    let active = declared
        .iter()
        .position(|(_, value)| Some(value) == held)
        .unwrap_or(0);
    let tabs = declared
        .iter()
        .enumerate()
        .map(|(at, (label, _))| Tab {
            label: control_label(label.clone()),
            active: at == active,
        })
        .collect();
    let values = declared.into_iter().map(|(_, value)| value).collect();
    builder.acts.insert(
        id,
        Act::Tabs {
            key,
            values,
            active,
        },
    );
    NodeKind::Tabs { tabs }
}

fn make_mark<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
) -> Option<Role> {
    if node.name != NodeName::Mark {
        trace.absent(Absence::Misplaced);
        return None;
    }
    Some(builder.role_prop(node, scopes))
}

fn make_segment<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
) -> Option<Segment> {
    if node.name != NodeName::Segment {
        trace.absent(Absence::Misplaced);
        return None;
    }
    let number = |name| {
        builder
            .prop(node, scopes, name)
            .and_then(|value| as_number(&value))
    };
    let weight = number("weight")
        .unwrap_or(1.0)
        .round()
        .clamp(0.0, f64::from(u32::MAX)) as u32;
    Some(Segment {
        weight,
        filled: thousandths(number("ratio").unwrap_or(0.0)),
        role: builder.role_prop(node, scopes),
    })
}

/// A tab's label and the value it sets.
fn make_tab<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
) -> Option<(String, String)> {
    if node.name != NodeName::Tab {
        trace.absent(Absence::Misplaced);
        return None;
    }
    let label = builder.label(node, scopes);
    let value = literal(node, "value").unwrap_or_else(|| label.clone());
    Some((label, value))
}

/// A select's choices, the one held (or its first) chosen.
fn select<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
    id: usize,
) -> NodeKind {
    let declared = builder.expand(&node.children, scopes, &mut trace.children, make_choice);
    let key = builder.key(node);
    let held = builder.env.ui.get(&key);
    let chosen = declared
        .iter()
        .position(|(_, value)| Some(value) == held)
        .unwrap_or(0);
    builder.control(id, &key, None);
    builder.in_form(node, &key);
    let (options, values): (Vec<String>, Vec<String>) = declared.into_iter().unzip();
    builder.acts.insert(
        id,
        Act::Select {
            key,
            values,
            chosen,
        },
    );
    NodeKind::Select {
        label: builder.label(node, scopes),
        options,
        chosen,
        focused: false,
    }
}

/// A choice's label and the value it is held as.
fn make_choice<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &mut Scopes<'a>,
    trace: &mut TraceNode,
) -> Option<(String, String)> {
    if node.name != NodeName::Choice {
        trace.absent(Absence::Misplaced);
        return None;
    }
    let label = builder.label(node, scopes);
    let value = literal(node, "value").unwrap_or_else(|| label.clone());
    Some((label, value))
}

/// A line of text as the host holds it.
fn field<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &Scopes<'a>,
    id: usize,
) -> NodeKind {
    let key = builder.key(node);
    let value = builder.env.ui.get(&key).cloned().unwrap_or_default();
    builder.field_control(id, &key);
    let form = builder.in_form(node, &key);
    builder.acts.insert(id, Act::Field { key, form });
    NodeKind::Field {
        label: builder.label(node, scopes),
        value: Clean::label(&value).into_string(),
        placeholder: builder
            .text_prop(node, scopes, "placeholder")
            .unwrap_or_default(),
        focused: false,
        editing: false,
    }
}

/// The word a form's button says when it names none.
const SUBMIT: &str = "send";

/// A control's label as the host draws it: lowercase, as every button,
/// tab and switch UZE draws is, whatever the extension wrote. Only what is
/// drawn: a tab's value, when it names none, stays the label as written.
fn control_label(label: String) -> String {
    label.to_lowercase()
}

/// A form: its own button, which sends what its fields hold to its `action`.
fn form<'a>(
    builder: &mut Builder<'a>,
    node: &'a Compiled,
    scopes: &Scopes<'a>,
    built: FormBuilt,
    item: Option<Cow<'a, Value>>,
) -> NodeKind {
    builder.form_control(built.node, &built.named);
    builder.acts.insert(
        built.node,
        Act::Form {
            action: literal(node, "action").unwrap_or_default(),
            item: item.map_or(Value::Null, Cow::into_owned),
            fields: built.fields,
        },
    );
    NodeKind::Form {
        submit: builder
            .text_prop(node, scopes, "submit")
            .filter(|said| !said.is_empty())
            .map(control_label)
            .unwrap_or_else(|| SUBMIT.to_owned()),
        focused: false,
    }
}

/// A ratio as thousandths, held to `0..=1000`.
/// A gauge's role: its own until its ratio reaches the `warning`
/// threshold, then `warning`, then `danger` past that one.
fn gauge<'a>(builder: &Builder<'a>, node: &'a Compiled, scopes: &Scopes<'a>) -> NodeKind {
    let number = |name: &str| {
        builder
            .prop(node, scopes, name)
            .and_then(|value| as_number(&value))
    };
    let ratio = number("ratio").unwrap_or(0.0).clamp(0.0, 1.0);
    let reached = |name: &str| number(name).is_some_and(|threshold| ratio >= threshold);
    let role = if reached("danger") {
        Role::Danger
    } else if reached("warning") {
        Role::Warning
    } else {
        builder.role_prop(node, scopes)
    };
    NodeKind::Gauge {
        label: builder.label(node, scopes),
        filled: thousandths(ratio),
        role,
    }
}

/// The largest series a chart draws, so a fixture cannot widen a view
/// without limit.
const CHART_MAX: usize = 512;
/// How tall a bar chart is when it does not say.
const BARS_HEIGHT: u16 = 4;
/// The tallest a bar chart may be.
const BARS_MAX: u16 = 24;

/// A chart's series as thousandths of its largest value: negative and
/// non-numeric values draw as nothing.
/// A chart whose data is not numbers says so: drawing what could not be
/// read as zero would show a fall that never happened.
fn chart_notice(text: &str) -> NodeKind {
    NodeKind::Notice {
        text: Clean::label(text).into_string(),
        role: Role::Warning,
    }
}

fn chart<'a>(builder: &Builder<'a>, node: &'a Compiled, scopes: &Scopes<'a>) -> NodeKind {
    let series = builder.prop(node, scopes, "series");
    let values: Vec<f64> = match series.as_deref() {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(list)) => {
            let read: Vec<Option<f64>> = list.iter().take(CHART_MAX).map(as_number).collect();
            let unread = read.iter().filter(|value| value.is_none()).count();
            if unread > 0 {
                return chart_notice(&format!(
                    "Chart: {unread} of {} values are not numbers",
                    read.len()
                ));
            }
            read.into_iter()
                .flatten()
                .map(|value| value.max(0.0))
                .collect()
        }
        Some(_) => return chart_notice("Chart: its series is not a list of numbers"),
    };
    let top = values.iter().copied().fold(0.0_f64, f64::max);
    let levels = values
        .iter()
        .map(|value| match top > 0.0 {
            true => thousandths(value / top),
            false => 0,
        })
        .collect();
    let kind = match builder
        .prop(node, scopes, "kind")
        .as_deref()
        .and_then(Value::as_str)
    {
        Some("bar") => ChartKind::Bar,
        _ => ChartKind::Sparkline,
    };
    let height = match kind {
        ChartKind::Sparkline => 1,
        ChartKind::Bar => match builder.count_prop(node, scopes, "height") {
            0 => BARS_HEIGHT,
            asked => asked.min(BARS_MAX),
        },
    };
    NodeKind::Chart {
        kind,
        levels,
        height,
        role: builder.role_prop(node, scopes),
    }
}

fn thousandths(ratio: f64) -> u16 {
    (ratio * 1000.0).round().clamp(0.0, 1000.0) as u16
}

fn align(value: Option<&Value>) -> Align {
    match value.and_then(Value::as_str) {
        Some("center") => Align::Center,
        Some("end") => Align::End,
        _ => Align::Start,
    }
}

/// The most lines one `Log` keeps: its latest, as a log is read from its
/// end.
const LOG_MAX: usize = 500;

/// A log's lines: a list of them, or one string of several. A line may be
/// an object with `text` and a `role`, for a log whose lines have a tone.
fn log_lines(value: &Value) -> Vec<view::Span> {
    let mut lines = Vec::new();
    let mut push = |text: &str, role: Role| {
        for line in Clean::text(text).lines() {
            lines.push(view::Span::clean(line, role));
        }
    };
    match value {
        Value::Array(entries) => {
            for entry in &entries[entries.len().saturating_sub(LOG_MAX)..] {
                match entry {
                    Value::Object(fields) => push(
                        &fields.get("text").map(scalar_text).unwrap_or_default(),
                        fields.get("role").map(as_role).unwrap_or_default(),
                    ),
                    other => push(&scalar_text(other), Role::Default),
                }
            }
        }
        Value::String(text) => push(text, Role::Default),
        _ => {}
    }
    let keep = lines.len().saturating_sub(LOG_MAX);
    lines.drain(..keep);
    lines
}
