use ardia_state::shortcuts::Platform;

use super::caption_buttons::Metrics;
use super::layout::ChromeLayout;
use super::layout::Rect;

pub fn pins_corner() -> bool {
    super::caption_buttons::platform() != Platform::Windows
}

pub fn corner(
    card: Rect,
    row: &ardia_theme::layout::toolbar::ToolbarRow,
    full_screen: bool,
    width: f32,
    inset: f32,
) -> Option<[f32; 2]> {
    if full_screen {
        return None;
    }
    if super::caption_buttons::platform() == Platform::Windows {
        Some([width - inset, inset + row.center])
    } else {
        Some([card.right(), card.y + row.center])
    }
}

pub fn center(
    platform: Platform,
    first: [f32; 2],
    first_light: [f32; 2],
    index: usize,
    m: &Metrics,
) -> [f32; 2] {
    if platform == Platform::Windows {
        [first[0] + index as f32 * m.pitch, first[1]]
    } else {
        [
            first_light[0] - m.lead + index as f32 * m.pitch,
            first_light[1],
        ]
    }
}

pub fn over_card(layout: &ChromeLayout, platform: Platform) -> bool {
    layout.caption_corner.is_some_and(|corner| {
        corner[0] <= layout.card.right() + 0.5
            && !(platform == Platform::Windows && layout.trailing && layout.peek.is_some())
    })
}

pub fn settings_buttons(
    window: &gpui::Window,
    settings: &ardia_state::settings::Settings,
    p: &crate::look::Palette,
) -> Vec<gpui::AnyElement> {
    let (window_width, _) = crate::scale::logical_size(window.viewport_size());
    let caption_inset = settings.page_frame_inset(window.is_fullscreen(), false);
    super::caption_buttons::caption_buttons(
        ardia_theme::layout::lights::SETTINGS_CENTER,
        window_width,
        caption_inset,
        p,
        super::caption_buttons::platform(),
        window.is_maximized(),
        super::caption_buttons::WindowFrame::of(window, window.is_fullscreen()),
        super::caption_buttons::removes_the_window(),
    )
}
