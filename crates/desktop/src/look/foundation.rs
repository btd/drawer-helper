//! Every colour, text style, distance, size and corner of the app, named by what it is for.

use gpui_kit::{Background, Fill, FontWeight, Hsla, Pixels, Rgba, Styled, px, rgb};

/// `0xRRGGBB`
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Colour(pub u32);

impl Colour {
    /// The lightness by which contrast is counted, from 0 to 1.
    fn light(self) -> f64 {
        let channel = |shift: u32| {
            let v = f64::from((self.0 >> shift) & 0xff) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    /// From 1 for the same lightness to 21 for black and white.
    pub fn contrast(self, other: Self) -> f64 {
        let (a, b) = (self.light(), other.light());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

impl From<Colour> for Rgba {
    fn from(colour: Colour) -> Self {
        rgb(colour.0)
    }
}

impl From<Colour> for Hsla {
    fn from(colour: Colour) -> Self {
        Rgba::from(colour).into()
    }
}

impl From<Colour> for Background {
    fn from(colour: Colour) -> Self {
        Rgba::from(colour).into()
    }
}

impl From<Colour> for Fill {
    fn from(colour: Colour) -> Self {
        Rgba::from(colour).into()
    }
}

/// The window behind all panels.
pub const GROUND: Colour = Colour(0x10_10_10);
/// Areas with content, and cards.
pub const PANEL: Colour = Colour(0x1c_1c_1c);
/// Normal buttons, and cards inside a panel.
pub const CONTROL: Colour = Colour(0x30_30_30);
/// What can be pressed, under the pointer.
pub const HOVER: Colour = Colour(0x3a_3a_3a);
/// The chosen row or value, and marks.
pub const SELECTED: Colour = Colour(0x45_45_45);
/// Where text is typed, and the track that holds choices.
pub const FIELD: Colour = Colour(0x0a_0a_0a);
/// Menus and messages above the content.
pub const OVER_ALL: Colour = Colour(0x2a_2a_2a);
/// What is read first, and the fill of the main button.
pub const TEXT: Colour = Colour(0xf0_f0_f0);
/// What explains or repeats.
pub const QUIET: Colour = Colour(0xb4_b4_b4);
/// Keyboard focus, and the ring around the current picture or card. The only one that is not grey.
pub const ACCENT: Colour = Colour(0x6c_b0_ff);
/// Around a colour that would disappear, and the handle of a scroll bar.
pub const EDGE: Colour = Colour(0x92_92_92);
/// Between groups inside a panel, where distance is not enough.
pub const LINE: Colour = Colour(0x30_30_30);

/// What something lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Ground,
    Panel,
    Control,
    Hover,
    Selected,
    Field,
    OverAll,
}

impl Surface {
    pub const ALL: [Self; 7] = [
        Self::Ground,
        Self::Panel,
        Self::Control,
        Self::Hover,
        Self::Selected,
        Self::Field,
        Self::OverAll,
    ];

    pub fn colour(self) -> Colour {
        match self {
            Self::Ground => GROUND,
            Self::Panel => PANEL,
            Self::Control => CONTROL,
            Self::Hover => HOVER,
            Self::Selected => SELECTED,
            Self::Field => FIELD,
            Self::OverAll => OVER_ALL,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// Name of the place or area, and the number of drops.
    Large,
    /// Names of groups, and names of paints in a recipe.
    Heading,
    Normal,
    /// Only secondary lines, such as manufacturer, range and type.
    Small,
}

impl Style {
    pub const ALL: [Self; 4] = [Self::Large, Self::Heading, Self::Normal, Self::Small];

    /// Size and height of a line.
    pub fn size(self) -> [f32; 2] {
        match self {
            Self::Large => [20.0, 26.0],
            Self::Heading => [16.0, 22.0],
            Self::Normal => [14.0, 20.0],
            Self::Small => [12.0, 16.0],
        }
    }

    pub fn weight(self) -> FontWeight {
        match self {
            Self::Large | Self::Heading => STRONG,
            Self::Normal | Self::Small => FontWeight::NORMAL,
        }
    }

    pub fn on<E: Styled>(self, element: E) -> E {
        let [size, line] = self.size();
        element
            .text_size(px(size))
            .line_height(px(line))
            .font_weight(self.weight())
    }
}

/// Of names in normal text.
pub const STRONG: FontWeight = FontWeight::SEMIBOLD;

/// Lines of text that belong together, and an icon to its text in small elements.
pub const TIGHT: Pixels = px(4.0);
/// Elements of one group, panels to each other, and an icon to its text.
pub const GROUP: Pixels = px(8.0);
/// Inside cards and buttons.
pub const INSIDE: Pixels = px(12.0);
/// Inside panels.
pub const AROUND: Pixels = px(16.0);
/// Between groups.
pub const APART: Pixels = px(24.0);

/// The least side of anything that can be pressed, with the ring of the focus.
pub const PRESS: Pixels = px(36.0);
/// The visible height of a button.
pub const FACE: Pixels = px(30.0);
/// Width of the ring of the focus, and of the one around the current picture or card.
pub const RING: Pixels = px(3.0);
/// Between those two rings, so that both can be seen at once.
pub const RING_GAP: Pixels = px(2.0);
/// Width of the edge of a colour, and of a line.
pub const THIN: Pixels = px(1.0);
pub const ROW: Pixels = px(56.0);
/// Of something that is there, but not used.
pub const DIMMED: f32 = 0.7;
pub const ICON: Pixels = px(16.0);
pub const COLOUR_LARGE: Pixels = px(120.0);
pub const COLOUR_MEDIUM: Pixels = px(80.0);
pub const COLOUR_SMALL: Pixels = px(44.0);
pub const DOT: Pixels = px(20.0);
/// Height of the picture of a project.
pub const CARD_PICTURE: Pixels = px(200.0);
pub const PREVIEW: Pixels = px(64.0);
/// Side of a small picture beside a text.
pub const THUMBNAIL: Pixels = px(120.0);
/// Side of a small picture that is switched on or off. Three lie side by side in a panel.
pub const TICK_CARD: Pixels = px(112.0);
/// Height of a picture that is above or below something.
pub const PICTURE_LOW: Pixels = px(420.0);
/// Plus and minus, which are pressed often, also with paint on the hands.
pub const SIGN: Pixels = px(44.0);
pub const SIDE_NARROW: Pixels = px(220.0);
pub const SIDE_WIDE: Pixels = px(400.0);
/// Widest column of text or fields.
pub const COLUMN: Pixels = px(640.0);
/// Least width of a card in a list.
pub const CARD: Pixels = px(280.0);
/// What a name keeps before other things move to the next line.
pub const NAME: Pixels = px(180.0);
/// Number of drops, so that the names of all paints of a mix start in one line.
pub const DROPS: Pixels = px(56.0);
/// Height of a field for several lines.
pub const TALL_FIELD: Pixels = px(120.0);
/// From this width on, panels lie side by side.
pub const WIDE: Pixels = px(1100.0);
pub const MIDDLE: Pixels = px(700.0);
/// Width of the smallest window.
pub const SMALLEST: Pixels = px(480.0);

/// Dots of colour, and marks.
pub const CORNER_SMALL: Pixels = px(4.0);
/// Buttons, fields, colours, previews and pictures.
pub const CORNER: Pixels = px(8.0);
/// Panels, cards, menus and messages.
pub const CORNER_LARGE: Pixels = px(12.0);
