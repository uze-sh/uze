//! The one place the TUI turns a token into something ratatui can draw.
//!
//! Every colour the terminal puts on screen passes through here, which is
//! what makes the active theme reach all of it. Nothing else in `src/` names
//! a colour value — the architecture suite fails the build over it — so
//! there is exactly one answer to "what is this drawn in?", and it is a
//! [`Token`].
//!
//! The lookups take no theme argument on purpose. A theme cannot change in
//! the middle of a frame, so threading one through several hundred call
//! sites would only give every function a parameter it could never disagree
//! about; `uze_theme::active` holds it instead, and a theme switch is a swap
//! between frames.

use ratatui::style::{Color, Modifier, Style};

pub(crate) use uze_theme::{Symbol, Token};

/// The colour a token resolves to right now.
pub(crate) fn color(token: Token) -> Color {
    let rgb = uze_theme::active().color(token);
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

/// The active theme held for one stretch of drawing that asks it per cell.
///
/// The exception to the rule above, for the one loop where it costs: a
/// pane resolves two colours for every cell it draws, and each lookup
/// through [`color`] takes the theme's lock and clones its handle. Taken
/// once per pane, it cannot disagree with itself any more than the frame
/// can.
pub(crate) struct Palette(std::sync::Arc<uze_theme::Theme>);

impl Palette {
    pub(crate) fn active() -> Self {
        Self(uze_theme::active())
    }

    pub(crate) fn color(&self, token: Token) -> Color {
        let rgb = self.0.color(token);
        Color::Rgb(rgb.0, rgb.1, rgb.2)
    }

    /// One of the sixteen colours a program names by index, or `None`
    /// above them, where no theme defines one.
    pub(crate) fn ansi(&self, index: u8) -> Option<Color> {
        self.0
            .ansi(index)
            .map(|rgb| Color::Rgb(rgb.0, rgb.1, rgb.2))
    }
}

/// A colour that came from content rather than from the design system.
///
/// The one legitimate way anything outside this module puts a specific
/// colour on screen, and deliberately narrow: syntax highlighting comes from
/// a theme the extension ships, and a program inside a terminal pane emits
/// its own true colour. Flattening either into a token would throw away the
/// thing that makes it content. Chrome never comes through here — an
/// extension colouring its own borders is exactly the drift tokens exist to
/// prevent.
pub(crate) fn content(red: u8, green: u8, blue: u8) -> Color {
    Color::Rgb(red, green, blue)
}

/// A pixel of an image, laid over the surface it is drawn on.
///
/// Content colour like [`content`], with the one thing an image carries
/// that a highlighter does not: how much of the ground shows through it.
/// The ground is the theme's backdrop, so a transparent icon sits on the
/// pane rather than on a black square nobody drew.
pub(crate) fn pixel(rgba: [u8; 4]) -> Color {
    let [red, green, blue] = pixel_rgb(rgba);
    Color::Rgb(red, green, blue)
}

/// [`pixel`] as the channels themselves.
pub(crate) fn pixel_rgb(rgba: [u8; 4]) -> [u8; 3] {
    over_ground(rgba, uze_theme::active().color(Token::SurfaceBackground))
}

/// [`pixel_rgb`] with the theme asked once, for an image sent to the
/// terminal as pixels: one lookup for the image rather than one a pixel.
pub(crate) fn laid_over_ground() -> impl Fn([u8; 4]) -> [u8; 3] {
    let ground = uze_theme::active().color(Token::SurfaceBackground);
    move |pixel| over_ground(pixel, ground)
}

fn over_ground([red, green, blue, alpha]: [u8; 4], ground: uze_theme::Rgb) -> [u8; 3] {
    let over = |from: u8, to: u8| {
        ((u16::from(from) * u16::from(alpha) + u16::from(to) * (255 - u16::from(alpha))) / 255)
            as u8
    };
    [
        over(red, ground.0),
        over(green, ground.1),
        over(blue, ground.2),
    ]
}

/// One colour of a theme that is *not* in force, for the Appearance
/// screen's swatches.
///
/// The colour half of what `preview_spans` does for glyphs, and legitimate
/// for the same reason: the question that screen answers is "what does
/// *that* one look like", which no amount of resolving the active theme can
/// reach. Narrow on purpose — it takes a resolved [`uze_theme::Rgb`], so
/// the only thing it can draw is a colour some theme file already decided.
pub(crate) fn swatch(rgb: uze_theme::Rgb) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

/// Foreground only — by far the most common thing a span needs.
pub(crate) fn fg(token: Token) -> Style {
    Style::default().fg(color(token))
}

/// Foreground with weight, for a heading or an active row.
pub(crate) fn fg_bold(token: Token) -> Style {
    fg(token).add_modifier(Modifier::BOLD)
}

/// Background only — a surface behind whatever is drawn over it.
pub(crate) fn bg(token: Token) -> Style {
    Style::default().bg(color(token))
}

/// Both halves at once: content over a surface.
pub(crate) fn on(foreground: Token, background: Token) -> Style {
    Style::default().fg(color(foreground)).bg(color(background))
}

/// The glyph a symbol resolves to. Owned rather than borrowed because the
/// theme it came from is behind a lock — and every call site was building a
/// string for the span anyway.
pub(crate) fn glyph(symbol: Symbol) -> String {
    uze_theme::active().glyph(symbol).to_owned()
}

/// The frame an animated symbol shows at `tick`. A still symbol answers with
/// its one glyph, so a caller that animates need not ask which kind it has.
pub(crate) fn frame(symbol: Symbol, tick: usize) -> String {
    uze_theme::active().frame(symbol, tick).to_owned()
}

/// Every frame of an animated symbol, for the one consumer that hands an
/// animation to something else to run rather than ticking it itself.
pub(crate) fn frames(symbol: Symbol) -> Vec<String> {
    uze_theme::active().symbol(symbol).frames().to_vec()
}

/// Cells a symbol occupies. Lay a column out from this rather than from the
/// length of the glyph: a theme may have replaced it with a wider one.
pub(crate) fn width(symbol: Symbol) -> u16 {
    uze_theme::active().symbol(symbol).width()
}

/// A colour pushed most of the way into the backdrop.
///
/// What a modal's scrim is made of: the frame underneath darkens toward
/// the theme's own background, so it still reads as a place — the shape
/// of the list, the row that was selected — while nothing in it competes
/// with the question drawn on top.
///
/// Blended here rather than left to ratatui's `DIM`: that modifier is one
/// bit handed to the terminal, and terminals disagree about it — several
/// ignore it outright and the rest each choose their own intensity, so the
/// same frame would recede by a different amount per host.
///
/// `absent` is the token to read a cell that names no colour of its own
/// as: a foreground asks for the body text, a background for the backdrop.
pub(crate) fn scrimmed(color: Color, absent: Token) -> Color {
    /// How far a scrimmed colour travels into the backdrop, in percent.
    /// Enough that no word behind a modal competes with one in it; short of
    /// the flat wash that would make the screen underneath unreadable as a
    /// place, which is the thing a backdrop is for.
    const TOWARD_BACKDROP: u16 = 80;
    scrimmed_by(color, absent, TOWARD_BACKDROP)
}

/// [`scrimmed`] by a chosen share, in percent: a dropdown's veil is a
/// light one, only there to tell the layers apart.
pub(crate) fn scrimmed_by(color: Color, absent: Token, toward_backdrop: u16) -> Color {
    let ground = uze_theme::active().color(Token::SurfaceBackground);
    let (red, green, blue) = channels(color, absent);
    let toward = |from: u8, to: u8| {
        ((u16::from(from) * (100 - toward_backdrop) + u16::from(to) * toward_backdrop) / 100) as u8
    };
    Color::Rgb(
        toward(red, ground.0),
        toward(green, ground.1),
        toward(blue, ground.2),
    )
}

/// `color` leaned `share` percent of the way toward `token`: a drawn
/// colour taking on some of another's hue, as a creature's body flushes
/// when it blushes.
pub(crate) fn leaned(color: Color, token: Token, share: u16) -> Color {
    let (red, green, blue) = channels(color, token);
    let toward = uze_theme::active().color(token);
    let mix =
        |from: u8, to: u8| ((u16::from(from) * (100 - share) + u16::from(to) * share) / 100) as u8;
    Color::Rgb(
        mix(red, toward.0),
        mix(green, toward.1),
        mix(blue, toward.2),
    )
}

/// A token's colour, softened into the surface a control sits on.
///
/// What a button wears at rest: the hue of its meaning — accent, danger —
/// held back most of the way toward the panel behind it, so a row of them
/// reads as quiet controls rather than as alarms. The pointer brings the
/// full token back, and that step from soft to strong is what says the
/// thing under it can be clicked.
pub(crate) fn softened(token: Token, into: Token) -> Color {
    /// How much of the surface the resting colour keeps, in percent.
    const TOWARD_SURFACE: u16 = 70;

    let hue = uze_theme::active().color(token);
    let surface = uze_theme::active().color(into);
    let mix = |from: u8, to: u8| {
        ((u16::from(from) * (100 - TOWARD_SURFACE) + u16::from(to) * TOWARD_SURFACE) / 100) as u8
    };
    Color::Rgb(
        mix(hue.0, surface.0),
        mix(hue.1, surface.1),
        mix(hue.2, surface.2),
    )
}

/// A token's colour almost whole: the fill of the one control that must
/// stand apart from everything quiet around it, where [`softened`] is the
/// fill of a control in a row of equals. Barely held back from the surface,
/// so the pointer's step from here to [`lifted`] is a nudge, not a change.
pub(crate) fn solid(token: Token, into: Token) -> Color {
    /// How much of the surface the resting colour keeps, in percent.
    const TOWARD_SURFACE: u16 = 10;

    let hue = uze_theme::active().color(token);
    let surface = uze_theme::active().color(into);
    let mix = |from: u8, to: u8| {
        ((u16::from(from) * (100 - TOWARD_SURFACE) + u16::from(to) * TOWARD_SURFACE) / 100) as u8
    };
    Color::Rgb(
        mix(hue.0, surface.0),
        mix(hue.1, surface.1),
        mix(hue.2, surface.2),
    )
}

/// What an extension's `Icon` draws, and the cells it takes: one of the
/// host's resolves as every symbol does, from the active theme; one the
/// extension declares is the spelling of the glyph set the operator chose.
pub(crate) fn icon(glyph: &uze_extensions::view::IconGlyph) -> (String, u16) {
    use uze_extensions::view::IconGlyph;
    let symbol = |name: &str| match Symbol::from_name(name) {
        Some(symbol) => (self::glyph(symbol), width(symbol)),
        None => (String::new(), 0),
    };
    match glyph {
        IconGlyph::Host(name) => symbol(&format!("icon.{name}")),
        IconGlyph::Own(name) => symbol(name),
        IconGlyph::Declared {
            nerd,
            unicode,
            ascii,
        } => {
            let (drawn, cells) = match uze_theme::active().glyphs() {
                uze_theme::GlyphSet::Nerd => (nerd, 1),
                uze_theme::GlyphSet::Ascii => (ascii, ascii.len()),
                uze_theme::GlyphSet::Unicode => (
                    unicode,
                    unicode_width::UnicodeWidthStr::width(unicode.as_str()),
                ),
            };
            (drawn.clone(), u16::try_from(cells).unwrap_or(1))
        }
        IconGlyph::Unknown => (String::new(), 0),
    }
}

/// The ink that reads on `ground`: the theme's background on a light one,
/// its brightest text on a dark one. What a declared box's text takes on
/// its ground, so no pair of roles can be unreadable in some theme.
pub(crate) fn ink_on(ground: Color) -> Color {
    let light = match ground {
        Color::Rgb(red, green, blue) => uze_theme::Rgb(red, green, blue).is_light(),
        _ => false,
    };
    color(match light {
        true => Token::SurfaceBackground,
        false => Token::TextBright,
    })
}

/// The held-back form of a state's hue: what a status no click answers
/// wears, so the full hue is only ever worn by one a click answers. A
/// token with no held-back form is its own.
pub(crate) fn muted(token: Token) -> Token {
    match token {
        Token::StateSuccess => Token::StateSuccessMuted,
        Token::StateWarning => Token::StateWarningMuted,
        Token::StateDanger => Token::StateDangerMuted,
        Token::StatePublished => Token::StatePublishedMuted,
        Token::StateLanded => Token::StateLandedMuted,
        Token::StateInFlight => Token::StateInFlightMuted,
        other => other,
    }
}

/// A token's colour lifted toward the brightest text: the same meaning,
/// asked for. What a status that answers a click wears under the pointer,
/// so the hue that says the state stays and only its strength moves.
pub(crate) fn lifted(token: Token) -> Color {
    lifted_ink(color(token))
}

/// [`lifted`], for ink already drawn: what something clickable that names
/// no token of its own wears under the pointer, an extension's drawing
/// among them. Ink with no value of its own is the theme's text, lifted.
pub(crate) fn lifted_ink(ink: Color) -> Color {
    /// How far the hue travels toward the brightest text, in percent.
    const TOWARD_BRIGHT: u16 = 40;

    let Color::Rgb(red, green, blue) = ink else {
        return color(Token::TextBright);
    };
    let bright = uze_theme::active().color(Token::TextBright);
    let mix = |from: u8, to: u8| {
        ((u16::from(from) * (100 - TOWARD_BRIGHT) + u16::from(to) * TOWARD_BRIGHT) / 100) as u8
    };
    Color::Rgb(
        mix(red, bright.0),
        mix(green, bright.1),
        mix(blue, bright.2),
    )
}

/// A surface that carries a hue without becoming one.
///
/// Far lighter than [`softened`], which is a control at rest and has a
/// label of its own to stay behind — this one is read *through*, by every
/// word on it, so the moment it competes with them it has stopped being a
/// ground and started being a highlight.
pub(crate) fn tinted(token: Token, into: Token) -> Color {
    /// How much of the hue reaches the surface, out of 255. Barely: the
    /// row is read *through* this, so anything that registers as a colour
    /// of its own has stopped being a selection and started being a
    /// highlight.
    const HUE: u8 = 13;

    let hue = uze_theme::active().color(token);
    let surface = uze_theme::active().color(into);
    let blended = hue.over(surface, HUE);
    Color::Rgb(blended.0, blended.1, blended.2)
}

/// `color` with `share` percent of `into` mixed in.
pub(crate) fn faded_into(color: Color, into: Color, share: u16) -> Color {
    let (red, green, blue) = channels(color, Token::SurfaceBackground);
    let (to_red, to_green, to_blue) = channels(into, Token::SurfaceBackground);
    let mix =
        |from: u8, to: u8| ((u16::from(from) * (100 - share) + u16::from(to) * share) / 100) as u8;
    Color::Rgb(mix(red, to_red), mix(green, to_green), mix(blue, to_blue))
}

/// The channels behind a drawn colour — for the one operation that has to
/// do arithmetic on one rather than pass it through.
fn channels(color: Color, absent: Token) -> (u8, u8, u8) {
    let rgb = match color {
        Color::Rgb(red, green, blue) => return (red, green, blue),
        // A pane's own output is the only thing that reaches a buffer as an
        // index: the themed 16 the active theme answers for, and above them
        // the 240 entries no theme defines, which every terminal builds by
        // the same arithmetic (a 6×6×6 cube, then a 24-step grey ramp).
        Color::Indexed(index) => match uze_theme::active().ansi(index) {
            Some(rgb) => rgb,
            None if index >= 232 => {
                let level = 8 + (index - 232) * 10;
                uze_theme::Rgb(level, level, level)
            }
            None => {
                let step = |value: u8| if value == 0 { 0 } else { 55 + value * 40 };
                let cube = index - 16;
                uze_theme::Rgb(step(cube / 36), step((cube % 36) / 6), step(cube % 6))
            }
        },
        // Nothing was asked for, so the cell shows whatever the surface it
        // sits on shows — which is what `absent` names.
        _ => uze_theme::active().color(absent),
    };
    (rgb.0, rgb.1, rgb.2)
}

/// The token a colour came from, or `None` if nothing in the active theme
/// resolves to it.
///
/// For tests only, and deliberately so: a render assertion means "this row
/// is drawn as a warning", not "this row is `#e0b567`". Naming the meaning
/// is what lets those assertions survive a change of theme — and what makes
/// them say what they were always trying to say.
#[cfg(test)]
pub(crate) fn token_of(color: Color) -> Option<Token> {
    let Color::Rgb(red, green, blue) = color else {
        return None;
    };
    let theme = uze_theme::active();
    Token::ALL
        .iter()
        .find(|token| theme.color(**token) == uze_theme::Rgb(red, green, blue))
        .copied()
}

/// Runs `draw` in the bundled theme `name` on this thread alone, or in the
/// one in force when there is none of that name: what lets the inspector
/// show an extension's surface in another theme than the workspace's while the
/// rest of the frame keeps it.
pub(crate) fn drawn_in<R>(name: &str, draw: impl FnOnce() -> R) -> R {
    match uze_theme::builtin(name) {
        Some(theme) => uze_theme::with_active(theme.clone(), draw),
        None => draw(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_resolves_to_the_active_themes_colour() {
        let rgb = uze_theme::active().color(Token::Accent);
        assert_eq!(color(Token::Accent), Color::Rgb(rgb.0, rgb.1, rgb.2));
    }

    /// The list an extension names icons from and the glyphs the host keeps
    /// for them are two crates' that know nothing of each other.
    #[test]
    fn every_icon_an_extension_may_name_draws_in_every_glyph_set() {
        use uze_extensions::view::IconGlyph;
        for set in ["nerd", "unicode", "ascii"] {
            let mut layers = vec![uze_theme::default_file()];
            layers.extend(uze_theme::glyph_set_file(set));
            let identity = uze_theme::Identity::from_file(set, uze_theme::default_file());
            let theme = uze_theme::resolve_stack(&identity, &layers)
                .expect("the bundled set resolves")
                .theme;
            uze_theme::with_active(theme, || {
                for (name, _) in uze_contract::icons::ICONS {
                    let (drawn, cells) = icon(&IconGlyph::Host((*name).to_owned()));
                    assert!(!drawn.is_empty() && cells > 0, "`{name}` in {set}");
                }
            });
        }
        let kept = Symbol::ALL
            .iter()
            .filter_map(|symbol| symbol.to_string().strip_prefix("icon.").map(str::to_owned));
        for name in kept {
            assert!(
                uze_contract::icons::is_vocabulary(&name),
                "`{name}` has glyphs and no extension may name it"
            );
        }
    }

    #[test]
    fn a_colour_reports_the_meaning_it_came_from() {
        assert_eq!(
            token_of(color(Token::StateWarning)),
            Some(Token::StateWarning)
        );
        assert_eq!(token_of(Color::Rgb(1, 2, 3)), None);
        assert_eq!(token_of(Color::Reset), None);
    }

    #[test]
    fn a_scrimmed_colour_sits_between_what_it_was_and_the_backdrop() {
        let ground = uze_theme::active().color(Token::SurfaceBackground);
        let Color::Rgb(red, ..) = scrimmed(color(Token::TextBright), Token::TextPrimary) else {
            panic!("a scrimmed colour is a resolved one");
        };
        let Color::Rgb(was, ..) = color(Token::TextBright) else {
            unreachable!("a token always resolves")
        };
        assert!(
            red.abs_diff(ground.0) < was.abs_diff(ground.0),
            "it moved toward the backdrop"
        );
        assert_ne!(red, ground.0, "and stopped short of it");
    }

    #[test]
    fn scrimming_darkens_rather_than_lifts() {
        // The backdrop recedes into the dark it already is: what is drawn
        // over it moves toward the background, and the empty screen stays.
        let ground = color(Token::SurfaceBackground);
        assert_eq!(scrimmed(ground, Token::SurfaceBackground), ground);
        assert_eq!(
            scrimmed(Color::Reset, Token::SurfaceBackground),
            ground,
            "a cell that named no colour is read as the surface it sits on"
        );
        let Color::Rgb(raised, ..) = color(Token::SurfaceRaised) else {
            unreachable!("a token always resolves")
        };
        let Color::Rgb(scrimmed_raised, ..) =
            scrimmed(color(Token::SurfaceRaised), Token::SurfaceBackground)
        else {
            panic!("a scrimmed colour is a resolved one");
        };
        assert!(scrimmed_raised < raised, "a lighter ground darkens");
    }

    #[test]
    fn a_scrimmed_pane_colour_is_resolved_before_it_is_blended() {
        // A pane's own output is the one thing that reaches the buffer as
        // an index. Blending needs channels, so the extended entries no
        // theme defines are built here by the arithmetic every terminal
        // uses — an index left unresolved would be the one thing on screen
        // that did not recede.
        assert!(matches!(
            scrimmed(Color::Indexed(208), Token::TextPrimary),
            Color::Rgb(..)
        ));
        assert!(matches!(
            scrimmed(Color::Indexed(240), Token::TextPrimary),
            Color::Rgb(..)
        ));
    }

    #[test]
    fn a_symbols_width_comes_from_the_theme_not_the_glyph_at_the_call_site() {
        assert_eq!(width(Symbol::StatusIdle), 1);
        assert_eq!(width(Symbol::TreeLast), 2);
        assert_eq!(width(Symbol::HintSeparator), 3);
    }
}
