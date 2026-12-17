//! Buttons that open a web page in a new tab.
//!
//! Browsers only allow that while they handle the click, tap or key press itself, and systems run
//! after it. So the browser's own events open the pages, and a system only tells where they are.

use std::cell::{Cell, RefCell};

use bevy::{input_focus::InputFocus, prelude::*, ui::UiSystems, window::PrimaryWindow};
use web_sys::{
    wasm_bindgen::{convert::FromWasmAbi, prelude::Closure, JsCast},
    KeyboardEvent, PointerEvent,
};

pub fn links_plugin(app: &mut App) {
    listen("pointerdown", |event: PointerEvent| {
        PRESSED.set(page_at(&event));
    });
    listen("pointerup", |event: PointerEvent| {
        let pressed = PRESSED.take();
        if pressed == page_at(&event) {
            open(pressed);
        }
    });
    listen("keydown", |event: KeyboardEvent| {
        if !event.repeat() && ["Enter", " "].contains(&event.key().as_str()) {
            open(find_page(|place| place.selected));
        }
    });
    app.add_systems(PostUpdate, place_links.after(UiSystems::PostLayout));
}

/// The address of the page that a button opens.
#[derive(Component)]
pub struct Link(pub &'static str);

struct Place {
    page: &'static str,
    /// In the browser's pixels.
    area: Rect,
    selected: bool,
}

thread_local! {
    static PLACES: RefCell<Vec<Place>> = const { RefCell::new(Vec::new()) };
    static PRESSED: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// The browser's own events, before anything else on the page gets them.
pub fn listen<E: FromWasmAbi + 'static>(event: &str, react: impl Fn(E) + 'static) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let react = Closure::<dyn Fn(E)>::new(react);
    let function = react.as_ref().unchecked_ref();
    let _ = window.add_event_listener_with_callback_and_bool(event, function, true);
    react.forget();
}

fn find_page(matches: impl Fn(&Place) -> bool) -> Option<&'static str> {
    PLACES.with_borrow(|places| {
        let place = places.iter().find(|place| matches(place))?;
        Some(place.page)
    })
}

fn page_at(event: &PointerEvent) -> Option<&'static str> {
    let point = Vec2::new(event.client_x() as f32, event.client_y() as f32);
    find_page(|place| event.button() == 0 && place.area.contains(point))
}

fn open(page: Option<&str>) {
    if let (Some(page), Some(window)) = (page, web_sys::window()) {
        let _ = window.open_with_url_and_target_and_features(page, "_blank", "noopener");
    }
}

fn place_links(
    window: Single<&Window, With<PrimaryWindow>>,
    focus: Res<InputFocus>,
    links: Query<(Entity, &Link, &ComputedNode, &UiGlobalTransform)>,
) {
    let scale = window.scale_factor();
    let places = links.iter().map(|(entity, link, node, transform)| Place {
        page: link.0,
        area: Rect::from_center_size(transform.translation / scale, node.size() / scale),
        selected: focus.get() == Some(entity),
    });
    PLACES.set(places.collect());
}
