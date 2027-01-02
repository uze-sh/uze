//! A marketplace in the drawer: where it comes from, and what it offers.

use uze_application::BUILT_IN_MARKETPLACE;

use super::counted;
use super::drawer::{Body, Detail, Status};
use crate::ui::hit::Hit;
use crate::ui::marketplace::{Kind, LOCAL};
use crate::ui::model::TuiModel;
use crate::ui::theme::{self, Symbol, Token};

/// Where the things of a marketplace this machine does not register are from.
pub(super) fn unregistered(name: &str) -> &'static str {
    if name == LOCAL {
        "installed directly"
    } else {
        "marketplace not registered"
    }
}

pub(super) fn detail<'a>(model: &TuiModel, name: &str, width: usize) -> Detail<'a> {
    let summary = model.summary_of(name);
    let kind = match summary {
        None => unregistered(name),
        Some(_) if name == BUILT_IN_MARKETPLACE => "marketplace · official",
        Some(_) => "marketplace",
    };
    let mut body = Body::headed(kind, name, width);
    body.air(1);
    match summary {
        None if name == LOCAL => body.field(
            "source",
            "a path or a Git URL no marketplace offers",
            Token::TextTertiary,
        ),
        None => body.field(
            "source",
            "no longer known: add the marketplace again to update what came from it",
            Token::StateWarning,
        ),
        Some(summary) => {
            match &summary.homepage {
                // Written out in full, so it can be checked before it is
                // trusted, and copied where there is no browser to open.
                Some(url) => body.field_answering(
                    "source",
                    &format!("{url} {}", theme::glyph(Symbol::ArrowExternal)),
                    Token::Accent,
                    &Hit::OpenLink(name.to_owned()),
                    model.hovered.as_ref(),
                ),
                None => body.field("source", &summary.source, Token::TextTertiary),
            }
            if let Some(checkout) = &summary.linked_to {
                body.field(
                    "linked to",
                    &checkout.display().to_string(),
                    Token::TextTertiary,
                );
            }
        }
    }
    let mut updates = 0;
    for kind in Kind::ALL {
        let entries = model.entries(kind);
        let theirs: Vec<_> = entries
            .iter()
            .filter(|entry| entry.market() == name)
            .collect();
        if theirs.is_empty() {
            continue;
        }
        let installed = theirs.iter().filter(|entry| entry.installed()).count();
        updates += theirs.iter().filter(|entry| entry.behind()).count();
        body.field(
            kind.label(),
            &format!("{}, {installed} installed", theirs.len()),
            Token::TextSecondary,
        );
    }
    let read_from = summary.and_then(|summary| match &summary.linked_to {
        Some(_) => Some("What comes from it follows its files as you save them"),
        None => summary
            .read_in_place
            .then_some("What you install or update is its last commit"),
    });
    let status = match (updates, read_from) {
        (0, Some(note)) => Status::new(Token::StateSuccess, "Read where it is", note),
        (0, None) => Status::new(Token::StateSuccess, "Up to date", ""),
        _ => Status::new(
            Token::StateWarning,
            counted(updates, "update"),
            "Choose updates over the cards to see them",
        ),
    };
    Detail {
        subject: format!("marketplace {name}"),
        body,
        status,
        errors: &[],
    }
}
