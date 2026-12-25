//! Mini mode: the window becomes small, stays above other windows and sits in the corner of its screen. Leaving it puts the
//! window back where it was.

use std::sync::Mutex;

use tauri::{AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize};

use crate::player::Player;
use crate::services_hub::MAIN;
use crate::{locked, note};

/// Logical pixels: a 16:9 picture under the 40 px bar.
const SIZE: LogicalSize<f64> = LogicalSize::new(480.0, 310.0);
const SMALLEST: LogicalSize<f64> = LogicalSize::new(320.0, 220.0);
/// Equal to `minWidth` and `minHeight` in tauri.conf.json.
const NORMAL_SMALLEST: LogicalSize<f64> = LogicalSize::new(900.0, 560.0);
const MARGIN: f64 = 16.0;

struct Before {
    position: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    maximized: bool,
}

#[derive(Default)]
pub struct Mini(Mutex<Option<Before>>);

/// The corner of a work area, `margin` away from its edges.
fn corner(
    area: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    window: PhysicalSize<u32>,
    margin: i32,
) -> PhysicalPosition<i32> {
    let along = |start: i32, length: u32, own: u32| {
        start + (length.saturating_sub(own) as i32 - margin).max(0)
    };
    PhysicalPosition::new(
        along(area.x, size.width, window.width),
        along(area.y, size.height, window.height),
    )
}

impl Mini {
    pub fn set(&self, app: &AppHandle, on: bool) -> Result<(), String> {
        let mut before = locked(&self.0);
        if before.is_some() == on {
            return Ok(());
        }
        // A window with a service page in it is a `Window`, not a `WebviewWindow`.
        let window = app.get_window(MAIN).ok_or("the main window is missing")?;
        let text = |e: tauri::Error| e.to_string();
        if on {
            let saved = Before {
                maximized: window.is_maximized().map_err(text)?,
                position: window.outer_position().map_err(text)?,
                size: window.inner_size().map_err(text)?,
            };
            if window.is_fullscreen().map_err(text)? {
                window.set_fullscreen(false).map_err(text)?;
            }
            if saved.maximized {
                window.unmaximize().map_err(text)?;
            }
            window.set_min_size(Some(SMALLEST)).map_err(text)?;
            window.set_size(SIZE).map_err(text)?;
            if let Some(screen) = window.current_monitor().map_err(text)? {
                let scale = screen.scale_factor();
                let area = screen.work_area();
                window
                    .set_position(corner(
                        area.position,
                        area.size,
                        SIZE.to_physical(scale),
                        (MARGIN * scale) as i32,
                    ))
                    .map_err(text)?;
            }
            window.set_always_on_top(true).map_err(text)?;
            *before = Some(saved);
        } else if let Some(saved) = before.take() {
            window.set_always_on_top(false).map_err(text)?;
            window.set_min_size(Some(NORMAL_SMALLEST)).map_err(text)?;
            window.set_size(saved.size).map_err(text)?;
            window.set_position(saved.position).map_err(text)?;
            if saved.maximized {
                window.maximize().map_err(text)?;
            }
        }
        // On the Mac the picture is in the player's own window, so that one stays above too.
        if let Some(player) = app.try_state::<Player>() {
            note("keep the player above", player.keep_above(on));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // rk-test: pure
    #[test]
    fn it_sits_in_the_corner_and_never_leaves_the_screen() {
        let window = PhysicalSize::new(480, 310);
        let at = |x, y, w, h| {
            corner(
                PhysicalPosition::new(x, y),
                PhysicalSize::new(w, h),
                window,
                16,
            )
        };
        assert_eq!(at(0, 0, 1920, 1040), PhysicalPosition::new(1424, 714));
        assert_eq!(at(-1920, 100, 1920, 1080), PhysicalPosition::new(-496, 854));
        assert_eq!(at(0, 0, 400, 300), PhysicalPosition::new(0, 0));
    }
}
