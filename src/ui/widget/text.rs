//! Fitting text to the room there is.
//!
//! A terminal has no reflow and no tooltip: text that does not fit is text
//! the reader loses, so every column in the product cuts, and cutting is
//! one decision — where, and with what mark — not a dozen.
//!
//! The two halves were split by accident rather than by design. [`elide`]
//! sat in `ui.rs` and nine files reached for it; [`clip`] sat in
//! `management.rs`, a *screen*, and four other screens reached across for
//! it as `super::super::management::clip_line`. A primitive a screen
//! exports is a primitive in the wrong place: nothing about cutting a line
//! belongs to the screen that happened to need it first.

use ratatui::{
    buffer::CellWidth,
    style::Style,
    text::{Line, Span},
};
use unicode_width::UnicodeWidthChar;

use crate::ui::theme::{self, Symbol};

/// The cells `text` takes on a terminal, which is what every cut here is
/// measured in: a CJK character or an emoji takes two, and counting it as
/// one is how a column overflows into the next.
pub(crate) fn columns(text: &str) -> usize {
    text.chars().map(cell_width).sum()
}

/// A control character has no width of its own; it is counted as the one
/// cell it was always counted as, so nothing already fitted moves.
pub(crate) fn cell_width(character: char) -> usize {
    character.width().unwrap_or(1)
}

/// The longest start of `text` that fits in `room` cells.
fn head_within(text: &str, room: usize) -> &str {
    let mut used = 0;
    for (index, character) in text.char_indices() {
        used += cell_width(character);
        if used > room {
            return &text[..index];
        }
    }
    text
}

/// The longest end of `text` that fits in `room` cells.
pub(crate) fn tail_within(text: &str, room: usize) -> &str {
    let mut used = 0;
    for (index, character) in text.char_indices().rev() {
        used += cell_width(character);
        if used > room {
            return &text[index + character.len_utf8()..];
        }
    }
    text
}

/// `text`, cut to `width` columns with the ellipsis mark when it does not
/// fit.
///
/// The mark's own width comes from the theme: a glyph set that spells the
/// ellipsis with three periods takes three columns where `…` takes one,
/// and a cut measured against the wrong one overflows the column it was
/// meant to fit.
pub(crate) fn elide(text: &str, width: usize) -> String {
    if columns(text) <= width {
        return text.to_owned();
    }
    let Some(room) = width.checked_sub(theme::width(Symbol::Ellipsis) as usize) else {
        return String::new();
    };
    let mut kept = head_within(text, room).to_owned();
    kept.push_str(&theme::glyph(Symbol::Ellipsis));
    kept
}

/// The cells `text` is laid out in on one line, summed by grapheme as a
/// line lays it: a symbol its variation selector widens (`⚙️`) counts two,
/// and letters the whole string would join (`لا`) count each. For a label
/// something else is placed right after, where [`columns`] could be short.
pub(crate) fn laid_out(text: &str) -> usize {
    laid_out_to(text, usize::MAX)
}

