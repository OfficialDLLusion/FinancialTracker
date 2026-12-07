// ============================================================================
// A Project by Studio DLLusion (https://www.dllusion.com)
// Required Notice: Copyright (c) 2026 DLLusion (https://www.dllusion.com) / .keng (https://www.youtube.com/channel/UC4IqXVd9iyJKWGw0u-aQWBg)
//
// Created for the free community, against corporate exploitation.
// Studio name "DLLusion", website "www.dllusion.com", author name ".keng"
// and the official YouTube channel link must remain intact and unaltered
// in all copies and derivative works.
// ============================================================================

//! Gesperrt zeigt FiT ein kleines Fenster, nach dem Entsperren das große App-Fenster.

use std::sync::Mutex;

use tauri::{LogicalSize, PhysicalPosition, PhysicalSize, Window};

/// Muss zur Startgröße in `tauri.conf.json` passen.
const LOCK_SIZE: LogicalSize<f64> = LogicalSize::new(460.0, 560.0);
const APP_SIZE: LogicalSize<f64> = LogicalSize::new(1280.0, 820.0);
const APP_MIN_SIZE: LogicalSize<f64> = LogicalSize::new(1024.0, 680.0);

/// Rechteck in physischen Pixeln.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl Area {
    fn center(&self) -> (i32, i32) {
        (
            self.x + (self.width / 2) as i32,
            self.y + (self.height / 2) as i32,
        )
    }

    fn contains(&self, (x, y): (i32, i32)) -> bool {
        x >= self.x
            && y >= self.y
            && x < self.x + self.width as i32
            && y < self.y + self.height as i32
    }

    /// Rechteck der Größe `size` um `center`, vollständig innerhalb von `self`.
    fn place(&self, (cx, cy): (i32, i32), size: PhysicalSize<u32>) -> Area {
        let width = size.width.min(self.width);
        let height = size.height.min(self.height);
        Area {
            x: (cx - (width / 2) as i32).clamp(self.x, self.x + (self.width - width) as i32),
            y: (cy - (height / 2) as i32).clamp(self.y, self.y + (self.height - height) as i32),
            width,
            height,
        }
    }
}

/// Lage des App-Fensters vor dem Sperren.
#[derive(Clone, Copy)]
struct AppPlacement {
    area: Area,
    maximized: bool,
    /// Wohin das Sperrfenster gesetzt wurde, um ein späteres Verschieben zu erkennen.
    lock_position: PhysicalPosition<i32>,
}

struct State {
    wants_lock: bool,
    shows_lock: bool,
    app: Option<AppPlacement>,
}

pub struct LockWindow(Mutex<State>);

impl Default for LockWindow {
    fn default() -> Self {
        // Das Fenster wird in Sperrgröße erzeugt.
        Self(Mutex::new(State {
            wants_lock: true,
            shows_lock: true,
            app: None,
        }))
    }
}

impl LockWindow {
    pub fn set_locked(&self, window: &Window, locked: bool) {
        if let Ok(mut state) = self.0.lock() {
            state.wants_lock = locked;
            let _ = apply(window, &mut state);
        }
    }

    /// Holt eine aufgeschobene Größenänderung nach. `try_lock`, weil eine laufende
    /// Größenänderung selbst wieder Fensterereignisse auslöst.
    pub fn catch_up(&self, window: &Window) {
        if let Ok(mut state) = self.0.try_lock() {
            let _ = apply(window, &mut state);
        }
    }
}

