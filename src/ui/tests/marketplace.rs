//! The Marketplace screen: its menu, what narrows its cards, and a marketplace's own drawer.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use uze_application::application::MarketplaceSummary;

use crate::ui::hit::Hit;
use crate::ui::marketplace::{Kind, MenuRow, Pane, Shown};
use crate::ui::model::{Confirmation, Focus, Overlay, Route, Status, TuiModel};
use crate::ui::theme::{self, Token};
use crate::ui::worker::Intent;
use uze_keys::Action;

use super::support::*;

fn screen_at(model: &TuiModel, width: u16) -> String {
    buffer_rows(&drawn_at(model, width, 40).0).join("\n")
}

fn target(hits: &[(Rect, Hit)], wanted: &Hit) -> Rect {
    hits.iter()
        .find(|(_, hit)| hit == wanted)
        .map(|(rect, _)| *rect)
        .unwrap_or_else(|| panic!("{wanted:?} is a target: {hits:?}"))
}

fn click(model: &mut TuiModel, width: u16, wanted: &Hit) -> Intent {
    let (_, hits) = drawn_at(model, width, 40);
    let rect = target(&hits, wanted);
    model.hits = hits;
    model.click(rect.x, rect.y)
}

fn from(market: &str) -> MenuRow {
    MenuRow::From(Some(market.to_owned()))
}

fn listed(model: &TuiModel) -> Vec<&str> {
    model
        .listed()
        .iter()
        .map(|entry| match entry {
            crate::ui::marketplace::Entry::Plugin(plugin) => plugin.name.as_str(),
            crate::ui::marketplace::Entry::Extension(extension) => extension.name(),
        })
        .collect()
}

/// The menu counts each kind and, under `from`, what each marketplace has
/// of the kind in front; the cards of every marketplace stand under its
/// heading, which also chooses it.
#[test]
fn the_menu_counts_what_each_choice_lists() {
    let mut model = two_market_model();
    let screen = screen_at(&model, 200);
    for row in ["plugins", "extensions", "from", "all", "ai"] {
        assert!(screen.contains(row), "{row}: {screen}");
    }
    let (terminal, hits) = drawn_at(&model, 200, 40);
    let rows = buffer_rows(&terminal);
    let menu_row = |row: MenuRow| {
        let rect = target(&hits, &Hit::MarketMenu(row));
        rows[usize::from(rect.y)]
            .chars()
            .skip(rect.x.into())
            .take(rect.width.into())
            .collect::<String>()
    };
    let ends = |row: MenuRow, count: &str| menu_row(row).trim_end().ends_with(count);
    assert!(ends(MenuRow::Kind(Kind::Plugins), " 3"));
    assert!(ends(MenuRow::From(None), " 3"));
    assert!(ends(from("ai"), " 2"));

    click(&mut model, 200, &Hit::MarketMenu(from("ai")));
    assert_eq!(listed(&model), ["git", "env"]);
    click(
        &mut model,
        200,
        &Hit::MarketMenu(MenuRow::Kind(Kind::Extensions)),
    );
    assert!(listed(&model).is_empty(), "the marketplace stays chosen");
    click(&mut model, 200, &Hit::MarketMenu(MenuRow::From(None)));
    assert!(!listed(&model).is_empty());
}

/// Walking the menu changes nothing until Enter: a kind passed over on the
/// way to a marketplace stays unchosen.
#[test]
fn the_menu_is_walked_without_choosing_until_enter() {
    let mut model = two_market_model();
    model.act(Action::FocusSidebar);
    assert_eq!(model.market().pane, Pane::Menu);
    for _ in 0..9 {
        model.act(Action::SelectNext);
    }
    assert_eq!(model.market().cursor, from("ai"), "the last row");
    assert_eq!(model.market().kind, Kind::Plugins);
    assert_eq!(listed(&model).len(), 3);
    model.act(Action::Activate);
    assert_eq!(listed(&model), ["git", "env"]);
    model.act(Action::FocusContent);
    assert_eq!(model.market().pane, Pane::Cards);
    model.act(Action::FocusSidebar);
    model.act(Action::FocusSidebar);
    assert_eq!(model.focus, Focus::Sidebar, "and out to the screens' tabs");
}