#[cfg(test)]
thread_local! {
    /// The graphemes [`laid_out_to`] read on this thread: what a measure
    /// costs, as a number no machine changes.
    pub(crate) static WALKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// [`laid_out`], given up on once it is past `most`: a longer text answers
/// some width over it, having read no more than that.
pub(crate) fn laid_out_to(text: &str, most: usize) -> usize {
    let mut used = 0;
    for grapheme in Span::raw(text).styled_graphemes(Style::default()) {
        #[cfg(test)]
        WALKED.with(|walked| walked.set(walked.get() + 1));
        used += usize::from(grapheme.symbol.cell_width());
        if used > most {
            break;
        }
    }
    used
}

/// [`elide`], measured and cut in the cells [`laid_out`] counts, reading no
/// further than `width` cells of `text`.
pub(crate) fn elide_laid_out(text: &str, width: usize) -> String {
    if laid_out_to(text, width) <= width {
        return text.to_owned();
    }
    let Some(room) = width.checked_sub(theme::width(Symbol::Ellipsis) as usize) else {
        return String::new();
    };
    let mut used = 0;
    let mut kept: String = Span::raw(text)
        .styled_graphemes(Style::default())
        .map(|grapheme| grapheme.symbol)
        .take_while(|symbol| {
            used += usize::from(symbol.cell_width());
            used <= room
        })
        .collect();
    kept.push_str(&theme::glyph(Symbol::Ellipsis));
    kept
}

/// `text` shortened from the left to `width` columns, keeping its tail —
/// the end of a path is what says where you are; its beginning is what
/// you can afford to lose.
pub(crate) fn elide_head(text: &str, width: usize) -> String {
    if columns(text) <= width {
        return text.to_owned();
    }
    let room = width.saturating_sub(theme::width(Symbol::Ellipsis) as usize);
    let mut kept = theme::glyph(Symbol::Ellipsis);
    kept.push_str(tail_within(text, room));
    kept
}

/// `text` cut to `width` columns in the middle, keeping as much of its end
/// as of its start.
pub(crate) fn elide_middle(text: &str, width: usize) -> String {
    if columns(text) <= width {
        return text.to_owned();
    }
    let room = width.saturating_sub(theme::width(Symbol::Ellipsis) as usize);
    let end = tail_within(text, room / 2);
    let mut start = elide(text, width - columns(end));
    start.push_str(end);
    start
}

/// A file name cut to `width` columns in the middle, keeping its
/// extension: `a_very_long_na….rs` still says what kind of file it is,
/// which a cut at the end throws away first.
///
/// Falls back to [`elide`] where there is no extension worth keeping, or
/// no room for one beside at least a few characters of the stem.
pub(crate) fn elide_file_name(name: &str, width: usize) -> String {
    const LONGEST_EXTENSION: usize = 8;
    const SHORTEST_STEM: usize = 3;
    if columns(name) <= width {
        return name.to_owned();
    }
    let Some(dot) = name.rfind('.').filter(|dot| *dot > 0) else {
        return elide(name, width);
    };
    let (stem, extension) = name.split_at(dot);
    let extension_width = columns(extension);
    let mark = theme::width(Symbol::Ellipsis) as usize;
    if extension_width > LONGEST_EXTENSION || width < extension_width + mark + SHORTEST_STEM {
        return elide(name, width);
    }
    let mut kept = elide(stem, width - extension_width);
    kept.push_str(extension);
    kept
}

/// Cuts `line` to `max` columns in place, keeping every span that fits
/// whole and eliding the one that straddles the edge.
///
/// Spans rather than characters because a line is styled: cutting the
/// string would lose which part of it was the key and which the
/// description, and the last visible span has to keep its own style right
/// up to the mark.
pub(crate) fn clip(line: &mut Line<'static>, max: usize) {
    let mut used = 0usize;
    let mut cut = None;
    for (index, span) in line.spans.iter().enumerate() {
        let width = span.width();
        if used + width <= max {
            used += width;
        } else {
            cut = Some(index);
            break;
        }
    }
    let Some(index) = cut else {
        return;
    };
    line.spans[index].content =
        std::borrow::Cow::Owned(elide(&line.spans[index].content, max - used));
    line.spans.truncate(index + 1);
}

/// `text` broken between words into rows of at most `width` columns, with
/// a word wider than a row broken across rows — the one wrapper every
/// surface folds prose with. Empty text is one empty row.
///
/// Folding *before* a paragraph is authored is what keeps a row index a
/// screen row: the plugin drawer anchors its two clickable rows (the
/// marketplace name, the address under it) by counting authored lines, and
/// a description that ratatui's own `Wrap` folded afterwards pushed the
/// drawn rows down and left the targets sitting above them.
pub(crate) fn fold(text: &str, width: usize) -> Vec<String> {
    if width == 0 {
        return vec![text.to_owned()];
    }
    let mut rows: Vec<String> = Vec::new();
    let mut row = String::new();
    for word in text.split_whitespace() {
        // A word wider than the row is broken across rows rather than
        // left to overflow — the paragraph's own wrapper does the same,
        // and a bare URL in a description is exactly that word.
        let mut word = word;
        while columns(word) > width {
            if !row.is_empty() {
                rows.push(std::mem::take(&mut row));
            }
            // At least one character a row, or a character wider than the
            // whole row would never leave the word.
            let head = match head_within(word, width) {
                "" => word
                    .chars()
                    .next()
                    .map_or(word, |first| &word[..first.len_utf8()]),
                head => head,
            };
            rows.push(head.to_owned());
            word = &word[head.len()..];
        }
        let projected = columns(&row) + usize::from(!row.is_empty()) + columns(word);
        if projected > width && !row.is_empty() {
            rows.push(std::mem::take(&mut row));
        }
        if !row.is_empty() {
            row.push(' ');
        }
        row.push_str(word);
    }
    if !row.is_empty() || rows.is_empty() {
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_is_cut_in_the_cells_it_is_laid_out_in() {
        for (label, laid) in [("سلام سلام", 9), ("ﾊﾟﾈﾙﾎﾞｰﾄﾞ", 12), ("⚙️ go", 5)]
        {
            assert_eq!(laid_out(label), laid, "{label}");
            assert_eq!(elide_laid_out(label, laid), label);
            for width in 1..laid {
                let cut = elide_laid_out(label, width);
                assert!(laid_out(&cut) <= width, "{cut:?} in {width}");
                assert!(cut.ends_with(&theme::glyph(Symbol::Ellipsis)), "{cut:?}");
            }
        }
    }

    #[test]
    fn a_wide_character_is_measured_in_the_cells_it_takes() {
        assert_eq!(columns("abc"), 3);
        assert_eq!(columns("日本"), 4);
        assert_eq!(columns("a🙂"), 3);
    }

    #[test]
    fn an_elided_line_never_takes_more_cells_than_it_was_given() {
        let ellipsis = theme::glyph(Symbol::Ellipsis);
        let cut = elide("日本語のテキスト", 7);
        assert!(columns(&cut) <= 7, "{cut}");
        assert_eq!(cut, format!("日本語{ellipsis}"));
        assert_eq!(elide("hello world", 8), format!("hello w{ellipsis}"));
        assert_eq!(elide("hello", 5), "hello");
    }

    #[test]
    fn a_head_elided_path_keeps_the_tail_that_fits() {
        let ellipsis = theme::glyph(Symbol::Ellipsis);
        let cut = elide_head("~/プロジェクト/src", 9);
        assert!(columns(&cut) <= 9, "{cut}");
        assert_eq!(cut, format!("{ellipsis}クト/src"));
        assert_eq!(elide_head("~/code/uze", 6), format!("{ellipsis}e/uze"));
        assert_eq!(elide_head("~/uze", 6), "~/uze");
    }

    /// A long file name loses the middle of its stem, not its extension —
    /// unless there is too little room for the two to share.
    #[test]
    fn an_elided_file_name_keeps_its_extension() {
        let ellipsis = theme::glyph(Symbol::Ellipsis);
        let mark = theme::width(Symbol::Ellipsis) as usize;
        let cut = elide_file_name("InvoiceLineItemAggregate.java", 12 + mark);
        assert_eq!(cut, format!("Invoice{ellipsis}.java"));
        assert!(columns(&cut) <= 12 + mark);
        assert_eq!(elide_file_name("main.rs", 20), "main.rs");
        assert_eq!(
            elide_file_name("Makefile.orig", 5),
            elide("Makefile.orig", 5)
        );
        assert_eq!(elide_file_name(".gitignore", 6), elide(".gitignore", 6));
    }

    #[test]
    fn folded_rows_fit_their_width_in_cells() {
        for row in fold("漢字漢字漢字 and more", 5) {
            assert!(columns(&row) <= 5, "{row}");
        }
        assert_eq!(fold("one two three", 7), vec!["one two", "three"]);
        assert_eq!(fold("abcdefgh", 3), vec!["abc", "def", "gh"]);
    }

    #[test]
    fn a_character_wider_than_the_row_still_folds() {
        assert_eq!(fold("日本", 1), vec!["日", "本"]);
    }

    #[test]
    fn a_clipped_line_fits_its_width_in_cells() {
        let mut line = Line::from(vec!["key ".into(), "日本語のテキスト".into()]);
        clip(&mut line, 9);
        assert!(line.width() <= 9, "{line:?}");
    }

    #[test]
    fn clip_line_truncates_long_status_with_ellipsis() {
        use ratatui::text::Line;

        let mut line =
            Line::from("Installed plugin root: /home/user/.codex/plugins/cache/very/long/path");
        clip(&mut line, 20);
        let content: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(content, "Installed plugin ro…");
        assert_eq!(ratatui::text::Span::raw(&content).width(), 20);

        let mut line = Line::from("Installed uze");
        clip(&mut line, 20);
        let content: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
        assert_eq!(content, "Installed uze");
    }

    /// A row eliding text stays inside the width it was given, whatever the
    /// active theme's elision marker costs.
    ///
    /// The ASCII theme spends three cells on `...` where the default spends one
    /// on `…`, and the old code reserved a hard-coded `1` — so this is the
    /// property that says a theme can replace a symbol without shearing every
    /// row that draws it.
    #[test]
    fn eliding_reserves_the_active_themes_own_marker_width() {
        let marker = theme::glyph(theme::Symbol::Ellipsis);
        let marker_width = usize::from(theme::width(theme::Symbol::Ellipsis));
        for width in (marker_width + 1)..12usize {
            let elided = elide("a subject line long enough to be cut", width);
            let cells = elided.chars().count() - marker.chars().count() + marker_width;
            assert!(
                cells <= width,
                "elided to {elided:?} ({cells} cells) for a width of {width}"
            );
            assert!(
                elided.ends_with(&marker),
                "an elided row has to say it was cut: {elided:?}"
            );
        }
    }
}
