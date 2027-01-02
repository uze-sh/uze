//! What the host says of the page a control would open: the site first and
//! whole, as much of the path as there is room for, and the way to copy the
//! address as it is. Nothing an extension draws stands where this does.

use std::cell::Cell;

use ratatui::text::Span;
use uze_contract::WebAddress;
use uze_keys::{Action, Scope};

use super::*;

/// What leads the address.
const OPENS: &str = "opens ";

/// The columns between the address and its `copy`.
const BEFORE_COPY: u16 = 2;

/// A page to name, and whether it was: a surface may have no row for it.
#[derive(Debug)]
pub(crate) struct NamedPage {
    address: WebAddress,
    drawn: Cell<bool>,
}

impl NamedPage {
    pub(crate) fn new(address: WebAddress) -> Self {
        Self {
            address,
            drawn: Cell::new(false),
        }
    }

    pub(crate) fn was_drawn(&self) -> bool {
        self.drawn.get()
    }
}

/// The address of a page, in the room a row has for it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PageNotice<'a> {
    address: &'a WebAddress,
    drawn: &'a Cell<bool>,
    hovered: Option<Action>,
}

impl<'a> PageNotice<'a> {
    /// The notice of `page`, `hovered` being the hint under the pointer.
    pub(crate) fn of(page: &'a NamedPage, hovered: Option<Action>) -> Self {
        Self {
            address: &page.address,
            drawn: &page.drawn,
            hovered,
        }
    }

    fn copy(&self) -> Hints<'static> {
        Hints::new(&[Scope::Link])
            .named(Action::CopyAddress, "copy")
            .hovered(self.hovered)
    }

    /// The columns it takes of `row`: all it needs up to half, and past
    /// that only what the site's name asks for.
    pub(crate) fn room_in(&self, row: u16) -> u16 {
        let site = text::columns(OPENS) + text::columns(self.address.host()) + 1;
        let whole = text::columns(OPENS) + text::columns(whole(self.address));
        let whole = whole as u16 + BEFORE_COPY + self.copy().width();
        whole.min((row / 2).max(site as u16)).min(row)
    }

    /// Draws it against the end of `area`. Answers with where its `copy`
    /// landed, which gives way before the site does.
    pub(crate) fn render(&self, frame: &mut ratatui::Frame<'_>, area: Rect) -> Vec<(Rect, Action)> {
        if area.is_empty() {
            return Vec::new();
        }
        self.drawn.set(true);
        let copy = self.copy();
        let beside = copy.width() + BEFORE_COPY;
        let opens = text::columns(OPENS);
        let host = text::columns(self.address.host());
        let cut = usize::from(whole(self.address).len() > self.address.host().len());
        let keeps_copy = usize::from(area.width) >= opens + host + cut + usize::from(beside);
        let room = match keeps_copy {
            true => area.width - beside,
            false => area.width,
        };
        let said = address_within(self.address, usize::from(room).saturating_sub(opens));
        let site = said.len().min(match said.starts_with(self.address.host()) {
            true => self.address.host().len(),
            false => said.len(),
        });
        let line = Line::from(vec![
            Span::styled(OPENS, theme::fg(Token::TextMuted)),
            Span::styled(said[..site].to_owned(), theme::fg(Token::TextPrimary)),
            Span::styled(said[site..].to_owned(), theme::fg(Token::TextMuted)),
        ]);
        let width = line.width() as u16;
        let all = width + if keeps_copy { beside } else { 0 };
        let start = area.right().saturating_sub(all).max(area.x);
        frame.render_widget(
            Paragraph::new(line),
            Rect::new(start, area.y, width.min(area.width), 1),
        );
        match keeps_copy {
            true => copy.render(
                frame,
                Rect::new(start + width + BEFORE_COPY, area.y, copy.width(), 1),
            ),
            false => Vec::new(),
        }
    }
}

/// The address without its scheme, which is always the same one.
fn whole(address: &WebAddress) -> &str {
    let whole = address.as_str();
    whole.strip_prefix("https://").unwrap_or(whole)
}

/// `address` in `width` columns, without its scheme: the site whole and the
/// path cut in its middle, or the end of the site's name where even that has
/// no room. What is not all there has a `…` in it.
pub(crate) fn address_within(address: &WebAddress, width: usize) -> String {
    let all = whole(address);
    if text::columns(all) <= width {
        return all.to_owned();
    }
    let host = address.host();
    let left = width.saturating_sub(text::columns(host));
    match (left, address.path()) {
        (0, _) | (_, "") => text::elide_head(&format!("{host}/"), width),
        (left, path) => format!("{host}{}", text::elide_middle(path, left)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn address(text: &str) -> WebAddress {
        let host = text["https://".len()..].split('/').next().unwrap();
        WebAddress::read(text, &[host.to_owned()].into()).unwrap()
    }

    fn drawn(address: &WebAddress, width: u16) -> (String, Vec<(Rect, Action)>) {
        let mut terminal = Terminal::new(TestBackend::new(width, 1)).unwrap();
        let mut hints = Vec::new();
        terminal
            .draw(|frame| {
                let page = NamedPage::new(address.clone());
                hints = PageNotice::of(&page, None).render(frame, frame.area());
                assert_eq!(page.was_drawn(), width > 0);
            })
            .unwrap();
        let buffer = terminal.backend().buffer();
        let row = (0..width).map(|x| buffer[(x, 0)].symbol()).collect();
        (row, hints)
    }

    #[test]
    fn the_site_is_the_last_thing_to_give_way() {
        let page = address("https://gitlab.com/a/b/-/merge_requests/1887");
        let (row, hints) = drawn(&page, 80);
        assert!(
            row.ends_with("opens gitlab.com/a/b/-/merge_requests/1887  ctrl+y copy"),
            "{row:?}"
        );
        assert_eq!(hints.len(), 1);
        for width in 0..55 {
            let (row, hints) = drawn(&page, width);
            let row = row.trim_start();
            match width {
                31.. => {
                    assert!(row.starts_with("opens gitlab.com/"), "{width}: {row:?}");
                    assert!(row.contains('…'), "{width}: {row:?}");
                    assert_eq!(hints.len(), 1, "{width}: {row:?}");
                }
                17..31 => {
                    assert!(row.starts_with("opens gitlab.com"), "{width}: {row:?}");
                    assert!(row.contains('…'), "{width}: {row:?}");
                }
                12..17 => assert!(row.contains('…'), "{width}: {row:?}"),
                _ => {}
            }
        }
    }

    #[test]
    fn an_address_not_all_there_says_so() {
        let page = address("https://gitlab.com/a/b/-/merge_requests/1887");
        for width in 2..60 {
            let said = address_within(&page, width);
            assert!(text::columns(&said) <= width, "{width}: {said}");
            assert_eq!(
                said.contains('…'),
                said != "gitlab.com/a/b/-/merge_requests/1887",
                "{width}: {said}"
            );
            if width > "gitlab.com".len() {
                assert!(said.starts_with("gitlab.com/") || said.starts_with("gitlab.com…"));
            }
        }
        let long = address("https://a-long-name.of.a.site.example/");
        assert!(address_within(&long, 12).ends_with("te.example/"));
    }
}