/// The choice over the cards narrows them by where they stand, by click and
/// by key alike.
#[test]
fn the_cards_narrow_to_the_installed_and_to_the_updates() {
    let mut model = two_market_model();
    model.remembered.marketplace_plugins[1] = outdated("ai", "git");
    let mut keyed = two_market_model();
    keyed.remembered.marketplace_plugins[1] = outdated("ai", "git");

    click(&mut model, 200, &Hit::MarketShown(Shown::Installed));
    assert_eq!(listed(&model), ["uze", "git"]);
    click(&mut model, 200, &Hit::MarketShown(Shown::Updates));
    assert_eq!(listed(&model), ["git"]);

    keyed.act(Action::FocusNext);
    keyed.act(Action::FocusContent);
    assert_eq!(listed(&keyed), ["uze", "git"]);
    keyed.act(Action::FocusContent);
    assert_eq!(listed(&keyed), ["git"]);
    keyed.act(Action::FocusContent);
    assert_eq!(listed(&keyed).len(), 3, "around to all");
}

/// With nothing to update the cards' room says so, rather than standing
/// empty.
#[test]
fn nothing_to_update_says_everything_is_up_to_date() {
    let mut model = two_market_model();
    model.show(Shown::Updates);
    let screen = screen_at(&model, 200);
    assert!(screen.contains("Everything is up to date"), "{screen}");
    model.show(Shown::All);
    model.remembered.market.list.filter = "no such thing".to_owned();
    let screen = screen_at(&model, 200);
    assert!(screen.contains("NOTHING MATCHES"), "{screen}");
}

/// Beside the cards while there is room, the menu lies over them on a
/// narrower terminal, and the drawer stays: every choice still answers.
#[test]
fn a_narrow_terminal_lays_the_menu_over_the_cards() {
    let mut model = two_market_model();
    let places = |width| {
        let (_, hits) = drawn_at(&model, width, 40);
        let menu = target(&hits, &Hit::MarketMenu(MenuRow::Kind(Kind::Extensions)));
        let market = target(&hits, &Hit::MarketMenu(from("ai")));
        let card = target(&hits, &Hit::MarketCard(0));
        assert!(
            hits.iter().any(|(_, hit)| *hit == Hit::DrawerBody),
            "{width}"
        );
        (menu, market, card)
    };
    let (menu, market, card) = places(200);
    assert!(menu.right() < card.x && market.right() < card.x);
    let (menu, market, card) = places(100);
    assert!(menu.y < market.y && market.y < card.y, "over the cards");
    assert!(menu.x > card.x, "the kinds share a row");
    click(&mut model, 100, &Hit::MarketMenu(from("ai")));
    assert_eq!(listed(&model), ["git", "env"]);
}

/// A marketplace chosen in the menu is what the drawer describes, with its
/// source and what can be done to it; once the keys are on a card, the
/// drawer is the card's.
#[test]
fn a_chosen_marketplace_is_fetched_and_removed_from_the_drawer() {
    let mut model = two_market_model();
    click(&mut model, 200, &Hit::MarketMenu(from("ai")));
    let screen = screen_at(&model, 200);
    assert!(screen.contains("https://example.com/ai"), "{screen}");
    assert!(screen.contains("2, 1 installed"), "{screen}");
    assert_eq!(
        click(
            &mut model,
            200,
            &Hit::OfferedAction(Action::FetchMarketplace)
        ),
        Intent::FetchMarketplace("ai".to_owned())
    );
    click(
        &mut model,
        200,
        &Hit::OfferedAction(Action::RemoveMarketplace),
    );
    assert!(matches!(
        &model.overlay,
        Overlay::Confirm { kind: Confirmation::RemoveMarketplace(name), .. } if name == "ai"
    ));
    assert_eq!(
        model.act(Action::Activate),
        Intent::RemoveMarketplace("ai".to_owned())
    );
    model.act(Action::FocusContent);
    assert!(
        screen_at(&model, 200).contains("plugin · ai"),
        "the card's own drawer"
    );
}

