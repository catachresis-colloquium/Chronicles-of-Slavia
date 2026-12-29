// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jonathan D.A. Jewell (hyperpolymath) <j.d.a.jewell@open.ac.uk>

//! Scrolling for the context panel (CODE-6). The panel column is a fixed
//! 360 px; a long panel (Review's checkpoint list, Settings with large text)
//! used to run off the bottom with nothing to say so. Now the column clips,
//! the wheel and the keys move it, and a thin gold thumb beside it says how
//! much more there is. The nav gets the same treatment (large text at a
//! short window overflows it too). One place in the shell, so every panel
//! inherits it.
//!
//! The arithmetic lives in two plain functions so it is tested headless;
//! the systems only read Bevy's measured sizes and write them back.

use crate::menu::nav::CurrentPanel;
use crate::menu::shell::ContextPanelRoot;
use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

/// Pixels one wheel "line" moves the panel.
pub const LINE_PX: f32 = 40.0;
/// Pixels an arrow key moves the panel.
pub const ARROW_PX: f32 = 40.0;
/// Width of the track beside the panel.
pub const TRACK_PX: f32 = 4.0;
/// A thumb never shrinks below this, so a very long panel still shows one.
pub const MIN_THUMB_PX: f32 = 24.0;

/// A column that clips and scrolls: the nav and the context panel.
#[derive(Component)]
pub struct Scrollable;

/// The track beside a scrolling column, holding that column's entity.
/// Hidden while everything fits.
#[derive(Component)]
pub struct ScrollTrack(pub Entity);

/// The thumb inside a track.
#[derive(Component)]
pub struct ScrollThumb;

/// Spawns a column that scrolls: an outer row holding `inner` (made to
/// clip, scroll and know the pointer) and, beside it, the track and thumb.
/// `outer` carries the width, `dress` its border or background; `fill`
/// spawns the content. Returns the inner entity.
pub fn column(
    parent: &mut ChildSpawnerCommands,
    mut outer: Node,
    dress: impl Bundle,
    marker: impl Bundle,
    mut inner: Node,
    fill: impl FnOnce(&mut ChildSpawnerCommands),
) -> Entity {
    outer.min_height = Val::Px(0.0);
    outer.flex_direction = FlexDirection::Row;
    inner.flex_grow = 1.0;
    inner.min_width = Val::Px(0.0);
    inner.min_height = Val::Px(0.0);
    inner.overflow = Overflow::scroll_y();
    let mut id = Entity::PLACEHOLDER;
    parent.spawn((outer, dress)).with_children(|col| {
        id = col
            .spawn((
                marker,
                Scrollable,
                inner,
                ScrollPosition::default(),
                RelativeCursorPosition::default(),
            ))
            .with_children(fill)
            .id();
        col.spawn((
            ScrollTrack(id),
            Node {
                width: Val::Px(TRACK_PX),
                height: Val::Percent(100.0),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(crate::menu::theme::line()),
            Visibility::Hidden,
        ))
        .with_children(|track| {
            track.spawn((
                ScrollThumb,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(0.0),
                    width: Val::Percent(100.0),
                    height: Val::Px(MIN_THUMB_PX),
                    ..default()
                },
                BackgroundColor(crate::menu::theme::gold()),
            ));
        });
    });
    id
}

/// How far one wheel message moves the panel, in logical pixels, positive
/// meaning "further down the content". Wheel y is positive when the wheel
/// rolls away from the user, which every desktop reads as "scroll up".
pub fn wheel_delta(unit: MouseScrollUnit, y: f32) -> f32 {
    let px = match unit {
        MouseScrollUnit::Line => y * LINE_PX,
        MouseScrollUnit::Pixel => y,
    };
    -px
}

/// Thumb geometry for a viewport of `view` px showing `content` px of
/// content scrolled by `offset` px: `Some((top, height))` in track pixels,
/// or `None` when the content fits and no thumb should show.
pub fn thumb(view: f32, content: f32, offset: f32) -> Option<(f32, f32)> {
    if view <= 0.0 || view.is_nan() || content <= view + 0.5 {
        return None;
    }
    let height = (view * view / content).max(MIN_THUMB_PX).min(view);
    let travel = view - height;
    let max_offset = content - view;
    let top = (offset.clamp(0.0, max_offset) / max_offset) * travel;
    Some((top, height))
}

/// A fresh panel starts at the top.
pub fn reset(
    current: Res<CurrentPanel>,
    mut q: Query<&mut ScrollPosition, With<ContextPanelRoot>>,
) {
    if current.is_changed() {
        for mut pos in &mut q {
            pos.0.y = 0.0;
        }
    }
}