fn apply(window: &Window, state: &mut State) -> tauri::Result<()> {
    if state.wants_lock == state.shows_lock {
        return Ok(());
    }
    if state.wants_lock {
        let maximized = window.is_maximized()?;
        // Minimiert gibt es nichts zu verkleinern, und ein maximiertes Fenster würde sich
        // beim Verkleinern ungefragt vor andere Programme drängen. Beides wartet.
        if window.is_minimized()? || (maximized && !window.is_focused()?) {
            return Ok(());
        }
        if maximized {
            window.unmaximize()?;
        }
        let area = window_area(window)?;
        window.set_min_size(None::<LogicalSize<f64>>)?;
        window.set_resizable(false)?;
        let lock = usable_area(window)?.place(area.center(), to_physical(window, LOCK_SIZE)?);
        move_to(window, lock)?;
        state.app = Some(AppPlacement {
            area,
            maximized,
            lock_position: window.outer_position()?,
        });
    } else {
        let target = app_target(window, state.app)?;
        move_to(window, target)?;
        window.set_resizable(true)?;
        window.set_min_size(Some(APP_MIN_SIZE))?;
        if state.app.is_some_and(|app| app.maximized) {
            window.maximize()?;
        }
    }
    state.shows_lock = state.wants_lock;
    Ok(())
}

/// Alte Lage des App-Fensters. Wurde das Sperrfenster verschoben, wandert es mit.
fn app_target(window: &Window, app: Option<AppPlacement>) -> tauri::Result<Area> {
    let usable = usable_area(window)?;
    let Some(app) = app else {
        let center = window_area(window)?.center();
        return Ok(usable.place(center, to_physical(window, APP_SIZE)?));
    };
    let now = window.outer_position()?;
    let (dx, dy) = (now.x - app.lock_position.x, now.y - app.lock_position.y);
    let (cx, cy) = app.area.center();
    let visible = window
        .available_monitors()?
        .iter()
        .any(|monitor| work_area(monitor).contains((cx, cy)));
    if dx == 0 && dy == 0 && visible {
        return Ok(app.area);
    }
    let size = PhysicalSize::new(app.area.width, app.area.height);
    Ok(usable.place((cx + dx, cy + dy), size))
}

fn move_to(window: &Window, area: Area) -> tauri::Result<()> {
    window.set_position(PhysicalPosition::new(area.x, area.y))?;
    window.set_size(PhysicalSize::new(area.width, area.height))
}

fn window_area(window: &Window) -> tauri::Result<Area> {
    let position = window.outer_position()?;
    let size = window.inner_size()?;
    Ok(Area {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

fn work_area(monitor: &tauri::Monitor) -> Area {
    let area = monitor.work_area();
    Area {
        x: area.position.x,
        y: area.position.y,
        width: area.size.width,
        height: area.size.height,
    }
}

/// Bildschirmfläche ohne Taskleiste, auf der das Fenster gerade liegt.
fn usable_area(window: &Window) -> tauri::Result<Area> {
    let monitor = match window.current_monitor()? {
        Some(monitor) => Some(monitor),
        None => window.primary_monitor()?,
    };
    match monitor {
        Some(monitor) => Ok(work_area(&monitor)),
        None => window_area(window),
    }
}

fn to_physical(window: &Window, size: LogicalSize<f64>) -> tauri::Result<PhysicalSize<u32>> {
    Ok(size.to_physical(window.scale_factor()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area {
        x: 0,
        y: 0,
        width: 1920,
        height: 1040,
    };

    #[test]
    fn places_around_center() {
        let area = SCREEN.place((960, 520), PhysicalSize::new(460, 570));
        assert_eq!((area.x, area.y), (730, 235));
        assert_eq!(area.center(), (960, 520));
    }

    #[test]
    fn stays_on_screen_at_the_edges() {
        let left = SCREEN.place((-300, 5000), PhysicalSize::new(1280, 820));
        assert_eq!((left.x, left.y), (0, 220));
        let right = SCREEN.place((5000, -300), PhysicalSize::new(1280, 820));
        assert_eq!((right.x, right.y), (640, 0));
    }

    #[test]
    fn shrinks_to_small_screens() {
        let small = Area {
            x: -1366,
            y: 0,
            width: 1366,
            height: 728,
        };
        let area = small.place((-683, 364), PhysicalSize::new(1280, 820));
        assert_eq!(
            area,
            Area {
                x: -1323,
                y: 0,
                width: 1280,
                height: 728
            }
        );
        assert!(small.contains(area.center()));
        assert!(!SCREEN.contains(area.center()));
    }
}
