//! Sizes of the gallery's own chrome: swatches, samples and frames that
//! only exist to show the design system. The app never uses these.

/// The column every page sits in.
pub const PAGE_WIDTH: f32 = 1080.0;
/// A screen mock framed as an app window.
pub const WINDOW_HEIGHT: f32 = 760.0;
/// Colour swatches and shape samples.
pub const SWATCH_HEIGHT: f32 = 64.0;
pub const ANSI_SWATCH_HEIGHT: f32 = 36.0;
pub const SHAPE_WIDTH: f32 = 88.0;
/// Name column of the type scale.
pub const SPEC_WIDTH: f32 = 180.0;
/// Spacing scale: the token name, then a bar as long as the token.
pub const SCALE_LABEL_WIDTH: f32 = 60.0;
pub const SCALE_BAR_HEIGHT: f32 = 14.0;
/// Each spacing pixel is drawn this many times longer, so small steps
/// stay visible.
pub const SCALE_BAR_ZOOM: f32 = 4.0;
/// Demos that should not stretch (a stack of buttons).
pub const NARROW_DEMO_WIDTH: f32 = 360.0;
/// A scrolling list demo.
pub const LIST_DEMO_HEIGHT: f32 = 300.0;
/// A terminal sample with a few lines of output.
pub const TERMINAL_SAMPLE_HEIGHT: f32 = 200.0;
/// A two-line font or spacing sample.
pub const FONT_SAMPLE_HEIGHT: f32 = 96.0;
/// Line heights compared on the Terminal look page.
pub const LINE_HEIGHTS: [f32; 3] = [1.1, 1.3, 1.5];

/// Icon cells per row on the Icons page.
pub const ICON_COLUMNS: usize = 8;

/// How much of a page an off-screen page sheet shows: tall enough for
/// the longest page.
pub const SHEET_HEIGHT: f32 = 2400.0;

/// The gallery window's default size.
pub const WINDOW_SIZE: (f32, f32) = (1600.0, 1000.0);

/// Scheme swatches per row on the terminal page.
pub const SWATCH_COLUMNS: usize = 6;
/// The session side panel demos.
pub const SIDE_PANEL_DEMO_HEIGHT: f32 = 720.0;

/// Brand study: one step of a colour ramp.
pub const RAMP_CHIP: f32 = 18.0;
/// Brand study: the terminal cursor block.
pub const CURSOR_WIDTH: f32 = 8.0;
/// Brand study: the selected sidebar row.
pub const NAV_DEMO_WIDTH: f32 = 110.0;
/// Brand study: the selected host card.
pub const CARD_DEMO_WIDTH: f32 = 170.0;

/// The box a locked safe is shown in on the navigation page.
pub const LOCKED_DEMO_HEIGHT: f32 = 440.0;

/// The box the side pane forms are shown in on the Forms page.
pub const FORM_DEMO_HEIGHT: f32 = 520.0;
/// A window behind the dialog demos: wide enough for the centred dialog.
pub const DIALOG_DEMO: iced::Size = iced::Size::new(1040.0, 680.0);
/// A narrow window: the dialog becomes a sheet.
pub const DIALOG_DEMO_NARROW: iced::Size = iced::Size::new(720.0, 560.0);