/// The wheel scrolls the column under the pointer; anywhere else on the
/// menu it scrolls the panel, which is where the long content lives.
#[allow(clippy::type_complexity)]
pub fn wheel(
    mut messages: MessageReader<MouseWheel>,
    mut q: Query<
        (
            &mut ScrollPosition,
            &RelativeCursorPosition,
            Has<ContextPanelRoot>,
        ),
        With<Scrollable>,
    >,
) {
    let delta: f32 = messages.read().map(|m| wheel_delta(m.unit, m.y)).sum();
    if delta == 0.0 {
        return;
    }
    let hovered = q.iter().any(|(_, cursor, _)| cursor.cursor_over());
    for (mut pos, cursor, is_panel) in &mut q {
        if cursor.cursor_over() || (!hovered && is_panel) {
            pos.0.y += delta;
        }
    }
}

/// Keys for anyone without a wheel (Adjust): arrows a step, PageUp and
/// PageDown a viewport, Home and End the whole way. The layout pass clamps
/// whatever lands out of range.
pub fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    mut q: Query<(&ComputedNode, &mut ScrollPosition), With<ContextPanelRoot>>,
) {
    for (node, mut pos) in &mut q {
        let view = node.size().y * node.inverse_scale_factor();
        let content = node.content_size().y * node.inverse_scale_factor();
        let page = (view - LINE_PX).max(LINE_PX);
        let mut y = pos.0.y;
        if keys.just_pressed(KeyCode::ArrowDown) {
            y += ARROW_PX;
        }
        if keys.just_pressed(KeyCode::ArrowUp) {
            y -= ARROW_PX;
        }
        if keys.just_pressed(KeyCode::PageDown) {
            y += page;
        }
        if keys.just_pressed(KeyCode::PageUp) {
            y -= page;
        }
        if keys.just_pressed(KeyCode::Home) {
            y = 0.0;
        }
        if keys.just_pressed(KeyCode::End) {
            y = (content - view).max(0.0);
        }
        if y != pos.0.y {
            pos.0.y = y;
        }
    }
}

/// Reads what the layout pass measured and draws the thumb from it. Runs
/// every frame; the numbers are a few floats and the writes are skipped when
/// nothing changed.
#[allow(clippy::type_complexity)]
pub fn draw_thumb(
    columns: Query<&ComputedNode, With<Scrollable>>,
    mut tracks: Query<(&ScrollTrack, &mut Visibility, &Children)>,
    mut thumbs: Query<&mut Node, With<ScrollThumb>>,
) {
    for (track, mut vis, kids) in &mut tracks {
        let Ok(node) = columns.get(track.0) else {
            continue;
        };
        let k = node.inverse_scale_factor();
        let geometry = thumb(
            node.size().y * k,
            node.content_size().y * k,
            node.scroll_position.y * k,
        );
        let want = if geometry.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
        if *vis != want {
            *vis = want;
        }
        let Some((top, height)) = geometry else {
            continue;
        };
        for kid in kids.iter() {
            if let Ok(mut node) = thumbs.get_mut(kid) {
                let (t, h) = (Val::Px(top), Val::Px(height));
                if node.top != t || node.height != h {
                    node.top = t;
                    node.height = h;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_up_on_the_wheel_moves_the_content_up_by_one_line() {
        assert_eq!(wheel_delta(MouseScrollUnit::Line, 1.0), -LINE_PX);
        assert_eq!(wheel_delta(MouseScrollUnit::Line, -2.0), 2.0 * LINE_PX);
        assert_eq!(wheel_delta(MouseScrollUnit::Pixel, -15.0), 15.0);
    }

    #[test]
    fn content_that_fits_draws_no_thumb() {
        assert_eq!(thumb(500.0, 300.0, 0.0), None);
        assert_eq!(thumb(500.0, 500.0, 0.0), None);
        assert_eq!(thumb(0.0, 500.0, 0.0), None);
    }

    #[test]
    fn the_thumb_is_the_visible_share_and_sits_where_the_offset_is() {
        // Half the content shows: the thumb is half the track.
        let (top, height) = thumb(400.0, 800.0, 0.0).unwrap();
        assert_eq!((top, height), (0.0, 200.0));
        // Scrolled to the end: the thumb touches the bottom.
        let (top, height) = thumb(400.0, 800.0, 400.0).unwrap();
        assert_eq!(top + height, 400.0);
        // Halfway: halfway.
        let (top, _) = thumb(400.0, 800.0, 200.0).unwrap();
        assert_eq!(top, 100.0);
    }

    #[test]
    fn a_very_long_panel_keeps_a_graspable_thumb_inside_the_track() {
        let (top, height) = thumb(400.0, 40_000.0, 40_000.0).unwrap();
        assert_eq!(height, MIN_THUMB_PX);
        assert_eq!(top + height, 400.0);
        // An offset beyond the end is clamped, never past the track.
        let (top, height) = thumb(400.0, 800.0, 10_000.0).unwrap();
        assert_eq!(top + height, 400.0);
    }
}
