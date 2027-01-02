//! The places a declared extension stands beyond a view, a section and a
//! drawer: a status row in the sidebar's header, a band over the agent's
//! pane, and an overlay over the frame.

use super::support::*;
use super::{
    ExtensionAnswer, Hosted, HostedExtensions, LoadedExtension, WorkspaceHit, WorkspaceModel,
};
use crossterm::event::{MouseButton, MouseEventKind};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use uze_application::{CompiledExtension, ExtensionIdentity, InstalledExtension};
use uze_extensions::contract::{Extension, Outcome, SurfaceInfo};
use uze_extensions::view::{
    Align, BoxLayout, Command, Content, Ground, Layout, Node, NodeAct, NodeKind, Role,
    ScrollDirection, ScrollTarget, Section, Size, Span, View, ViewHit,
};
use uze_extensions::{Answer, ExtensionHit, Question};

/// An engine that draws, on every surface, the text its source last
/// answered, or why it is told nothing, and on its overlay a button that
/// copies a note.
struct Probe {
    text: String,
    withheld: Option<String>,
    /// What its item draws instead of a text, by its name in [`shaped`].
    shape: Option<String>,
}

fn holding(kind: NodeKind, children: Vec<Node>) -> Node {
    let mut node = Node::new(0, kind);
    node.children = children;
    node
}

fn shaped(shape: &str) -> Node {
    let list = NodeKind::List {
        selected: None,
        empty: None,
        gap: 0,
    };
    let elapsed = |since_ms| NodeKind::Elapsed {
        since_ms,
        until_ms: None,
        role: Role::Default,
    };
    Node::new(
        0,
        match shape {
            "ground" => NodeKind::Box(BoxLayout {
                ground: Some(Ground {
                    role: Role::Accent,
                    soft: false,
                }),
                height: Some(1),
                pad_x: 2,
                ..BoxLayout::default()
            }),
            "unstarted" => elapsed(None),
            "running" => elapsed(Some(0)),
            "bare list" => list,
            "row" => return holding(list, vec![text(1, "6h12")]),
            "button" => {
                return holding(
                    NodeKind::Row {
                        gap: 1,
                        align: Align::Start,
                    },
                    vec![
                        text(1, "at"),
                        Node::new(
                            COPY,
                            NodeKind::Button {
                                label: "copy".to_owned(),
                                primary: false,
                                focused: false,
                            },
                        ),
                    ],
                );
            }
            "two lines" => {
                return holding(
                    NodeKind::Stack { gap: 0 },
                    vec![text(1, "above"), text(3, "below")],
                );
            }
            other => panic!("no shape {other}"),
        },
    )
}

const COPY: usize = 2;

fn text(id: usize, said: &str) -> Node {
    Node::new(
        id,
        NodeKind::Text {
            spans: vec![Span::new(said.to_owned(), Role::Default)],
            truncate: false,
            still: false,
            link: None,
        },
    )
}

impl Extension for Probe {
    fn identity(&self) -> String {
        "probe".to_owned()
    }

    fn surfaces(&self) -> Vec<SurfaceInfo> {
        Vec::new()
    }

    fn view(&self, surface: &str, _space: Size) -> Option<View> {
        let mut root = Node::new(0, NodeKind::Stack { gap: 0 });
        if !self.text.is_empty() {
            root.children.push(text(1, &self.text));
        }
        if let Some(why) = &self.withheld {
            root = Node::new(0, NodeKind::Withheld { text: why.clone() });
        }
        if let Some(shape) = self.shape.as_deref().filter(|_| surface == "today") {
            root = shaped(shape);
        }
        if surface == "picker" {
            root.children.push(Node::new(
                COPY,
                NodeKind::Button {
                    label: "Copy the note".to_owned(),
                    primary: false,
                    focused: false,
                },
            ));
        }
        Some(View {
            tabs: Vec::new(),
            title: vec![Span::new("Notes", Role::Muted)],
            caption: Vec::new(),
            navigator: None,
            content: Content::Tree {
                heading: String::new(),
                scroll: 0,
                head: 0,
                sight: None,
                header: Some(Default::default()),
                root,
            },
            footer: vec![Command::Close],
            notice: None,
            confirm: None,
            modes: Vec::new(),
            subjects: Vec::new(),
            layout: Layout::Sidebar,
            trail: Vec::new(),
            label: String::new(),
        })
    }

    fn section(&self, _surface: &str, _collapsed: bool) -> Option<Section> {
        None
    }

    fn command(
        &mut self,
        _surface: &str,
        command: Command,
        _space: Size,
        _gesture: Option<uze_extensions::contract::Gesture>,
    ) -> Outcome {
        match command {
            Command::Close => Outcome::Close,
            _ => Outcome::Stay,
        }
    }

    fn hit(
        &mut self,
        _surface: &str,
        hit: ViewHit,
        _space: Size,
        _gesture: Option<uze_extensions::contract::Gesture>,
    ) -> Outcome {
        match hit {
            ViewHit::Node {
                node: COPY,
                act: NodeAct::Press,
            } => Outcome::Copy("a note".to_owned()),
            _ => Outcome::Stay,
        }
    }

    fn scroll(
        &mut self,
        _surface: &str,
        _target: ScrollTarget,
        _direction: ScrollDirection,
        _space: Size,
    ) {
    }
}

impl Hosted for Probe {
    fn set_data(&mut self, _source: &str, data: uze_application::SourceData) {
        if let Ok(data) = data {
            self.text = data["text"].as_str().unwrap_or_default().to_owned();
            self.withheld = data["withheld"].as_str().map(str::to_owned);
            self.shape = data["shape"].as_str().map(str::to_owned);
        }
    }

    fn press(
        &mut self,
        _surface: &str,
        action: &str,
        _gesture: Option<uze_extensions::contract::Gesture>,
    ) -> Outcome {
        match action {
            "open-picker" => Outcome::Show("picker".to_owned()),
            _ => Outcome::Stay,
        }
    }
}

fn probe(_compiled: CompiledExtension, _locale: &str) -> Box<dyn Hosted> {
    Box::new(Probe {
        text: String::new(),
        withheld: None,
        shape: None,
    })
}

fn identity(id: &str) -> ExtensionIdentity {
    ExtensionIdentity {
        marketplace: "proving".to_owned(),
        id: id.to_owned(),
    }
}

fn installed(id: &str) -> InstalledExtension {
    InstalledExtension {
        identity: identity(id),
        dir: PathBuf::from(format!("/proving/plugins/proof/extensions/{id}")),
        linked: false,
    }
}

fn surface(id: &str, slot: uze_contract::Slot) -> uze_contract::SurfaceDecl {
    uze_contract::SurfaceDecl {
        band: (slot == uze_contract::Slot::Band).then_some(uze_contract::BandDecl {
            rows: 2,
            place: uze_contract::BandPlace::Top,
        }),
        bar: (slot == uze_contract::Slot::Bar).then_some(uze_contract::BarDecl::default()),
        drawer: (slot == uze_contract::Slot::Drawer).then_some(uze_contract::DrawerDecl::default()),
        id: id.to_owned(),
        slot,
        view: format!("{id}.kdl"),
        source: "notes".to_owned(),
        title: Some(match slot {
            uze_contract::Slot::Overlay => "Notes".to_owned(),
            _ => id.to_owned(),
        }),
        applies_when: None,
    }
}

/// `id`, declaring `surfaces`, its one source a fixture: it runs nothing,
/// so it is on wherever its switch is.
fn compiled(id: &str, surfaces: Vec<uze_contract::SurfaceDecl>) -> CompiledExtension {
    CompiledExtension {
        identity: identity(id),
        manifest: uze_contract::Manifest {
            protocol: 1,
            id: id.to_owned(),
            name: id.to_owned(),
            description: String::new(),
            surfaces,
            needs: Vec::new(),
            wants: Vec::new(),
            sources: vec![uze_contract::SourceDecl::new(
                "notes",
                uze_contract::SourceKind::Fixture("fixtures/notes.json".to_owned()),
            )],
            actions: Vec::new(),
            exec: Vec::new(),
            preferences: Vec::new(),
            sprites: Vec::new(),
            icons: Vec::new(),
            mcp: Vec::new(),
        },
        views: BTreeMap::new(),
    }
}

fn loaded(compiled: CompiledExtension) -> LoadedExtension {
    LoadedExtension {
        installed: installed(&compiled.identity.id),
        stamp: 1,
        compiled: Ok(compiled),
        data: BTreeMap::new(),
    }
}

