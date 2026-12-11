//! Panel de escena: sprite de lo que hay ahora mismo en la sala.

use ratatui::{layout::Rect, widgets::Block, Frame};

use crate::sprite::{self, PixelSprite};

use super::draw::truncate;

pub(super) fn render(f: &mut Frame, scene: &sprite::Scene, area: Rect) {
    let title = truncate(&scene.label, area.width.saturating_sub(3) as usize);
    let block = Block::bordered().title(format!(" {title} "));
    let inner = block.inner(area);
    f.render_widget(block, area);

    // Centrado y recortado al interior del panel.
    let w = scene.sprite.width().min(inner.width);
    let h = scene.sprite.rows().min(inner.height);
    if w == 0 || h == 0 {
        return;
    }
    let x = inner.x + (inner.width - w) / 2;
    let y = inner.y + (inner.height - h) / 2;
    f.render_widget(
        PixelSprite {
            sprite: scene.sprite,
            dim: scene.backdrop,
        },
        Rect::new(x, y, w, h),
    );
}
