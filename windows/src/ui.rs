//! CPUI renders the content. Win32 owns the native handles and presents the snapshots.
use cpui_render::{Color, Frame, Renderer, Snapshot};
use std::cell::RefCell;

thread_local! {
    // Reuse the font system and glyph cache across every control on this UI thread.
    static RENDERER: RefCell<Option<Renderer>> = const { RefCell::new(None) };
}

pub fn draw(
    width: i32,
    height: i32,
    scale: f32,
    paint: impl FnMut(&mut Frame<'_>),
) -> Option<Snapshot> {
    if width <= 0 || height <= 0 {
        return None;
    }
    RENDERER.with_borrow_mut(|slot| {
        if slot.as_ref().is_none_or(|r| r.scale() != scale) {
            // draw_transparent allocates the actual surface at the requested size.
            *slot = Some(Renderer::offscreen(1., 1., scale, Color::hex(0)).ok()?);
        }
        Some(
            slot.as_mut()?
                .draw_transparent(width as f32 / scale, height as f32 / scale, paint),
        )
    })
}