/// The agent in front, with `hosted` found and compiled.
fn hosting(hosted: Vec<CompiledExtension>) -> WorkspaceModel {
    let (mut model, first, _second) = two_agents_with_shells();
    select_tab(&mut model, first);
    model.remembered.declared = HostedExtensions {
        engine: probe,
        discovered_at: Some(std::time::Instant::now()),
        ..HostedExtensions::default()
    };
    let discovered = hosted
        .iter()
        .map(|compiled| installed(&compiled.identity.id))
        .collect();
    assert!(model.absorb_extension_answer(ExtensionAnswer {
        preferences: BTreeMap::new(),
        discovery: true,
        discovered: Some(discovered),
        recompiled: Vec::new(),
        records: Default::default(),
        sites: Default::default(),
        loaded: hosted.into_iter().map(loaded).collect(),
    }));
    model
}

/// `notes`, with a view, a status row, a two-row band and an overlay.
fn hosting_notes() -> WorkspaceModel {
    hosting(vec![compiled(
        "notes",
        vec![
            surface("board", uze_contract::Slot::View),
            surface("meter", uze_contract::Slot::Status),
            surface("strip", uze_contract::Slot::Band),
            surface("picker", uze_contract::Slot::Overlay),
        ],
    )])
}

/// What `id`'s source answers now: `said`, or nothing when it is empty.
fn answers(model: &mut WorkspaceModel, id: &str, said: &str) {
    told(model, id, serde_json::json!({ "text": said }));
}

/// `id`'s item draws `shape` rather than a text.
fn draws(model: &mut WorkspaceModel, id: &str, shape: &str) {
    told(model, id, serde_json::json!({ "shape": shape }));
}

/// `id`'s source is told nothing, as while its new grants wait for consent.
fn withheld(model: &mut WorkspaceModel, id: &str) {
    told(
        model,
        id,
        serde_json::json!({ "withheld": "needs consent" }),
    );
}

fn told(model: &mut WorkspaceModel, id: &str, data: serde_json::Value) {
    model
        .remembered
        .declared
        .engines
        .get_mut(&super::Owner::Declared(identity(id)))
        .expect("hosted")
        .set_data("notes", Ok(data));
    model.dirty = true;
}

fn slot_of(model: &WorkspaceModel, surface: &str) -> u32 {
    model
        .remembered
        .declared
        .slots
        .iter()
        .find(|slot| slot.owner.declared().is_some() && slot.surface.id == surface)
        .expect("hosted")
        .id
}

const ROOMY: ratatui::layout::Rect = ratatui::layout::Rect::new(0, 0, 120, 40);

fn layout(model: &WorkspaceModel) -> super::WorkspaceLayout {
    super::compute_layout(ROOMY, model.sidebar_width, model.reserved())
}

/// The sidebar's rows as drawn, each cut at the column's edge.
fn sidebar_rows(model: &mut WorkspaceModel) -> Vec<String> {
    let width = usize::from(layout(model).sidebar.width);
    frame_rows_at(model, ROOMY)
        .into_iter()
        .map(|row| row.chars().take(width).collect::<String>())
        .collect()
}

#[test]
fn a_status_row_stands_under_the_header_folded_and_an_empty_answer_frees_it() {
    let mut model = hosting_notes();
    answers(
        &mut model,
        "notes",
        "GPU 9% · a tail far too long for any sidebar to hold whole",
    );
    let rows = sidebar_rows(&mut model);
    let row = rows
        .iter()
        .position(|row| row.contains("GPU 9%"))
        .unwrap_or_else(|| panic!("the status row is drawn: {rows:#?}"));
    assert_eq!(row, 2, "beneath the header and its rule: {rows:#?}");
    assert!(rows[row].contains('…'), "folded, never wrapped: {rows:#?}");
    assert!(
        !rows[row + 1].contains("sidebar"),
        "nothing of it on the next row: {rows:#?}"
    );

    let before = rows[row + 1].clone();
    answers(&mut model, "notes", "");
    let rows = sidebar_rows(&mut model);
    assert!(!rows.iter().any(|row| row.contains("GPU")), "{rows:#?}");
    assert_eq!(rows[row], before, "the rows under it move up into its row");
}

#[test]
fn the_status_rows_follow_the_operators_order_and_discovery_without_one() {
    let mut model = hosting(vec![
        compiled("clock", vec![surface("time", uze_contract::Slot::Status)]),
        compiled("notes", vec![surface("meter", uze_contract::Slot::Status)]),
    ]);
    answers(&mut model, "clock", "12:00");
    answers(&mut model, "notes", "GPU 9%");
    let at = |rows: &[String], said: &str| rows.iter().position(|row| row.contains(said));
    let rows = sidebar_rows(&mut model);
    assert!(
        at(&rows, "12:00") < at(&rows, "GPU 9%"),
        "in the order they were found: {rows:#?}"
    );

    model.management_layout.status_order = vec![identity("notes").to_string()];
    let rows = sidebar_rows(&mut model);
    assert!(
        at(&rows, "GPU 9%") < at(&rows, "12:00"),
        "the one the operator moved up first: {rows:#?}"
    );
}

/// The pane of the agent in front, with no band over it: under the same
/// bar, which stands for what is installed, never for what answers.
fn unbanded(model: &WorkspaceModel) -> ratatui::layout::Rect {
    let reserved = super::render::Reserved {
        bar: model.has_bar(),
        ..Default::default()
    };
    super::compute_layout(ROOMY, model.sidebar_width, reserved).pane
}

#[test]
fn a_band_takes_its_rows_before_the_pane_is_sized_and_no_answer_resizes_it() {
    let mut model = hosting_notes();
    let whole = unbanded(&model);
    let waiting = layout(&model);
    assert_eq!(waiting.pane.y, whole.y + 2, "two rows off the top");
    assert_eq!(waiting.pane.height, whole.height - 2);
    assert_eq!(waiting.pane.width, whole.width);
    let band = waiting.bands[0].1;
    assert_eq!(
        band,
        ratatui::layout::Rect::new(whole.x, whole.y, whole.width, 2)
    );

    answers(&mut model, "notes", "phase 3 of 5");
    assert_eq!(layout(&model).pane, waiting.pane, "an answer sizes nothing");
    let rows = frame_rows_at(&mut model, ROOMY);
    let first: String = rows[usize::from(band.y)]
        .chars()
        .skip(usize::from(band.x))
        .collect();
    assert!(first.contains("phase 3 of 5"), "{rows:#?}");
    assert!(
        !first.trim_end().ends_with("notes"),
        "no id at the end of its first row, which read as a button: {first:?}"
    );

    answers(&mut model, "notes", "");
    assert_eq!(
        layout(&model).pane,
        waiting.pane,
        "nor does answering nothing"
    );
    let rows = frame_rows_at(&mut model, ROOMY);
    assert!(!rows.iter().any(|row| row.contains("phase 3")), "{rows:#?}");

    // Nor does its source not applying here, nor being asked again.
    let mut model = hosting_a_band_of_a_script();
    let sized = layout(&model).pane;
    assert_eq!(sized, waiting.pane);
    let elsewhere = uze_extensions::contract::Checkout {
        root: PathBuf::from("/notes"),
        display: "/notes".to_owned(),
        target: None,
        agent: None,
    };
    for asked in ["first", "again"] {
        let engine = model
            .remembered
            .declared
            .engines
            .get_mut(&super::Owner::Declared(identity("notes")))
            .expect("hosted");
        engine.reconsider();
        engine.focus(Some(&elsewhere));
        for job in engine.jobs() {
            engine.absorb((job.run)(&Elsewhere));
        }
        let absent = engine
            .declared()
            .and_then(|engine| engine.not_here("notes"));
        assert!(absent.is_some(), "{asked}: it does not apply");
        assert_eq!(layout(&model).pane, sized, "{asked}");
    }

    // A path its source names is known missing before any answer, and no
    // row is taken for it.
    let model = hosting_a_band_for(Some(".planning"));
    assert_eq!(layout(&model).pane, whole);
}

/// `notes` as the real engine runs it: a two-row band over a script.
fn hosting_a_band_of_a_script() -> WorkspaceModel {
    hosting_a_band_for(None)
}

/// [`hosting_a_band_of_a_script`], its source for the checkouts holding
/// `path` alone.
fn hosting_a_band_for(path: Option<&str>) -> WorkspaceModel {
    let mut band = compiled("notes", vec![surface("strip", uze_contract::Slot::Band)]);
    band.manifest.sources[0].kind = uze_contract::SourceKind::Script("strip.uze".to_owned());
    band.manifest.sources[0].applies_when = path.map(str::to_owned);
    band.views.insert(
        "strip.kdl".to_owned(),
        uze_contract::CompiledView {
            file: "strip.kdl".to_owned(),
            items: Vec::new(),
            regions: BTreeMap::new(),
            templates: BTreeMap::new(),
            lookups: Vec::new(),
        },
    );
    let mut model = hosting(vec![band.clone()]);
    model.remembered.declared.engines.insert(
        super::Owner::Declared(identity("notes")),
        Box::new(uze_extensions::declared::DeclaredExtension::new(band, "en")),
    );
    model
        .remembered
        .declared
        .extensions
        .get_mut(&identity("notes"))
        .expect("hosted")
        .record = Some(Some(uze_application::ExtensionConsent {
        enabled_everywhere: true,
        ..Default::default()
    }));
    model
}