/// The one that ships inside uze is neither fetched nor removed, and the
/// action says why.
#[test]
fn the_built_in_marketplace_is_neither_fetched_nor_removed() {
    let mut model = two_market_model();
    model.choose_menu_row(from("uze"));
    for action in [Action::FetchMarketplace, Action::RemoveMarketplace] {
        assert_eq!(model.act(action), Intent::None);
        assert_eq!(model.overlay, Overlay::None);
        assert!(
            matches!(&model.status, Status::Success(why) if why.contains("ships inside uze")),
            "{:?}",
            model.status
        );
    }
}

/// One registered from a directory here is read where it is: nothing says
/// whether it moved, so the drawer does not claim what came from it is
/// current.
#[test]
fn a_marketplace_read_in_place_is_never_called_up_to_date() {
    let mut model = offering(
        vec![MarketplaceSummary {
            read_in_place: true,
            ..registered("acme")
        }],
        Vec::new(),
    );
    model.choose_menu_row(from("acme"));
    let screen = screen_at(&model, 200);
    assert!(screen.contains("Read where it is"), "{screen}");
    assert!(!screen.contains("Up to date"), "{screen}");
}

/// The address is a whole row of target, on the rows it is drawn on, and
/// opens the marketplace's page.
#[test]
fn a_marketplaces_address_opens_it_wherever_it_is_clicked() {
    const HOME: &str = "https://github.com/acme/tools";
    let mut model = offering(
        vec![MarketplaceSummary {
            homepage: Some(HOME.to_owned()),
            ..registered("acme")
        }],
        vec![marketplace_plugin("acme", "kit", false)],
    );
    model.choose_menu_row(from("acme"));
    let (terminal, hits) = drawn_at(&model, 200, 40);
    let rect = target(&hits, &Hit::OpenLink("acme".to_owned()));
    assert!(buffer_rows(&terminal)[usize::from(rect.y)].contains(HOME));
    model.hits = hits;
    for column in [rect.x, rect.x + rect.width / 2, rect.right() - 1] {
        assert_eq!(
            model.click(column, rect.y),
            Intent::OpenLink(HOME.to_owned())
        );
    }
}

/// A heading lights under the pointer, since a click on it chooses its
/// marketplace.
#[test]
fn a_heading_lights_under_the_pointer_and_chooses_its_marketplace() {
    let mut model = two_market_model();
    let heading = |model: &TuiModel| {
        let (terminal, hits) = drawn_at(model, 200, 40);
        let card = target(&hits, &Hit::MarketCard(0));
        let (rect, _) = *hits
            .iter()
            .find(|(rect, hit)| *hit == Hit::MarketMenu(from("ai")) && rect.x == card.x)
            .expect("the heading over its cards");
        let ink = terminal.backend().buffer()[(rect.x, rect.y)].fg;
        (rect, ink, hits)
    };
    let (rect, resting, hits) = heading(&model);
    assert_ne!(resting, theme::color(Token::TextBright));
    model.hits = hits;
    model.apply_mouse(
        MouseEvent {
            kind: MouseEventKind::Moved,
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        },
        Rect::new(0, 0, 200, 40),
    );
    assert_eq!(heading(&model).1, theme::color(Token::TextBright));
    model.click(rect.x, rect.y);
    assert_eq!(model.market().from.as_deref(), Some("ai"));
}

/// Adding a marketplace is about no card, so it stands on the header.
#[test]
fn adding_a_marketplace_is_offered_on_the_header() {
    let mut model = two_market_model();
    click(&mut model, 200, &Hit::OfferedAction(Action::AddMarketplace));
    assert!(matches!(&model.overlay, Overlay::AddMarketplace(_)));
}

/// A refresh that lists one more entry ahead of the selected card keeps
/// the card selected, not its place.
#[test]
fn a_refresh_keeps_the_card_selected() {
    let mut model = two_market_model();
    model.select_card(1);
    assert_eq!(model.selected_id().as_deref(), Some("git@ai"));
    model.refreshed(crate::ui::model::RefreshData {
        read_for: model.context(),
        marketplaces: vec![registered("uze"), registered("ai")],
        marketplace_plugins: vec![
            marketplace_plugin("uze", "uze", true),
            marketplace_plugin("uze", "new", false),
            marketplace_plugin("ai", "git", true),
        ],
        ..Default::default()
    });
    assert_eq!(model.selected_id().as_deref(), Some("git@ai"));
}

