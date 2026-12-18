//! Every screen has its own address, such as `#/settings` or `#/play/123456`. So the browser's back
//! and forward buttons work, a refresh stays where it was, and every screen can be linked to.
//! Everything is after the `#`, because the website is a single page.

use bevy::prelude::*;

use crate::{
    game::{
        bot::list::{find_bot, strongest, ListedBot},
        go_home,
        puzzle::{is_out, today},
        replay::Playback,
        session::{map_name, Mode, Session},
        squaregg::{PuzzleId, MAPS},
        versus::CurrentRoom,
    },
    menu::{number::Number, watch_bot::BotRound, MenuState},
    skin_choice::{find_skin, OWN},
    SystemState,
};

pub fn route_plugin(app: &mut App) {
    address::listen();
    app.insert_resource(OpenRoute(Some(address::read())))
        .init_resource::<Shown>()
        .add_systems(Update, (show_route, follow_address).chain());
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Route {
    Menu,
    HowToPlay,
    /// With the number that is filled in.
    Maps(Option<u32>),
    Play(u32),
    /// To choose a bot that plays this map.
    Bots(u32),
    /// This one plays it.
    Bot(u32, &'static ListedBot),
    Puzzles,
    Puzzle(PuzzleId),
    /// With the number of the room.
    Versus(Option<u32>),
    Replays,
    /// Recordings are only on this device, so a link to one can't open it.
    Replay,
    /// With the one to put on, when it's a link to one.
    Skins(Option<&'static str>),
    OwnSkin,
    Settings,
    Appearance,
    Controls,
    About,
}

impl Route {
    /// What comes after the website's own address.
    pub fn path(self) -> String {
        match self {
            Route::Menu => String::new(),
            Route::HowToPlay => "#/how-to-play".to_string(),
            Route::Maps(None) => "#/maps".to_string(),
            Route::Maps(Some(map)) => format!("#/maps/{}", map_name(map)),
            Route::Play(map) => format!("#/play/{}", map_name(map)),
            Route::Bots(map) => format!("#/maps/{}/bots", map_name(map)),
            // from before there were others
            Route::Bot(map, bot) if bot == strongest() => format!("#/maps/{}/bot", map_name(map)),
            Route::Bot(map, bot) => format!("#/maps/{}/bot/{}", map_name(map), bot.id),
            Route::Puzzles => "#/puzzles".to_string(),
            Route::Puzzle(id) => format!("#/puzzles/{}", id.path()),
            Route::Versus(None) => "#/versus".to_string(),
            Route::Versus(Some(room)) => format!("#/versus/{}", map_name(room)),
            Route::Replays => "#/replays".to_string(),
            Route::Replay => "#/replays/watch".to_string(),
            Route::Skins(None) => "#/skins".to_string(),
            Route::Skins(Some(skin)) => format!("#/skins/{skin}"),
            Route::OwnSkin => format!("#/skins/{OWN}"),
            Route::Settings => "#/settings".to_string(),
            Route::Appearance => "#/settings/appearance".to_string(),
            Route::Controls => "#/settings/controls".to_string(),
            Route::About => "#/about".to_string(),
        }
    }

    /// Links that don't lead anywhere open the menu.
    fn parse(query: &str, hash: &str) -> Self {
        let map = |number: &str| number.parse().ok().filter(|map| *map < MAPS);

        let path = hash.trim_start_matches('#').trim_matches('/');
        let mut parts = path.split('/');
        match parts.next().unwrap_or_default() {
            "how-to-play" => Route::HowToPlay,
            "maps" => match (parts.next().and_then(map), parts.next()) {
                (Some(map), Some("bots")) => Route::Bots(map),
                (Some(map), Some("bot")) => match parts.next().map(find_bot) {
                    None => Route::Bot(map, strongest()),
                    Some(Some(bot)) => Route::Bot(map, bot),
                    Some(None) => Route::Bots(map),
                },
                (map, _) => Route::Maps(map),
            },
            "play" => parts
                .next()
                .and_then(map)
                .map_or(Route::Maps(None), Route::Play),
            "puzzles" => {
                let puzzle = match path.strip_prefix("puzzles/").unwrap_or_default() {
                    // for a link that always leads to the one of today
                    "daily" => Some(PuzzleId::Daily(today())),
                    path => PuzzleId::from_path(path).filter(|id| is_out(*id)),
                };
                puzzle.map_or(Route::Puzzles, Route::Puzzle)
            }
            // it was called co-op before, and links to rooms were shared
            "versus" | "co-op" => Route::Versus(parts.next().and_then(map)),
            "replays" if parts.next().is_some() => Route::Replay,
            "replays" => Route::Replays,
            "skins" => match parts.next() {
                Some(OWN) => Route::OwnSkin,
                skin => Route::Skins(skin.and_then(find_skin).map(|skin| skin.id)),
            },
            "settings" => match parts.next() {
                Some("appearance") => Route::Appearance,
                Some("controls") => Route::Controls,
                _ => Route::Settings,
            },
            "about" => Route::About,
            _ => query
                // how links to a map looked at first
                .trim_start_matches('?')
                .split('&')
                .find_map(|parameter| parameter.strip_prefix("map=").and_then(map))
                .map_or(Route::Menu, |map| Route::Maps(Some(map))),
        }
    }
}

/// Where a link leads to. The menu goes there as soon as it's ready.
#[derive(Resource)]
pub struct OpenRoute(pub Option<Route>);

#[derive(Resource, Default)]
struct Shown {
    route: Option<Route>,
    /// The browser went here itself, so it already has an entry in its history.
    followed: bool,
}

fn show_route(
    system_state: Res<State<SystemState>>,
    next_system_state: Res<NextState<SystemState>>,
    menu_state: Res<State<MenuState>>,
    next_menu_state: Res<NextState<MenuState>>,
    session: Res<Session>,
    playback: Res<Playback>,
    bot_round: Option<Res<BotRound>>,
    number: Query<&Number>,
    room: Res<CurrentRoom>,
    mut shown: ResMut<Shown>,
) {
    let on_the_way = !matches!(*next_system_state, NextState::Unchanged)
        || !matches!(*next_menu_state, NextState::Unchanged);
    if on_the_way {
        return;
    }

    let route = match system_state.get() {
        SystemState::Game => match session.mode {
            Mode::Solo => Route::Play(session.round.map),
            Mode::Puzzle(id) => Route::Puzzle(id),
            Mode::Versus => Route::Versus(room.number()),
            Mode::Replay(_) => match playback.only_bot() {
                Some(bot) => Route::Bot(session.round.map, bot),
                None => Route::Replay,
            },
        },
        SystemState::Menu => match menu_state.get() {
            MenuState::Main => Route::Menu,
            MenuState::HowToPlay => Route::HowToPlay,
            MenuState::Maps => Route::Maps(number.iter().find_map(Number::get)),
            MenuState::Bots => match bot_round {
                Some(round) => Route::Bots(round.map),
                None => return,
            },
            MenuState::WatchBot => match bot_round {
                Some(round) => Route::Bot(round.map, round.bot),
                None => return,
            },
            MenuState::Puzzles => Route::Puzzles,
            MenuState::Versus | MenuState::Rooms => Route::Versus(room.number()),
            MenuState::Replays => Route::Replays,
            // going back to it later shouldn't put on the one from before
            MenuState::Skins => Route::Skins(None),
            MenuState::OwnSkin => Route::OwnSkin,
            MenuState::Settings => Route::Settings,
            MenuState::Appearance => Route::Appearance,
            MenuState::Controls => Route::Controls,
            MenuState::About => Route::About,
            MenuState::InRound | MenuState::Disabled => return,
        },
    };

    let followed = std::mem::take(&mut shown.bypass_change_detection().followed);
    if shown.route == Some(route) {
        return;
    }
    // typing a number shouldn't take as many steps back, and a room is only known after a moment
    let same_screen = matches!(
        (shown.route, route),
        (Some(Route::Maps(_)), Route::Maps(_)) | (Some(Route::Versus(_)), Route::Versus(_))
    );
    address::write(
        &route.path(),
        followed || same_screen || shown.route.is_none(),
    );
    shown.route = Some(route);
}

/// For the back and forward buttons, and for addresses that are changed by hand.
fn follow_address(mut commands: Commands, mut shown: ResMut<Shown>, mut open: ResMut<OpenRoute>) {
    if !address::changed() {
        return;
    }
    let route = address::read();
    if shown.route != Some(route) {
        open.0 = Some(route);
        shown.followed = true;
        // it's written again, in case the route ends up somewhere else
        shown.route = None;
        commands.run_system_cached(go_home);
    }
}

#[cfg(target_arch = "wasm32")]
mod address {
    use std::sync::atomic::{AtomicBool, Ordering};

    use web_sys::wasm_bindgen::{closure::Closure, JsCast, JsValue};

    use super::Route;

    static CHANGED: AtomicBool = AtomicBool::new(false);

    pub fn listen() {
        let Some(window) = web_sys::window() else {
            return;
        };
        let on_change = Closure::<dyn FnMut()>::new(|| CHANGED.store(true, Ordering::Relaxed));
        let _ =
            window.add_event_listener_with_callback("popstate", on_change.as_ref().unchecked_ref());
        // it's needed for as long as the page is open
        on_change.forget();
    }

    pub fn changed() -> bool {
        CHANGED.swap(false, Ordering::Relaxed)
    }

    pub fn read() -> Route {
        let Some(window) = web_sys::window() else {
            return Route::Menu;
        };
        let location = window.location();
        Route::parse(
            &location.search().unwrap_or_default(),
            &location.hash().unwrap_or_default(),
        )
    }

    pub fn write(path: &str, replace: bool) {
        let Some(window) = web_sys::window() else {
            return;
        };
        let (Ok(history), Ok(page)) = (window.history(), window.location().pathname()) else {
            return;
        };
        let address = Some(format!("{page}{path}"));
        // browsers refuse this when there are far too many, and then it just stays as it was
        let _ = match replace {
            true => history.replace_state_with_url(&JsValue::NULL, "", address.as_deref()),
            false => history.push_state_with_url(&JsValue::NULL, "", address.as_deref()),
        };
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod address {
    use super::Route;

    pub fn listen() {}

    pub fn changed() -> bool {
        false
    }

    pub fn read() -> Route {
        Route::Menu
    }

    pub fn write(_path: &str, _replace: bool) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::squaregg::Kind;

    #[test]
    fn every_address_leads_back_to_its_screen() {
        for route in [
            Route::Menu,
            Route::HowToPlay,
            Route::Maps(None),
            Route::Maps(Some(42)),
            Route::Play(123_456),
            Route::Bots(123_456),
            Route::Bot(123_456, strongest()),
            Route::Bot(123_456, find_bot("combo-bot").unwrap()),
            Route::Puzzles,
            Route::Puzzle(PuzzleId::picked(Kind::Sparse, 3).unwrap()),
            Route::Puzzle(PuzzleId::Daily(20_804)),
            Route::Puzzle(PuzzleId::Random(42)),
            Route::Versus(None),
            Route::Versus(Some(4217)),
            Route::Replays,
            Route::Replay,
            Route::Skins(None),
            Route::Skins(Some("natural")),
            Route::OwnSkin,
            Route::Settings,
            Route::Appearance,
            Route::Controls,
            Route::About,
        ] {
            assert_eq!(Route::parse("", &route.path()), route);
        }
        assert_eq!(Route::Play(42).path(), "#/play/000042");
    }

    #[test]
    fn the_daily_puzzle_has_an_address_that_stays() {
        let today = Route::Puzzle(PuzzleId::Daily(today()));
        assert_eq!(Route::parse("", "#/puzzles/daily"), today);
    }

    #[test]
    fn a_link_to_a_bot_names_it_unless_it_is_the_strongest() {
        let route = |hash| Route::parse("", hash);
        let area_bot = find_bot("area-bot").unwrap();
        let named = Route::Bot(42, area_bot);
        assert_eq!(named.path(), "#/maps/000042/bot/area-bot");
        assert_eq!(Route::Bot(42, strongest()).path(), "#/maps/000042/bot");
        assert_eq!(route("#/maps/42/bot/squaregg-bot"), route("#/maps/42/bot"));
        // the others are there to choose from
        assert_eq!(route("#/maps/42/bot/scrambled-bot"), Route::Bots(42));
    }

    #[test]
    fn links_to_co_op_rooms_open_the_same_room_in_versus() {
        assert_eq!(
            Route::parse("", "#/co-op/004217"),
            Route::Versus(Some(4217))
        );
        assert_eq!(Route::parse("", "#/co-op"), Route::Versus(None));
    }

    #[test]
    fn older_links_still_open_their_map() {
        let map = |query| Route::parse(query, "");
        assert_eq!(map("?map=004213"), Route::Maps(Some(4213)));
        assert_eq!(map("?utm_source=chat&map=7"), Route::Maps(Some(7)));
        assert_eq!(map("?map=1000000"), Route::Menu);
        assert_eq!(map("?map=egg"), Route::Menu);
    }

    #[test]
    fn broken_links_open_something_close() {
        assert_eq!(Route::parse("", "#/play/egg"), Route::Maps(None));
        assert_eq!(Route::parse("", "#/maps/1000000"), Route::Maps(None));
        assert_eq!(Route::parse("", "#/maps/egg/bot"), Route::Maps(None));
        assert_eq!(Route::parse("", "#/puzzles/sparse/0"), Route::Puzzles);
        assert_eq!(Route::parse("", "#/puzzles/dense/1000"), Route::Puzzles);
        assert_eq!(Route::parse("", "#/puzzles/fluffy/1"), Route::Puzzles);
        assert_eq!(
            Route::parse("", "#/puzzles/daily/9999-01-01"),
            Route::Puzzles
        );
        assert_eq!(Route::parse("", "#/versus/egg"), Route::Versus(None));
        assert_eq!(Route::parse("", "#/skins/scrambled"), Route::Skins(None));
        assert_eq!(Route::parse("", "#/omelette"), Route::Menu);
        assert_eq!(Route::parse("", "#/settings/"), Route::Settings);
        assert_eq!(Route::parse("", "#/settings/egg"), Route::Settings);
    }
}