/// A machine where no extension has a checkout.
struct Elsewhere;

impl uze_extensions::Host for Elsewhere {
    fn answer(&self, _: Question) -> Answer {
        Answer::not_here("/notes is not inside a Git checkout")
    }
    fn git(&self, _: &Path, _: &[&str], _: &[i32]) -> Result<String, String> {
        Err("no git here".to_owned())
    }
    fn repository_root(&self, _: &Path) -> Result<PathBuf, String> {
        Err("no git here".to_owned())
    }
    fn read_file(&self, _: &Path) -> Result<String, uze_extensions::Unreadable> {
        Err(uze_extensions::Unreadable::NotText)
    }
    fn list_dir(&self, _: &Path) -> Result<Vec<uze_extensions::DirEntry>, String> {
        Ok(Vec::new())
    }
    fn write_file(&self, _: &Path, _: &Path, _: &str) -> Result<(), String> {
        Err("read only".to_owned())
    }
    fn delete_file(&self, _: &Path, _: &Path) -> Result<(), String> {
        Err("read only".to_owned())
    }
    fn restore_to_head(&self, _: &Path, _: &[PathBuf]) -> Result<(), String> {
        Err("read only".to_owned())
    }
    fn syntax_theme(&self) -> String {
        String::new()
    }
}

#[test]
fn a_band_stands_over_an_agents_own_pane_in_a_project_it_is_enabled_in() {
    let mut model = hosting_notes();
    assert_eq!(model.reserved().bands.len(), 1);

    // One that runs code is enabled project by project.
    let notes = identity("notes");
    model
        .remembered
        .declared
        .extensions
        .get_mut(&notes)
        .expect("hosted")
        .per_project = true;
    assert!(model.reserved().bands.is_empty(), "not enabled anywhere");
    let project = model
        .projects
        .get(model.agent_directory_in_front().expect("an agent in front"))
        .cloned()
        .expect("its project");
    model
        .remembered
        .declared
        .extensions
        .get_mut(&notes)
        .expect("hosted")
        .record = Some(Some(uze_application::ExtensionConsent {
        enabled_in: [project].into(),
        ..Default::default()
    }));
    assert_eq!(model.reserved().bands.len(), 1, "enabled in its project");

    // The agent's shell is no agent's pane.
    let shell = model
        .session
        .as_ref()
        .unwrap()
        .selected_space()
        .tabs
        .iter()
        .find(|tab| tab.label == "Agent one shell")
        .map(|tab| tab.id)
        .expect("the agent's shell");
    select_tab(&mut model, shell);
    assert!(model.reserved().bands.is_empty(), "{:?}", model.reserved());

    // Switched off, it takes its rows back.
    let first = model.agent_tab_in_front.expect("the agent");
    select_tab(&mut model, first);
    model.follow_extension_switch(std::collections::BTreeSet::from([notes.to_string()]));
    assert!(model.reserved().bands.is_empty());
}

#[test]
fn a_click_on_the_panes_first_row_under_a_top_band_reaches_it_as_its_first_row() {
    let home = uze_application::UzeHome::at(uze_testkit::temp::scratch("band-click"));
    let mut model = hosting_notes();
    answers(&mut model, "notes", "phase 3 of 5");
    let pane = model.focused_pane();
    let mut snapshot = super::render::blank_pane(pane, 80, 24);
    snapshot.mouse = uze_terminal::MouseMode {
        reports_clicks: true,
        reports_drag: false,
        sgr: true,
    };
    model.panes.insert(pane, snapshot);
    let mut driven = driven(model, &home);
    driven.area = ROOMY;
    driven.frame();
    let drawn = layout(&driven.attach.model);
    let _ = driven.sent();

    let click = |driven: &mut Driven<'_>, column, row| {
        driven.press(column, row);
        driven.mouse(column, row, MouseEventKind::Up(MouseButton::Left));
    };
    click(&mut driven, drawn.pane.x, drawn.pane.y);
    let sent = driven.sent();
    assert!(
        sent.iter().any(|request| matches!(
            request,
            crate::ui::orchestrator::ClientRequest::Input { bytes, .. }
                if bytes.as_slice() == b"\x1b[<0;1;1M"
        )),
        "its own first row and column: {sent:?}"
    );

    // A press on the band itself is never the agent's.
    let band = drawn.bands[0].1;
    click(&mut driven, band.x, band.y);
    assert!(
        !driven.sent().iter().any(|request| matches!(
            request,
            crate::ui::orchestrator::ClientRequest::Input { .. }
        )),
        "the band's rows reach no agent"
    );
}

#[test]
fn an_overlay_opens_from_its_action_attributed_and_esc_gives_the_view_back() {
    let home = uze_application::UzeHome::at(uze_testkit::temp::scratch("overlay-action"));
    let mut model = hosting_notes();
    answers(&mut model, "notes", "three notes");
    let board = slot_of(&model, "board");
    let picker = slot_of(&model, "picker");
    super::open_surface(&mut model, board);
    let mut driven = driven(model, &home);
    driven.area = ROOMY;
    let owner = identity("notes").to_string();
    let action =
        uze_keys::extension::intern(&uze_keys::extension::action_name(&owner, "open-picker"));
    driven.attach.model.press_declared_action(action);
    assert_eq!(driven.attach.model.open_overlay, Some(picker), "opened");

    driven.frame();
    let rows = frame_rows_at(&mut driven.attach.model, ROOMY);
    let card = super::render::overlay_card(ROOMY);
    assert_eq!(
        (card.width, card.height),
        (84, 28),
        "seventy percent each way"
    );
    let strip: String = rows[usize::from(card.y + 1)]
        .chars()
        .skip(usize::from(card.x))
        .take(usize::from(card.width))
        .collect();
    assert!(
        strip.contains("Notes") && !strip.contains("proof@proving"),
        "headed by its title, not whose it is: {rows:#?}"
    );
    assert!(
        rows.iter().any(|row| row.contains("Copy the note")),
        "{rows:#?}"
    );

    driven.press_key(key_event(uze_keys::Chord::parse("esc").unwrap()));
    assert_eq!(driven.attach.model.open_overlay, None, "esc closes it");
    assert_eq!(
        driven.attach.model.open_slot,
        Some(board),
        "and the view it opened over is in front again"
    );
}

#[test]
fn an_overlay_is_offered_in_the_index_and_opens_from_it() {
    let model = hosting_notes();
    let picker = slot_of(&model, "picker");
    let doors = model.declared_view_doors();
    let door = doors
        .iter()
        .find(|door| door.label() == "Open Notes")
        .unwrap_or_else(|| panic!("offered: {doors:?}"));
    assert_eq!(door.description(), "notes@proving");
    let home = uze_application::UzeHome::at(uze_testkit::temp::scratch("overlay-index"));
    let mut driven = driven(model, &home);
    let uze_keys::Action::Extension(id) = *door else {
        panic!("an extension's door");
    };
    assert!(driven.attach.model.open_declared_door(id));
    assert_eq!(driven.attach.model.open_overlay, Some(picker));
    assert_eq!(driven.attach.model.open_slot, None, "over the pane");
}

#[test]
fn an_overlay_is_modal_a_click_in_it_is_its_own_and_one_outside_closes_it() {
    let home = uze_application::UzeHome::at(uze_testkit::temp::scratch("overlay-click"));
    let mut model = hosting_notes();
    let picker = slot_of(&model, "picker");
    model.open_overlay(picker);
    let mut driven = driven(model, &home);
    driven.area = ROOMY;
    driven.frame();
    let copy = driven.hit(|hit| {
        *hit == WorkspaceHit::Extension(ExtensionHit {
            slot: picker,
            hit: ViewHit::Node {
                node: COPY,
                act: NodeAct::Press,
            },
        })
    });
    driven.press(copy.x, copy.y);
    assert_eq!(
        driven.attach.model.clipboard.as_deref(),
        Some("a note"),
        "its button is its engine's"
    );
    assert_eq!(driven.attach.model.open_overlay, Some(picker), "still open");

    // A letter is the overlay's, never the agent's behind it.
    let _ = driven.sent();
    driven.press_key(key_event(uze_keys::Chord::parse("x").unwrap()));
    assert!(
        !driven.sent().iter().any(|request| matches!(
            request,
            crate::ui::orchestrator::ClientRequest::Input { .. }
        )),
        "sealed"
    );

    driven.frame();
    let close = driven.hit(|hit| *hit == WorkspaceHit::CloseOverlay);
    driven.press(close.x, close.y);
    assert_eq!(driven.attach.model.open_overlay, None, "its mark closes it");

    driven.attach.model.open_overlay(picker);
    driven.frame();
    driven.press(0, ROOMY.bottom() - 1);
    assert_eq!(driven.attach.model.open_overlay, None, "a click outside");
    assert!(
        !driven.attach.model.recent.open,
        "and reaches nothing under it"
    );
}