#[test]
fn add_marketplace_overlay_types_and_submits() {
    let mut model = TuiModel {
        focus: Focus::Content,
        route: Route::Marketplace,
        ..TuiModel::default()
    };
    let intent = model.apply_key(KeyEvent::new(KeyCode::Char('m'), KeyModifiers::NONE));
    assert_eq!(intent, Intent::None);
    assert!(matches!(model.overlay, Overlay::AddMarketplace(ref s) if s.is_empty()));

    for c in "/tmp/mp".chars() {
        model.apply_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    assert!(matches!(model.overlay, Overlay::AddMarketplace(ref s) if s == "/tmp/mp"));

    let intent = model.apply_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(intent, Intent::AddMarketplace("/tmp/mp".to_owned()));
    assert_eq!(model.overlay, Overlay::None);
}

#[test]
fn add_marketplace_overlay_esc_cancels_without_intent() {
    let mut model = TuiModel {
        overlay: Overlay::AddMarketplace("abc".to_owned()),
        ..TuiModel::default()
    };
    let intent = model.apply_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert_eq!(intent, Intent::None);
    assert_eq!(model.overlay, Overlay::None);
}

/// `r` used to remove a plugin on one screen and refresh the machine on
/// every other one — the collision that made the help overlay need an
/// aside column to explain itself. A letter now names one action.
#[test]
fn a_letter_names_one_action_and_refreshing_has_its_own() {
    let mut model = TuiModel {
        focus: Focus::Content,
        route: Route::Harnesses,
        ..TuiModel::default()
    };
    assert_eq!(
        model.apply_key(KeyEvent::new(KeyCode::F(5), KeyModifiers::NONE)),
        Intent::Refresh,
        "refreshing is not a letter: it is not something done to a row"
    );
    assert_eq!(
        model_with_plugins(&["one"]).apply_key(KeyEvent::new(KeyCode::F(5), KeyModifiers::NONE)),
        Intent::Refresh,
        "and it means the same thing on every screen"
    );

    // Enter already removes an installed plugin, after asking, so no
    // letter says it a second time.
    let mut plugins_model = model_with_plugins(&["one"]);
    plugins_model.apply_key(KeyEvent::new(KeyCode::Char('r'), KeyModifiers::NONE));
    assert_eq!(plugins_model.overlay, Overlay::None);
}

/// Every row of `screen` that carries `words`.
fn rows_with(model: &TuiModel, (width, height): (u16, u16), words: &str) -> Vec<String> {
    buffer_rows(&drawn_at(model, width, height).0)
        .into_iter()
        .filter(|row| row.contains(words))
        .collect()
}

/// A terminal resized under the screen keeps the selected card in sight,
/// through the sizes it may be dragged to.
#[test]
fn a_resize_keeps_the_selected_card_in_sight() {
    let plugins = (0..12)
        .map(|at| marketplace_plugin(if at < 5 { "uze" } else { "ai" }, &format!("p{at}"), false))
        .collect();
    for selected in [0, 4, 5, 11] {
        let mut model = offering(
            vec![registered("uze"), registered("ai")],
            Vec::clone(&plugins),
        );
        model.select_card(selected);
        for (width, height) in [
            (200, 80),
            (200, 50),
            (120, 40),
            (84, 26),
            (62, 22),
            (200, 30),
        ] {
            let (_, hits) = drawn_at(&model, width, height);
            assert!(
                hits.iter()
                    .any(|(_, hit)| *hit == Hit::MarketCard(selected)),
                "card {selected} at {width}x{height}"
            );
        }
    }
}

/// With the keys on the screens' tabs, a pane's own arrows do not answer, so
/// the footer names none of them, however the keys got there.
#[test]
fn the_footer_names_no_panes_arrows_while_the_keys_are_on_the_tabs() {
    let footer = |model: &TuiModel| {
        screen_at(model, 200)
            .lines()
            .last()
            .unwrap_or("")
            .to_owned()
    };
    let mut model = two_market_model();
    let size = (200, 40);
    assert!(
        !rows_with(&model, size, "← menu").is_empty(),
        "{}",
        screen_at(&model, 200)
    );
    model.focus = Focus::Sidebar;
    assert!(
        rows_with(&model, size, "← menu").is_empty(),
        "{}",
        footer(&model)
    );
    model.remembered.market.pane = Pane::Menu;
    assert!(
        rows_with(&model, size, "→ plugins").is_empty(),
        "{}",
        footer(&model)
    );

    model.route = Route::Overview;
    model.remembered.machine.pane = crate::ui::machine::Pane::Table;
    assert!(
        rows_with(&model, size, "← back").is_empty(),
        "{}",
        footer(&model)
    );
    model.focus = Focus::Content;
    assert!(
        !rows_with(&model, size, "← back").is_empty(),
        "{}",
        screen_at(&model, 200)
    );
}

/// On the choice over the cards, Enter goes to the cards, and is no offer
/// where there is none to go to.
#[test]
fn enter_on_the_choice_goes_to_the_cards_there_are() {
    let mut model = two_market_model();
    model.show(Shown::All);
    assert!(!rows_with(&model, (200, 40), "enter cards").is_empty());
    model.show(Shown::Updates);
    assert!(listed(&model).is_empty());
    assert!(rows_with(&model, (200, 40), "enter cards").is_empty());
    model.act(Action::Activate);
    assert_eq!(model.market().pane, Pane::Shown, "nothing to go to");
}

/// The search says what it searches at every width: where the choice would
/// leave it no room, it stands on a row of its own.
#[test]
fn the_search_keeps_a_width_it_can_be_read_in() {
    let model = two_market_model();
    for width in [200, 120, 84, 62] {
        assert!(
            screen_at(&model, width).contains("/ filter plugins…"),
            "{width}: {}",
            screen_at(&model, width)
        );
        let (_, hits) = drawn_at(&model, width, 40);
        let search = target(&hits, &Hit::FocusFilter);
        for shown in Shown::ALL {
            let choice = target(&hits, &Hit::MarketShown(shown));
            assert!(search.intersection(choice).is_empty(), "{width}");
        }
    }
}

/// With nowhere else to have things from, the menu asks for no choice of
/// one: `all` and the one marketplace would be the same list twice. Its
/// heading still opens it in the drawer, and stays to.
#[test]
fn one_marketplace_is_no_choice_of_the_menu() {
    let mut model = offering(
        vec![registered("uze")],
        vec![marketplace_plugin("uze", "uze", true)],
    );
    for width in [200, 100] {
        let (_, hits) = drawn_at(&model, width, 40);
        let choices: Vec<_> = hits
            .iter()
            .filter(|(_, hit)| matches!(hit, Hit::MarketMenu(MenuRow::From(_))))
            .collect();
        assert_eq!(choices.len(), 1, "its heading alone: {choices:?}");
    }
    click(&mut model, 200, &Hit::MarketMenu(from("uze")));
    assert_eq!(model.market_in_front(), Some("uze"));
    let (_, hits) = drawn_at(&model, 200, 40);
    target(&hits, &Hit::MarketMenu(from("uze")));
}

/// Across the top, the two rows of choices start in the same column.
#[test]
fn the_rows_of_the_menu_across_start_together() {
    let rows = buffer_rows(&drawn_at(&two_market_model(), 100, 40).0);
    let column = |words: &str| {
        rows.iter()
            .find_map(|row| {
                row.split_once(words)
                    .map(|(before, _)| before.chars().count())
            })
            .unwrap_or_else(|| panic!("{words}: {rows:?}"))
    };
    assert_eq!(column("from "), column("plugins 3"));
}

/// A row of the drawer that answers a click lights under the pointer, as
/// every other does.
#[test]
fn a_marketplaces_address_lights_under_the_pointer() {
    let mut model = offering(
        vec![MarketplaceSummary {
            homepage: Some("https://github.com/acme/tools".to_owned()),
            ..registered("acme")
        }],
        vec![marketplace_plugin("acme", "kit", false)],
    );
    model.choose_menu_row(from("acme"));
    let address = Hit::OpenLink("acme".to_owned());
    let ground = |model: &TuiModel| {
        let (terminal, hits) = drawn_at(model, 200, 40);
        let rect = target(&hits, &address);
        terminal.backend().buffer()[(rect.x, rect.y)].bg
    };
    assert_ne!(ground(&model), theme::color(Token::SurfaceHover));
    model.hovered = Some(address.clone());
    assert_eq!(ground(&model), theme::color(Token::SurfaceHover));
}