#[test]
fn an_overlay_card_keeps_its_least_room_on_a_small_frame() {
    let small = ratatui::layout::Rect::new(0, 0, 50, 12);
    let card = super::render::overlay_card(small);
    assert_eq!((card.width, card.height), (40, 10));
    assert_eq!((card.x, card.y), (5, 1), "centred");
    let tiny = ratatui::layout::Rect::new(0, 0, 30, 8);
    assert_eq!(
        super::render::overlay_card(tiny),
        tiny,
        "never past the frame"
    );
}

/// An extension's view and drawer as `notes` declares them, with an item of the
/// bar on `align`'s side that opens the drawer.
fn hosting_a_bar(align: uze_contract::BarAlign) -> WorkspaceModel {
    let mut item = surface("today", uze_contract::Slot::Bar);
    item.bar = Some(uze_contract::BarDecl {
        align,
        opens: Some("panel".to_owned()),
    });
    let mut panel = surface("panel", uze_contract::Slot::Drawer);
    panel.title = Some("Timesheet".to_owned());
    hosting(vec![compiled(
        "notes",
        vec![surface("board", uze_contract::Slot::View), panel, item],
    )])
}

fn bar_row(model: &mut WorkspaceModel) -> String {
    let at = layout(model).bar.expect("the bar stands");
    let rows = frame_rows_at(model, ROOMY);
    rows[usize::from(at.y + 1)].clone()
}

#[test]
fn a_plugins_doors_stand_in_the_bar_lowercase_and_never_in_the_tab_strip() {
    let mut panel = surface("panel", uze_contract::Slot::Drawer);
    panel.title = Some("Timesheet".to_owned());
    let mut model = hosting(vec![compiled(
        "notes",
        vec![surface("board", uze_contract::Slot::View), panel],
    )]);
    let strip = frame_rows_at(&mut model, ROOMY)[0].clone();
    assert!(
        !strip.contains("board") && !strip.contains("imesheet"),
        "{strip}"
    );
    assert!(strip.contains("spec"), "UZE's own stay: {strip}");
    let bar = bar_row(&mut model);
    assert!(bar.contains("board") && bar.contains("timesheet"), "{bar}");
    assert!(!bar.contains("Timesheet"), "drawn lowercase: {bar}");
}

#[test]
fn an_item_stands_on_its_side_and_a_click_opens_what_it_names() {
    let mut model = hosting_a_bar(uze_contract::BarAlign::Right);
    answers(&mut model, "notes", "6h12 today");
    let bar = bar_row(&mut model);
    assert!(
        !bar.contains("timesheet"),
        "the drawer the item opens has the item for its door: {bar}"
    );
    let item = bar
        .find("6h12 today")
        .unwrap_or_else(|| panic!("the item is drawn: {bar}"));
    assert!(
        item > bar.find("board").unwrap(),
        "right of the doors: {bar}"
    );
    assert!(
        bar[item..].trim_end().ends_with(&format!(
            "today  {} uze",
            crate::ui::theme::glyph(crate::ui::theme::Symbol::Manage)
        )),
        "against the modal's door, which holds the bar's right end: {bar}"
    );
    let drawer = slot_of(&model, "panel");
    let column = u16::try_from(bar[..item].chars().count()).unwrap();
    let row = layout(&model).bar.unwrap().y + 1;
    let home = uze_application::UzeHome::at(uze_testkit::temp::scratch("bar-item"));
    let mut driven = driven(model, &home);
    driven.area = ROOMY;
    driven.frame();
    assert_eq!(driven.attach.model.open_drawer(), None);
    driven.press(column + 1, row);
    assert_eq!(
        driven.attach.model.open_drawer(),
        Some(drawer),
        "the item opens the drawer it names"
    );
}

#[test]
fn an_item_that_opens_something_is_lifted_in_its_own_hue_under_the_pointer() {
    let mut model = hosting_a_bar(uze_contract::BarAlign::Left);
    answers(&mut model, "notes", "6h12 today");
    let row = layout(&model).bar.unwrap().y + 1;
    let column = u16::try_from(bar_row(&mut model).find("6h12").expect("drawn")).unwrap();
    let ink = |model: &mut WorkspaceModel| frame_buffer_at(model, ROOMY)[(column, row)].fg;
    let resting = ink(&mut model);
    assert_eq!(
        resting,
        crate::ui::theme::color(uze_theme::Token::TextSecondary),
        "held back at rest, like the bar's doors"
    );
    let item = model
        .remembered
        .declared
        .slots
        .iter()
        .find(|slot| slot.surface.id == "today")
        .expect("hosted");
    model.hovered = model.bar_target(item);
    assert!(model.hovered.is_some(), "the item opens the drawer");
    assert_eq!(
        ink(&mut model),
        crate::ui::theme::color(uze_theme::Token::TextBright),
        "the pointer shows it answers a click"
    );
}

#[test]
fn an_extension_not_enabled_here_has_no_door_in_the_bar() {
    let mut panel = surface("panel", uze_contract::Slot::Drawer);
    panel.title = Some("Timesheet".to_owned());
    let mut model = hosting(vec![compiled(
        "notes",
        vec![surface("board", uze_contract::Slot::View), panel],
    )]);
    for hosted in model.remembered.declared.extensions.values_mut() {
        hosted.per_project = true;
        hosted.record = Some(None);
    }
    assert!(model.bar_doors().is_empty(), "nothing it shows runs here");
    let bar = bar_row(&mut model);
    assert!(
        !bar.contains("board") && !bar.contains("timesheet"),
        "so the bar draws nothing of it: {bar}"
    );
}

#[test]
fn without_a_plugin_in_it_the_bar_holds_only_the_modals_door() {
    let mut model = hosting(vec![compiled(
        "notes",
        vec![surface("meter", uze_contract::Slot::Status)],
    )]);
    assert!(model.has_bar(), "the door to the modal always stands in it");
    assert!(layout(&model).bar.is_some());
    let with_one = hosting_a_bar(uze_contract::BarAlign::Left);
    assert_eq!(
        layout(&with_one).pane.height,
        layout(&model).pane.height,
        "an extension's item does not take a second row"
    );
    let bar = bar_row(&mut model);
    assert_eq!(
        bar.trim_matches(|c: char| c == ' ' || c == '│'),
        format!(
            "{} uze",
            crate::ui::theme::glyph(crate::ui::theme::Symbol::Manage)
        ),
        "nothing else is in it: {bar}"
    );
}

/// A plugin that puts nothing in the bar.
fn no_bar() -> WorkspaceModel {
    hosting(vec![compiled(
        "notes",
        vec![surface("meter", uze_contract::Slot::Status)],
    )])
}

/// An installed release puts its restart at the bar's right end, ahead of
/// every extension's item there, and stands the bar up for it when no extension
/// does.
#[test]
fn the_restart_stands_beside_the_modals_door_ahead_of_every_plugin_item() {
    let mut bare = no_bar();
    assert!(
        layout(&bare).bar.is_some(),
        "the door stands without a plugin"
    );
    bare.release = Some(crate::self_update::Notice {
        waiting: Some("9.0.1".to_owned()),
        arrived: None,
    });
    let bar = bar_row(&mut bare);
    let door = format!(
        "{} uze",
        crate::ui::theme::glyph(crate::ui::theme::Symbol::Manage)
    );
    assert!(bar.trim_end().ends_with(&door), "{bar}");
    assert!(
        bar.find("restart").expect("the restart stands") < bar.find(&door).unwrap(),
        "the restart is left of the door: {bar}"
    );

    let mut model = hosting_a_bar(uze_contract::BarAlign::Right);
    answers(&mut model, "notes", "6h12 today");
    model.release = Some(crate::self_update::Notice {
        waiting: Some("9.0.1".to_owned()),
        arrived: None,
    });
    let door = format!(
        "{} uze",
        crate::ui::theme::glyph(crate::ui::theme::Symbol::Manage)
    );
    let bar = bar_row(&mut model);
    let item = bar.find("6h12 today").expect("the item still stands");
    let restart = bar.find("restart").expect("the restart stands");
    assert!(restart > item, "the restart is ahead of the items: {bar}");
    assert!(bar.trim_end().ends_with(&door), "{bar}");
}

/// The restart answers a click as its action answers the index: both
/// leave the loop to restart, and the runtime is only detached from.
#[test]
fn clicking_the_restart_is_choosing_it_in_the_index() {
    use crate::ui::orchestrator::{Flow, WorkspaceExit};

    let installed = || {
        let mut model = no_bar();
        model.release = Some(crate::self_update::Notice {
            waiting: Some("9.0.1".to_owned()),
            arrived: None,
        });
        model
    };
    let home = uze_application::UzeHome::at(uze_testkit::temp::scratch("bar-restart"));

    let mut clicked = driven(installed(), &home);
    clicked.area = ROOMY;
    clicked.frame();
    let button = clicked
        .attach
        .model
        .hits
        .iter()
        .find_map(|(rect, hit)| (*hit == WorkspaceHit::RestartIntoRelease).then_some(*rect))
        .expect("the bar offers the restart");
    assert!(matches!(
        clicked.press_answering(button.x, button.y),
        Flow::Exit(WorkspaceExit::Restart)
    ));

    let mut chosen = driven(installed(), &home);
    chosen.press_key(key_event(uze_keys::Chord::parse("f1").unwrap()));
    let index = chosen.attach.model.action_index.as_ref().expect("open");
    let rows = super::action_index_rows(
        &index.scopes,
        &index.offered,
        "",
        &chosen.attach.model.disabled_extensions,
    );
    let at = rows
        .iter()
        .position(|(action, _)| *action == uze_keys::Action::RestartUze)
        .unwrap_or_else(|| panic!("offered: {:?}", index.offered));
    chosen.attach.model.action_index.as_mut().unwrap().selected = at;
    assert!(matches!(
        chosen.press_key_answering(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Enter,
            crossterm::event::KeyModifiers::NONE,
        )),
        Flow::Exit(WorkspaceExit::Restart)
    ));
}

/// With nothing installed to restart into, nothing offers it.
#[test]
fn without_an_installed_release_nothing_offers_a_restart() {
    let home = uze_application::UzeHome::at(uze_testkit::temp::scratch("bar-no-restart"));
    let mut client = driven(no_bar(), &home);
    client.press_key(key_event(uze_keys::Chord::parse("f1").unwrap()));
    let index = client.attach.model.action_index.as_ref().expect("open");
    assert!(!index.offered.contains(&uze_keys::Action::RestartUze));
}

/// The restart is text on the bar's own ground: green at rest, a stronger
/// green under the pointer, and never a fill of its own.
#[test]
fn the_restart_is_green_text_on_the_bars_ground() {
    let mut model = no_bar();
    model.release = Some(crate::self_update::Notice {
        waiting: Some("9.0.1".to_owned()),
        arrived: None,
    });
    let row = layout(&model).bar.unwrap().y + 1;
    let column = u16::try_from(
        bar_row(&mut model)
            .find("restart")
            .expect("the restart stands"),
    )
    .unwrap();
    let buffer = frame_buffer_at(&mut model, ROOMY);
    let cell = &buffer[(column, row)];
    assert_eq!(
        cell.fg,
        crate::ui::theme::color(uze_theme::Token::StateSuccess)
    );
    assert_eq!(
        cell.bg,
        buffer[(column - 4, row)].bg,
        "no fill of its own: the ground beside it"
    );

    model.hovered = Some(WorkspaceHit::RestartIntoRelease);
    assert_eq!(
        frame_buffer_at(&mut model, ROOMY)[(column, row)].fg,
        crate::ui::theme::lifted(uze_theme::Token::StateSuccess),
        "a stronger version of itself under the pointer"
    );
}

/// Two items on the bar are parted by one faint dot with a space on each
/// side, counted from what each draws: the room each asks for carries an
/// inset that used to double the air between them.
#[test]
fn items_on_the_bar_are_parted_by_a_dot() {
    let mut model = hosting_a_bar(uze_contract::BarAlign::Right);
    answers(&mut model, "notes", "6h12 today");
    drafted(&mut model, "src/naming.rs");
    let bar = bar_row(&mut model);
    assert!(bar.contains("1 draft · 6h12 today"), "{bar:?}");
}

#[test]
fn the_review_count_is_led_by_a_mark_only_in_a_nerd_font() {
    for (set, led) in [("nerd", true), ("unicode", false), ("ascii", false)] {
        let mut layers = vec![uze_theme::default_file()];
        layers.extend(uze_theme::glyph_set_file(set));
        let identity = uze_theme::Identity::from_file(set, uze_theme::default_file());
        let theme = uze_theme::resolve_stack(&identity, &layers)
            .expect("the bundled set resolves")
            .theme;
        uze_theme::with_active(theme, || {
            let mut model = hosting_a_bar(uze_contract::BarAlign::Right);
            drafted(&mut model, "src/naming.rs");
            let bar = bar_row(&mut model);
            let before = bar.split("1 draft").next().unwrap();
            let marked = before.ends_with("\u{f075} ");
            assert_eq!(marked, led, "{set}: {bar:?}");
            assert!(led || before.ends_with("  "), "{set}: {bar:?}");
        });
    }
}

/// The columns of the last frame's bar that answer `wanted`.
fn bar_hit(driven: &Driven<'_>, wanted: WorkspaceHit) -> Option<ratatui::layout::Rect> {
    let bar = super::compute_layout(
        driven.area,
        driven.attach.model.sidebar_width,
        driven.attach.model.reserved(),
    )
    .bar
    .expect("the bar stands");
    driven
        .attach
        .model
        .hits
        .iter()
        .find(|(rect, hit)| *hit == wanted && rect.y == bar.y + 1)
        .map(|(rect, _)| *rect)
}

/// An item that is not drawn is nobody's door: what it opens gets its own
/// back, on the side the doors stand, and the surface it opens says why.
#[test]
fn a_withheld_item_gives_its_door_back_and_the_door_says_why() {
    for align in [uze_contract::BarAlign::Left, uze_contract::BarAlign::Right] {
        let mut model = hosting_a_bar(align);
        withheld(&mut model, "notes");
        let bar = bar_row(&mut model);
        assert!(bar.contains("1 issue"), "{bar}");
        assert!(bar.contains("board"), "{bar}");
        assert!(bar.contains("timesheet"), "its drawer has a door: {bar}");
        assert!(bar.contains(" uze"), "{bar}");

        let drawer = slot_of(&model, "panel");
        let home = uze_application::UzeHome::at(uze_testkit::temp::scratch("bar-withheld"));
        let mut driven = driven(model, &home);
        driven.area = ROOMY;
        driven.frame();
        let door = bar_hit(&driven, WorkspaceHit::ToggleDrawer(drawer)).expect("a door");
        driven.press(door.x + 1, door.y);
        assert_eq!(driven.attach.model.open_drawer(), Some(drawer));
        let rows = frame_rows_at(&mut driven.attach.model, ROOMY);
        assert!(
            rows.iter().any(|row| row.contains("needs consent")),
            "{rows:#?}"
        );
    }
}

#[test]
fn an_item_with_nothing_to_draw_gives_its_door_back_until_it_draws() {
    let mut model = hosting_a_bar(uze_contract::BarAlign::Right);
    answers(&mut model, "notes", "");
    let bar = bar_row(&mut model);
    assert!(bar.contains("timesheet"), "{bar}");
    answers(&mut model, "notes", "6h12 today");
    let bar = bar_row(&mut model);
    assert!(
        bar.contains("6h12 today") && !bar.contains("timesheet"),
        "{bar}"
    );
}

/// `count` extensions, each with a view, a drawer and an item that opens
/// the drawer.
fn hosting_many(count: usize) -> WorkspaceModel {
    hosting(
        (0..count)
            .map(|at| {
                let mut item = surface("today", uze_contract::Slot::Bar);
                item.bar = Some(uze_contract::BarDecl {
                    align: match at % 2 {
                        0 => uze_contract::BarAlign::Left,
                        _ => uze_contract::BarAlign::Right,
                    },
                    opens: Some("panel".to_owned()),
                });
                let mut panel = surface("panel", uze_contract::Slot::Drawer);
                panel.title = Some(format!("Drawer number {at}"));
                compiled(
                    &format!("notes-{at}"),
                    vec![surface("board", uze_contract::Slot::View), panel, item],
                )
            })
            .collect(),
    )
}

/// The bar's row on a terminal `width` columns wide.
struct BarAt {
    /// What it draws, and the columns it has for it.
    row: String,
    room: u16,
    /// What answers in it that is the bar's own to place, from the left.
    answers: Vec<(ratatui::layout::Rect, WorkspaceHit)>,
    /// Everything that answers in it, in the order it is asked.
    targets: Vec<(ratatui::layout::Rect, WorkspaceHit)>,
    /// What each of its columns shows, and which column is the first.
    shown: Vec<String>,
    from: u16,
    /// Whether anything on the frame moves with the clock.
    moves: bool,
}

impl BarAt {
    /// What it shows outside `own`.
    fn beside(&self, own: ratatui::layout::Rect) -> Vec<(u16, &str)> {
        (self.from..)
            .zip(&self.shown)
            .filter(|(x, _)| !(own.x..own.right()).contains(x))
            .map(|(x, symbol)| (x, symbol.as_str()))
            .collect()
    }

    /// The door, item or notice standing over `x`.
    fn over(&self, x: u16) -> ratatui::layout::Rect {
        self.answers
            .iter()
            .map(|(rect, _)| *rect)
            .find(|rect| (rect.x..rect.right()).contains(&x))
            .expect("something stands there")
    }

    /// The surfaces with a way in, an item or a door.
    fn reached(&self) -> BTreeSet<u32> {
        self.answers
            .iter()
            .filter_map(|(_, hit)| match hit {
                WorkspaceHit::OpenDeclared(slot) | WorkspaceHit::ToggleDrawer(slot) => Some(*slot),
                _ => None,
            })
            .collect()
    }

    fn answers(&self, wanted: WorkspaceHit) -> bool {
        self.answers.iter().any(|(_, hit)| *hit == wanted)
    }
}

fn bar_at(model: &mut WorkspaceModel, width: u16) -> BarAt {
    let area = ratatui::layout::Rect::new(0, 0, width, 12);
    let bar = super::compute_layout(area, model.sidebar_width, model.reserved())
        .bar
        .expect("the bar stands");
    let (buffer, hits, moves) = frame_and_hits_at(model, area);
    let targets: Vec<_> = hits
        .into_iter()
        .filter(|(rect, _)| rect.y == bar.y + 1)
        .collect();
    let mut answers: Vec<_> = targets
        .iter()
        .filter(|(_, hit)| {
            matches!(
                hit,
                WorkspaceHit::OpenManage
                    | WorkspaceHit::ReviewAttention
                    | WorkspaceHit::RestartIntoRelease
                    | WorkspaceHit::OpenDeclared(_)
                    | WorkspaceHit::ToggleDrawer(_)
            )
        })
        .copied()
        .collect();
    answers.sort_by_key(|(rect, _)| rect.x);
    let shown: Vec<String> = (bar.x..bar.right())
        .map(|x| buffer[(x, bar.y + 1)].symbol().to_owned())
        .collect();
    let at = BarAt {
        row: shown.concat(),
        room: bar.width - 1,
        answers,
        targets,
        shown,
        from: bar.x,
        moves,
    };
    let said = format!("{width} wide: {:?} {:?}", at.row, at.answers);
    assert!(at.answers.iter().all(|(rect, _)| rect.x >= bar.x), "{said}");
    assert!(
        at.answers
            .iter()
            .all(|(rect, _)| rect.right() < bar.right() && rect.width > 0),
        "{said}"
    );
    for pair in at.answers.windows(2) {
        assert!(pair[0].0.right() <= pair[1].0.x, "{said}");
    }
    at
}

fn release_waiting(model: &mut WorkspaceModel) {
    model.release = Some(crate::self_update::Notice {
        waiting: Some("9.0.1".to_owned()),
        arrived: None,
    });
}

fn cells(said: &str) -> u16 {
    u16::try_from(ratatui::text::Span::raw(said).width()).unwrap()
}

/// Whatever extensions put in the bar and however narrow the terminal,
/// UZE's own parts are drawn wherever the row holds them, the button ahead
/// of the warning and the warning ahead of the restart, each whole and
/// answering, and nothing of an extension's stands over them, over the sidebar
/// or over one another.
#[test]
fn the_bars_own_parts_stand_wherever_the_row_holds_them_whatever_extensions_do() {
    let glyph = crate::ui::theme::glyph;
    let door = format!(" {} uze", glyph(crate::ui::theme::Symbol::Manage));
    let mark = glyph(crate::ui::theme::Symbol::MarkAttention);
    let up = glyph(crate::ui::theme::Symbol::ArrowUp);
    // The first form that fits in `room`.
    let fitting = |forms: [String; 2], room: u16| {
        forms
            .into_iter()
            .find(|form| cells(form) <= room)
            .unwrap_or_default()
    };
    for (count, held) in [(1, 0), (1, 1), (6, 1), (6, 6), (12, 0), (12, 12)] {
        for (focus, release) in [(false, false), (true, false), (true, true)] {
            let mut model = hosting_many(count);
            model.focus = focus;
            if release {
                release_waiting(&mut model);
            }
            for at in 0..count {
                let id = format!("notes-{at}");
                match at < held {
                    true => withheld(&mut model, &id),
                    false => answers(&mut model, &id, "6h12 today, and more to say"),
                }
            }
            for width in 10..=160 {
                let bar = bar_at(&mut model, width);
                let said = format!("{count} hosted, {held} held, {width} wide: {:?}", bar.row);
                let whole = cells(&door) + 1;
                if bar.room < whole {
                    continue;
                }
                assert!(bar.row.trim_end().ends_with(&door), "{said}");
                assert!(bar.answers(WorkspaceHit::OpenManage), "{said}");
                let mut room = bar.room - whole;
                room = room.saturating_sub(1);
                let noun = if held == 1 { "issue" } else { "issues" };
                let warning = match held {
                    0 => String::new(),
                    _ => fitting(
                        [format!("{mark} {held} {noun}"), format!("{mark} {held}")],
                        room,
                    ),
                };
                assert!(bar.row.contains(&warning), "{warning:?} at {said}");
                assert_eq!(
                    bar.answers(WorkspaceHit::ReviewAttention),
                    !warning.is_empty(),
                    "{said}"
                );
                if !warning.is_empty() {
                    room = room.saturating_sub(cells(&warning) + 1);
                }
                let restart = match release {
                    true => fitting(
                        [format!("{up} v9.0.1 · restart"), format!("{up} restart")],
                        room,
                    ),
                    false => String::new(),
                };
                assert!(bar.row.contains(&restart), "{restart:?} at {said}");
                assert_eq!(
                    bar.answers(WorkspaceHit::RestartIntoRelease),
                    !restart.is_empty(),
                    "{said}"
                );
            }
        }
    }
}

/// The restart drops its version where only the word fits, and is left out
/// rather than cut where even that does not.
#[test]
fn the_restart_says_less_before_it_is_left_out() {
    let mut model = no_bar();
    model.focus = true;
    release_waiting(&mut model);
    let up = crate::ui::theme::glyph(crate::ui::theme::Symbol::ArrowUp);
    let long = format!("{up} v9.0.1 · restart");
    let short = format!("{up} restart");
    let beside_the_door = |label: &str| cells(label) + 1 + 7;
    let mut row_of = |room: u16| {
        let bar = bar_at(&mut model, room + 1);
        assert_eq!(bar.room, room);
        (bar.answers(WorkspaceHit::RestartIntoRelease), bar.row)
    };
    let (answers, row) = row_of(beside_the_door(&long));
    assert!(answers && row.contains(&long), "{row}");
    for room in beside_the_door(&short)..beside_the_door(&long) {
        let (answers, row) = row_of(room);
        assert!(answers && row.contains(&short), "{room}: {row}");
        assert!(!row.contains("9.0.1"), "{room}: {row}");
    }
    let (answers, row) = row_of(beside_the_door(&short) - 1);
    assert!(!answers && !row.contains("resta"), "{row}");
}

/// Every surface of a plugin keeps a way in, its item or its door, for as
/// long as the row holds one: a column less costs at most the last of them,
/// whatever the items draw.
#[test]
fn a_column_less_costs_at_most_one_surface_its_way_in() {
    let many = |said: &'static str| {
        move |model: &mut WorkspaceModel, id: &str, _: usize| answers(model, id, said)
    };
    type Say = Box<dyn Fn(&mut WorkspaceModel, &str, usize)>;
    // The columns the narrowest way in of an item's drawer takes, where
    // every item is alike.
    let worlds: Vec<(&str, usize, Option<u16>, Say)> = vec![
        ("one figure", 6, Some(1 + 3), Box::new(many("3"))),
        ("a short line", 4, Some(4 + 2), Box::new(many("6h12 today"))),
        (
            "a long line",
            3,
            Some(4 + 2),
            Box::new(many("6h12 today, and more to say")),
        ),
        (
            "grounds among lines",
            4,
            None,
            Box::new(|model, id, at| match at % 2 {
                0 => draws(model, id, "ground"),
                _ => answers(model, id, "6h12 today"),
            }),
        ),
        (
            "every width",
            6,
            None,
            Box::new(|model, id, at| match at % 3 {
                0 => answers(model, id, "3"),
                1 => draws(model, id, "running"),
                _ => answers(model, id, "6h12 today, and more to say"),
            }),
        ),
    ];
    for (world, count, narrowest, say) in worlds {
        let mut model = hosting_many(count);
        model.focus = true;
        for at in 0..count {
            say(&mut model, &format!("notes-{at}"), at);
        }
        let surfaces = 2 * count;
        let mut wider = bar_at(&mut model, 300);
        assert_eq!(wider.reached().len(), surfaces, "{world}: {}", wider.row);
        for width in (10..300).rev() {
            let bar = bar_at(&mut model, width);
            let said = format!("{world}, {width} wide: {:?} after {:?}", bar.row, wider.row);
            let (now, before) = (bar.reached(), wider.reached());
            assert!(now.is_subset(&before), "narrowing gives none back: {said}");
            assert!(now.len() + 1 >= before.len(), "one at a time: {said}");
            if let Some(narrowest) = narrowest {
                let room = bar.room.saturating_sub(7 + 1);
                let held = (0..surfaces)
                    .scan(0, |taken, at| {
                        *taken += if at < count { 4 + 2 } else { narrowest };
                        Some(*taken)
                    })
                    .take_while(|taken| *taken <= room)
                    .count();
                assert_eq!(now.len(), held, "as many as the row could hold: {said}");
            }
            wider = bar;
        }
    }
}

/// An item with no room gives its place to its door and costs no other
/// item its own.
#[test]
fn an_item_with_no_room_leaves_the_others_theirs() {
    let mut model = hosting_many(4);
    model.focus = true;
    for at in 0..4 {
        answers(&mut model, &format!("notes-{at}"), "6h12 today");
    }
    let items = |bar: &BarAt| bar.row.matches("6h12 today").count();
    let last_whole = (10..300)
        .rev()
        .take_while(|width| items(&bar_at(&mut model, *width)) == 4)
        .last()
        .expect("all stand on a wide one");
    let bar = bar_at(&mut model, last_whole - 1);
    assert_eq!(items(&bar), 3, "{}", bar.row);
    assert_eq!(bar.reached().len(), 8, "{}", bar.row);
}

/// Neighbours keep three columns between them, counted from the columns
/// each keeps, never from the inset it is drawn inside.
#[test]
fn items_stand_three_columns_apart() {
    let mut model = hosting_many(6);
    for at in 0..6 {
        draws(&mut model, &format!("notes-{at}"), "running");
    }
    let bar = bar_at(&mut model, 200);
    let drawers: Vec<_> = bar
        .answers
        .iter()
        .filter(|(_, hit)| matches!(hit, WorkspaceHit::ToggleDrawer(_)))
        .map(|(rect, _)| *rect)
        .collect();
    assert_eq!(drawers.len(), 6, "{}", bar.row);
    for side in drawers.chunks(3) {
        for pair in side.windows(2) {
            assert_eq!(pair[1].x - pair[0].right(), 3, "{}: {drawers:?}", bar.row);
        }
    }
}

/// Rests the pointer on each target of the bar at every width of `widths`
/// and asserts nothing but what is under it changes, however long it rests.
fn assert_the_pointer_moves_nothing(model: &mut WorkspaceModel, widths: std::ops::Range<u16>) {
    for width in widths {
        model.hovered = None;
        let rest = bar_at(model, width);
        for (rect, hit) in &rest.targets {
            model.hovered = Some(*hit);
            model.hovered_since = 0;
            for beats in [0, 1, 40, 73, 120] {
                model.tick = beats;
                let bar = bar_at(model, width);
                let said = format!(
                    "{hit:?} under the pointer for {beats} beats, {width} wide: {:?} was {:?}",
                    bar.row, rest.row
                );
                assert_eq!(bar.targets, rest.targets, "{said}");
                let own = rest.over(rect.x);
                assert_eq!(bar.beside(own), rest.beside(own), "{said}");
            }
        }
    }
}

const LONG: &str = "6h12 today, and a good deal more to say about it";

#[test]
fn the_pointer_never_moves_what_stands_on_the_bar() {
    let mut lines = hosting_many(4);
    lines.focus = true;
    for at in 0..4 {
        answers(&mut lines, &format!("notes-{at}"), LONG);
    }
    assert_the_pointer_moves_nothing(&mut lines, 86..108);

    let mut rows = hosting_many(2);
    rows.focus = true;
    for at in 0..2 {
        draws(&mut rows, &format!("notes-{at}"), "row");
    }
    assert_the_pointer_moves_nothing(&mut rows, 30..60);

    let mut mixed = hosting_many(4);
    mixed.focus = true;
    for (at, shape) in ["row", "running", "button"].iter().enumerate() {
        draws(&mut mixed, &format!("notes-{at}"), shape);
    }
    answers(&mut mixed, "notes-3", LONG);
    crate::ui::extension_view::tree::stopped_at(9_000, || {
        assert_the_pointer_moves_nothing(&mut mixed, 40..110);
    });
}

/// A line resting under the pointer slides inside its own columns, so the
/// sweep above has something to hold still.
#[test]
fn a_long_item_slides_inside_its_own_columns() {
    let mut model = hosting_a_bar(uze_contract::BarAlign::Right);
    answers(&mut model, "notes", LONG);
    let rest = bar_at(&mut model, 140);
    assert!(!rest.moves, "{}", rest.row);
    let read = rest
        .targets
        .iter()
        .map(|(_, hit)| *hit)
        .find(|hit| matches!(hit, WorkspaceHit::Extension(_)))
        .expect("a cut line answers the pointer");
    model.hovered = Some(read);
    model.hovered_since = 0;
    model.tick = 73;
    let slid = bar_at(&mut model, 140);
    assert_ne!(slid.row, rest.row);
    assert!(slid.moves, "the next frame is asked for: {}", slid.row);
}

/// A running time keeps its columns as it grows a digit.
#[test]
fn a_time_growing_moves_nothing_on_the_bar() {
    use crate::ui::extension_view::tree::stopped_at;
    const SECOND: u64 = 1_000;
    let mut model = hosting_many(4);
    model.focus = true;
    for at in 0..4 {
        draws(&mut model, &format!("notes-{at}"), "running");
    }
    for width in 20..=110 {
        let first = stopped_at(9 * SECOND, || bar_at(&mut model, width));
        for seconds in [10, 59, 60, 599, 600, 3_599, 3_600, 35_999, 36_000, 90_000] {
            let bar = stopped_at(seconds * SECOND, || bar_at(&mut model, width));
            let said = format!(
                "{seconds}s, {width} wide: {:?} was {:?}",
                bar.row, first.row
            );
            assert_eq!(bar.targets, first.targets, "{said}");
        }
    }
    let bar = stopped_at(9 * SECOND, || bar_at(&mut model, 110));
    assert!(bar.moves, "the next second is asked for: {}", bar.row);
}

/// What an item draws for itself answers where it is drawn, ahead of what
/// the rest of it opens.
#[test]
fn a_button_in_an_item_answers_on_its_own_cells() {
    for align in [uze_contract::BarAlign::Left, uze_contract::BarAlign::Right] {
        let mut model = hosting_a_bar(align);
        draws(&mut model, "notes", "button");
        let bar = bar_at(&mut model, 120);
        let (at, press) = bar
            .targets
            .iter()
            .position(|(_, hit)| {
                matches!(
                    hit,
                    WorkspaceHit::Extension(ExtensionHit {
                        hit: ViewHit::Node {
                            node: COPY,
                            act: NodeAct::Press
                        },
                        ..
                    })
                )
            })
            .map(|at| (at, bar.targets[at].0))
            .unwrap_or_else(|| panic!("{:?} in {}", bar.targets, bar.row));
        let word = bar
            .shown
            .windows(4)
            .position(|symbols| symbols.concat() == "copy")
            .unwrap() as u16
            + bar.from;
        assert!(
            press.x < word && press.right() > word + 4 && press.width == 4 + 2 * (word - press.x),
            "around its word, at {word}: {press:?} in {}",
            bar.row
        );
        let opens = bar
            .targets
            .iter()
            .position(|(rect, hit)| {
                matches!(hit, WorkspaceHit::ToggleDrawer(_)) && rect.x < press.x
            })
            .expect("the item opens its drawer");
        assert!(at < opens, "the button is asked first");
    }
}

/// An item ending in a wide letter keeps both its cells, and one taller
/// than the bar shows its first line alone.
#[test]
fn an_item_is_drawn_whole_within_its_own_columns() {
    let mut model = hosting_a_bar(uze_contract::BarAlign::Right);
    let drawer = slot_of(&model, "panel");
    let own = |bar: &BarAt| {
        bar.answers
            .iter()
            .find(|(_, hit)| *hit == WorkspaceHit::ToggleDrawer(drawer))
            .map(|(rect, _)| *rect)
            .expect("the item stands")
    };
    answers(&mut model, "notes", "in 日");
    let bar = bar_at(&mut model, 120);
    let rect = own(&bar);
    assert_eq!(rect.width, 5, "{}", bar.row);
    assert_eq!(bar.shown[usize::from(rect.right() - 2 - bar.from)], "日");

    draws(&mut model, "notes", "two lines");
    let bar = bar_at(&mut model, 120);
    let rect = own(&bar);
    assert_eq!(rect.width, 5, "{}", bar.row);
    assert_eq!(bar.shown[usize::from(rect.right() - bar.from)], " ");
    assert!(
        bar.row.contains("above") && !bar.row.contains("below"),
        "{}",
        bar.row
    );
    assert!(
        !bar.targets.iter().any(|(_, hit)| matches!(
            hit,
            WorkspaceHit::Extension(ExtensionHit {
                hit: ViewHit::DragContentScrollbar,
                ..
            })
        )),
        "the bar has no place for a scrollbar"
    );
}

/// An item that opens nothing is nobody's way in: it takes room no surface
/// needs, and none while one is left out.
#[test]
fn an_item_that_opens_nothing_costs_no_surface_its_way_in() {
    let world = |plain: Option<&str>| {
        let mut hosted = vec![compiled(
            "views",
            (0..4)
                .map(|at| surface(&format!("board-{at}"), uze_contract::Slot::View))
                .collect(),
        )];
        if plain.is_some() {
            hosted.push(compiled(
                "plain",
                vec![surface("figure", uze_contract::Slot::Bar)],
            ));
        }
        let mut model = hosting(hosted);
        model.focus = true;
        if let Some(said) = plain {
            answers(&mut model, "plain", said);
        }
        model
    };
    let mut without = world(None);
    for said in ["#", "#12 of a longer line"] {
        let mut with = world(Some(said));
        let mut stood = false;
        for width in 10..=120 {
            let bar = bar_at(&mut with, width);
            let alone = bar_at(&mut without, width).reached().len();
            assert_eq!(bar.reached().len(), alone, "{width} wide: {}", bar.row);
            let stands = bar.row.contains('#');
            assert!(
                !stands || alone == 4,
                "not while a surface is left out, {width} wide: {}",
                bar.row
            );
            stood |= stands;
        }
        assert!(stood, "drawn where there is room");
    }

    // Kept ahead of a surface's own item, it still gives way to it.
    let beside = |plain: bool| {
        let mut opening = surface("today", uze_contract::Slot::Bar);
        opening.bar = Some(uze_contract::BarDecl {
            align: uze_contract::BarAlign::Left,
            opens: Some("panel".to_owned()),
        });
        let mut hosted = vec![compiled(
            "notes",
            vec![surface("panel", uze_contract::Slot::Drawer), opening],
        )];
        if plain {
            let mut figure = surface("figure", uze_contract::Slot::Bar);
            figure.bar = Some(uze_contract::BarDecl {
                align: uze_contract::BarAlign::Right,
                opens: None,
            });
            hosted.push(compiled("plain", vec![figure]));
        }
        let mut model = hosting(hosted);
        model.focus = true;
        answers(&mut model, "notes", "6h12");
        if plain {
            answers(&mut model, "plain", "#12 of a longer line");
        }
        model
    };
    let (mut with, mut without) = (beside(true), beside(false));
    for width in 10..=80 {
        let bar = bar_at(&mut with, width);
        let alone = bar_at(&mut without, width);
        assert_eq!(bar.reached(), alone.reached(), "{width} wide: {}", bar.row);
    }
}

/// An item that draws no cell is no way in, whatever its tree is made of.
#[test]
fn an_item_that_draws_no_cell_gives_its_door_back() {
    let mut model = hosting_a_bar(uze_contract::BarAlign::Right);
    for shape in ["unstarted", "bare list"] {
        draws(&mut model, "notes", shape);
        let bar = bar_at(&mut model, 120);
        assert!(bar.row.contains(" timesheet "), "{shape}: {}", bar.row);
        assert_eq!(bar.reached().len(), 2, "{shape}: {}", bar.row);
    }
    draws(&mut model, "notes", "ground");
    let bar = bar_at(&mut model, 120);
    assert!(
        !bar.row.contains("timesheet"),
        "a ground shows: {}",
        bar.row
    );
    assert_eq!(bar.reached().len(), 2, "{}", bar.row);
}

/// A door is measured and cut as the line lays it out: symbols a variation
/// selector widens take the cells they are drawn in.
#[test]
fn a_door_named_in_wide_symbols_stays_off_the_bars_own_button() {
    let mut panel = surface("panel", uze_contract::Slot::Drawer);
    let ellipsis = crate::ui::theme::glyph(crate::ui::theme::Symbol::Ellipsis);
    // What each is laid out in, over the sixteen columns a name may take or
    // under them.
    for (title, columns) in [
        ("⚙️❤️✉️☂️ tools here", 19),
        ("سلام سلام", 9),
        ("ﾊﾟﾈﾙﾎﾞｰﾄﾞ", 9 + 3),
    ] {
        panel.title = Some(title.to_owned());
        let mut model = hosting(vec![compiled("notes", vec![panel.clone()])]);
        model.focus = true;
        for width in 10..=60 {
            let bar = bar_at(&mut model, width);
            assert!(bar.row.contains(" uze"), "{width}: {:?}", bar.row);
            let Some((door, _)) = bar
                .answers
                .iter()
                .find(|(_, hit)| matches!(hit, WorkspaceHit::ToggleDrawer(_)))
            else {
                continue;
            };
            let cut = door.width < columns + 2;
            assert_eq!(
                bar.row.contains(&ellipsis),
                cut,
                "a name not drawn whole says so, {width}: {door:?} {:?}",
                bar.row
            );
        }
        assert_eq!(bar_at(&mut model, 60).reached().len(), 1);
    }
}

/// What does not fit goes in one order: an item gives way to its door,
/// then the last door is cut, then left out.
#[test]
fn a_narrowing_bar_drops_the_items_before_it_cuts_the_doors() {
    let mut model = hosting_a_bar(uze_contract::BarAlign::Left);
    model.focus = true;
    answers(&mut model, "notes", "6h12 of today's work");
    let mut row_at = |width: u16| {
        let area = ratatui::layout::Rect::new(0, 0, width, 24);
        frame_rows_at(&mut model, area)[23].clone()
    };
    let roomy = row_at(80);
    assert!(
        roomy.contains("6h12 of today's work") && !roomy.contains("timesheet"),
        "{roomy}"
    );
    let narrow = row_at(30);
    assert!(
        narrow.contains("board") && narrow.contains("timesheet") && !narrow.contains("6h12"),
        "{narrow}"
    );
    let ellipsis = crate::ui::theme::glyph(crate::ui::theme::Symbol::Ellipsis);
    let cut = row_at(24);
    assert!(
        cut.contains("board") && cut.contains(&format!("times{ellipsis}")),
        "{cut}"
    );
    let dropped = row_at(18);
    assert!(
        dropped.contains("board") && !dropped.contains("ti"),
        "{dropped}"
    );
}

/// A drawer's head is its title and nothing else: what the plugin draws
/// starts on the next row, beside the pane, along its foot, or in a card
/// cut to what it holds.
#[test]
fn a_drawers_content_starts_right_under_its_title() {
    use uze_contract::{DrawerDecl, DrawerSide};
    let right = DrawerDecl::default();
    let bottom = DrawerDecl {
        side: DrawerSide::Bottom,
        ..right
    };
    let card = DrawerDecl {
        float: true,
        fit: true,
        ..right
    };
    for (place, width) in [(right, 160), (right, 124), (bottom, 48), (card, 124)] {
        let mut panel = surface("panel", uze_contract::Slot::Drawer);
        panel.title = Some("Timesheet".to_owned());
        panel.drawer = Some(place);
        let mut model = hosting(vec![compiled("notes", vec![panel])]);
        answers(&mut model, "notes", "6h12 today");
        let drawer = slot_of(&model, "panel");
        let area = ratatui::layout::Rect::new(0, 0, width, 40);
        let room =
            super::compute_layout(area, model.sidebar_width, super::Reserved::default()).pane;
        model.toggle_drawer(drawer, room);
        assert_eq!(model.open_drawer(), Some(drawer), "{place:?}");
        let rows = frame_rows_at(&mut model, area);
        let title = rows
            .iter()
            .position(|row| row.contains("Timesheet"))
            .unwrap_or_else(|| panic!("titled: {rows:#?}"));
        assert!(
            rows[title + 1].contains("6h12 today"),
            "{place:?} at {width}: {rows:#?}"
        );
        if place.fit {
            assert!(
                rows[title + 3].contains('┘') || rows[title + 3].contains('╯'),
                "cut to its line, with one row of air under it: {rows:#?}"
            );
        }
    }
}
