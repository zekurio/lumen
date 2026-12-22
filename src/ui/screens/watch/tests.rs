use crate::model::{MediaVersionText, SubtitleTrackText};
use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::*;
use crate::model::fixtures::BREAKWATER;

const SIZE: (f32, f32) = (1280.0, 720.0);

/// The whole window on the player for `id`, opened from Home, with the app's poll and keys.
fn runtime(id: &str) -> Runtime<State> {
    let mut s = State::demo();
    s.go(Route::Player(id.to_owned()));
    let mut rt = Runtime::new(s, crate::ui::view, SIZE, Env::default());
    rt.poll = Some(crate::app::poll);
    rt.on_key = Some(crate::app::on_key);
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::NONE,
    });
    rt.frame(0.0);
}

fn typed(text: &str) -> Key {
    Key::Text(text.to_owned())
}

fn screen(rt: &Runtime<State>) -> &Screen {
    &rt.state.screens.watch
}

/// Lets `secs` pass on the window clock, a frame every tenth of a second.
fn wait(rt: &mut Runtime<State>, secs: f64) {
    let steps = (secs * 10.0).round() as usize;
    for _ in 0..steps {
        rt.frame(0.1);
    }
}

fn pause(rt: &mut Runtime<State>) {
    if !screen(rt).paused {
        press(rt, typed(" "));
    }
}

fn next_episode() -> String {
    let catalog = crate::model::fixtures::catalog();
    let item = catalog.item(BREAKWATER).expect("the breakwater");
    session::neighbours(&catalog, item)
        .1
        .expect("a next episode")
}

#[test]
fn the_page_loads_the_item_at_its_resume_point_and_plays() {
    let rt = runtime(BREAKWATER);
    let w = screen(&rt);
    assert_eq!(w.id.as_deref(), Some(BREAKWATER));
    assert!(!w.paused);
    assert!((w.position - (29.0 * 60.0 + 44.0)).abs() < 1.0);
    assert!(rt.find("play").is_some());
}

#[test]
fn space_and_k_toggle_play() {
    let mut rt = runtime(BREAKWATER);
    press(&mut rt, typed(" "));
    assert!(screen(&rt).paused);
    press(&mut rt, typed(" "));
    assert!(!screen(&rt).paused);
    press(&mut rt, typed("k"));
    assert!(screen(&rt).paused);
}

#[test]
fn right_and_left_skip_ten_seconds() {
    let mut rt = runtime(BREAKWATER);
    pause(&mut rt);
    let at = screen(&rt).position;
    press(&mut rt, Key::Right);
    assert!((screen(&rt).position - (at + 10.0)).abs() < 1e-6);
    press(&mut rt, Key::Left);
    press(&mut rt, Key::Left);
    assert!((screen(&rt).position - (at - 10.0)).abs() < 1e-6);
}

#[test]
fn the_clock_moves_the_position_only_while_playing() {
    let mut rt = runtime(BREAKWATER);
    let start = screen(&rt).position;
    wait(&mut rt, 2.0);
    let played = screen(&rt).position - start;
    assert!((1.5..=2.1).contains(&played), "moved {played}");
    pause(&mut rt);
    let held = screen(&rt).position;
    wait(&mut rt, 2.0);
    assert_eq!(screen(&rt).position, held);
}

#[test]
fn the_clock_follows_the_speed() {
    let mut rt = runtime(BREAKWATER);
    rt.state.screens.watch.speed = 2.0;
    let start = screen(&rt).position;
    wait(&mut rt, 2.0);
    let played = screen(&rt).position - start;
    assert!((3.4..=4.1).contains(&played), "moved {played}");
}

#[test]
fn the_controls_hide_after_a_rest_and_return_on_a_key() {
    let mut rt = runtime(BREAKWATER);
    assert!(screen(&rt).chrome.visible);
    wait(&mut rt, 1.0);
    assert!(screen(&rt).chrome.visible);
    wait(&mut rt, HIDE_AFTER.as_secs_f64() + 0.5);
    assert!(!screen(&rt).chrome.visible);
    press(&mut rt, typed("x"));
    assert!(screen(&rt).chrome.visible);
}

#[test]
fn the_controls_stay_while_paused_or_while_a_list_is_open() {
    let mut rt = runtime(BREAKWATER);
    pause(&mut rt);
    wait(&mut rt, HIDE_AFTER.as_secs_f64() + 1.0);
    assert!(screen(&rt).chrome.visible);
    press(&mut rt, typed(" "));
    rt.click("audio");
    rt.frame(0.0);
    assert_eq!(screen(&rt).chrome.open, Some(Panel::Audio));
    wait(&mut rt, HIDE_AFTER.as_secs_f64() + 1.0);
    assert!(screen(&rt).chrome.visible);
}

#[test]
fn the_controls_stay_while_the_pointer_rests_on_the_bar() {
    let mut rt = runtime(BREAKWATER);
    rt.pointer_move(640.0, SIZE.1 - 40.0);
    rt.frame(0.0);
    assert!(screen(&rt).over_controls);
    wait(&mut rt, HIDE_AFTER.as_secs_f64() + 1.0);
    assert!(screen(&rt).chrome.visible);
    rt.pointer_move(640.0, 360.0);
    rt.frame(0.0);
    assert!(!screen(&rt).over_controls);
    wait(&mut rt, HIDE_AFTER.as_secs_f64() + 0.5);
    assert!(!screen(&rt).chrome.visible);
}

#[test]
fn escape_closes_an_open_list_before_it_leaves() {
    let mut rt = runtime(BREAKWATER);
    rt.click("subtitles");
    rt.frame(0.0);
    assert_eq!(screen(&rt).chrome.open, Some(Panel::Subtitles));
    press(&mut rt, Key::Escape);
    assert_eq!(screen(&rt).chrome.open, None);
    assert_eq!(rt.state.route, Route::Player(BREAKWATER.to_owned()));
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn subtitle_search_keeps_keys_and_escape_inside_the_dialog() {
    let mut rt = runtime(BREAKWATER);
    pause(&mut rt);
    rt.update(|s, _| subtitles::example(s));
    rt.frame(0.);
    assert!(rt.find("subtitle-save-2").is_some());
    rt.click("subtitle-language-input");
    press(&mut rt, typed("f"));
    assert!(!screen(&rt).is_fullscreen());
    assert!(
        rt.find("subtitle-save-2").is_none(),
        "clear results from the old language"
    );
    press(&mut rt, Key::Escape);
    assert!(!rt.state.screens.subtitles.open);
    assert_eq!(rt.state.route, Route::Player(BREAKWATER.to_owned()));
    assert!(screen(&rt).paused);
}

#[test]
fn plan_subtitles_do_not_replace_the_files_languages() {
    let catalog = crate::model::fixtures::catalog();
    let version = session::version(catalog.item(BREAKWATER).unwrap()).unwrap();
    let languages = version.subtitles_line().unwrap();
    let mut plan = version.subtitle_tracks.clone();
    plan.reverse();
    plan[0].unavailable = true;
    let displayed = session::subtitle_tracks(Some(version), Some(&plan));
    assert_eq!(displayed[0].label, plan[0].label());
    assert!(displayed[0].unavailable);
    assert!(session::subtitle_tracks(Some(version), Some(&[])).is_empty());
    assert_eq!(
        session::subtitle_tracks(Some(version), None)[0].label,
        version.subtitle_tracks[0].label()
    );
    assert_eq!(
        version.subtitles_line().as_deref(),
        Some(languages.as_str())
    );
}

#[test]
fn picking_a_track_uses_it_and_closes_the_list() {
    let mut rt = runtime(BREAKWATER);
    rt.click("audio");
    rt.frame(0.0);
    rt.click("track-2");
    rt.frame(0.0);
    assert_eq!(screen(&rt).audio, 2);
    assert_eq!(screen(&rt).chrome.open, None);
    rt.click("subtitles");
    rt.frame(0.0);
    rt.click("track-off");
    rt.frame(0.0);
    assert_eq!(screen(&rt).subtitle, None);
}

#[test]
fn volume_keys_change_the_level_and_m_mutes() {
    let mut rt = runtime(BREAKWATER);
    rt.state.screens.watch.volume = 0.5;
    press(&mut rt, Key::Up);
    assert!((screen(&rt).volume - 0.55).abs() < 1e-4);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    assert!((screen(&rt).volume - 0.45).abs() < 1e-4);
    press(&mut rt, typed("m"));
    assert!(screen(&rt).muted);
    press(&mut rt, typed("m"));
    assert!(!screen(&rt).muted);
}

#[test]
fn skip_intro_lands_on_the_end_of_the_marker() {
    let mut rt = runtime(BREAKWATER);
    rt.state.screens.watch.position = 95.0;
    rt.state.screens.watch.paused = true;
    rt.frame(0.0);
    rt.click("skip");
    rt.frame(0.0);
    assert!((screen(&rt).position - 167.0).abs() < 1e-3);
    assert!(rt.find("skip").is_none());
}

#[test]
fn a_chapter_jumps_to_its_start() {
    let mut rt = runtime(BREAKWATER);
    pause(&mut rt);
    rt.click("chapters");
    rt.frame(0.0);
    rt.click("chapter-2");
    rt.frame(0.0);
    assert!((screen(&rt).position - 604.0).abs() < 1e-3);
}

#[test]
fn going_back_writes_the_position_into_the_catalogue() {
    let mut rt = runtime(BREAKWATER);
    pause(&mut rt);
    rt.state.screens.watch.position = 600.4;
    rt.click("back");
    rt.frame(0.0);
    assert_eq!(rt.state.route, Route::Home);
    let item = rt.state.catalog.item(BREAKWATER).unwrap();
    assert_eq!(item.user.position_seconds, Some(600));
    assert!(!item.user.played);
    let newest = rt
        .state
        .catalog
        .items()
        .iter()
        .filter_map(|i| i.user.progress_updated_at)
        .max();
    assert_eq!(item.user.progress_updated_at, newest);
    assert_eq!(rt.state.screens.watch.id, None);
}

#[test]
fn stopping_in_the_credits_marks_the_item_played() {
    let mut rt = runtime(BREAKWATER);
    pause(&mut rt);
    rt.state.screens.watch.position = 2800.0;
    press(&mut rt, Key::Escape);
    let item = rt.state.catalog.item(BREAKWATER).unwrap();
    assert!(item.user.played);
    assert_eq!(item.user.position_seconds, None);
}

#[test]
fn going_back_without_history_opens_home() {
    let mut rt = runtime(BREAKWATER);
    rt.state.history.clear();
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn the_last_seconds_of_an_episode_start_the_next_one() {
    let mut rt = runtime(BREAKWATER);
    let length = session::duration(rt.state.catalog.item(BREAKWATER).unwrap());
    rt.state.screens.watch.position = length - 1.0;
    wait(&mut rt, 2.0);
    let next = next_episode();
    assert_eq!(rt.state.route, Route::Player(next.clone()));
    assert_eq!(screen(&rt).id.as_deref(), Some(next.as_str()));
    assert!(!screen(&rt).paused);
    assert!(rt.state.catalog.item(BREAKWATER).unwrap().user.played);
    // Back still returns to where the player was opened from.
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn next_and_previous_switch_episodes() {
    let mut rt = runtime(BREAKWATER);
    rt.click("next");
    rt.frame(0.0);
    let next = next_episode();
    assert_eq!(rt.state.route, Route::Player(next));
    rt.click("previous");
    rt.frame(0.0);
    assert_eq!(rt.state.route, Route::Player(BREAKWATER.to_owned()));
}

#[test]
fn the_end_of_a_film_returns_to_where_it_came_from() {
    let mut rt = runtime(FILM);
    assert!(rt.find("next").is_none());
    let length = session::duration(rt.state.catalog.item(FILM).unwrap());
    rt.state.screens.watch.position = length - 1.0;
    wait(&mut rt, 2.0);
    assert_eq!(rt.state.route, Route::Home);
    assert!(rt.state.catalog.item(FILM).unwrap().user.played);
}

#[test]
fn an_unknown_id_says_so_and_goes_back() {
    let mut rt = runtime("nothing-by-this-id");
    assert!(rt.find("watch-unknown").is_some());
    rt.click("watch-leave");
    rt.frame(0.0);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn the_top_band_moves_the_window() {
    let mut rt = runtime(BREAKWATER);
    rt.pointer_down(640.0, 30.0);
    rt.pointer_move(700.0, 60.0);
    rt.frame(0.0);
    assert!(rt.take_titlebar_action().is_some());
    rt.pointer_up(700.0, 60.0);
}

#[test]
fn the_speed_keys_step_through_the_list() {
    let mut rt = runtime(BREAKWATER);
    press(&mut rt, typed(">"));
    assert_eq!(screen(&rt).speed, 1.25);
    press(&mut rt, typed("<"));
    press(&mut rt, typed("<"));
    assert_eq!(screen(&rt).speed, 0.75);
}

#[test]
fn a_digit_jumps_to_that_tenth() {
    let mut rt = runtime(BREAKWATER);
    pause(&mut rt);
    press(&mut rt, typed("5"));
    let length = session::duration(rt.state.catalog.item(BREAKWATER).unwrap());
    assert!((screen(&rt).position - length / 2.0).abs() < 1e-6);
}

#[test]
fn watch_chrome_reserves_leading_and_full_screen_top_insets() {
    let mut rt = runtime(BREAKWATER);
    let base_back = rt.presented("back").expect("back").0;
    let base_corner = rt.presented("watch-corner").expect("corner").0;

    let mut insets = rune::ChromeInsets::default();
    insets.leading = 78.0;
    rt.set_chrome_insets(insets);
    rt.frame(0.5);
    let inset_back = rt.presented("back").expect("back").0;
    assert!(
        inset_back[0] >= insets.leading,
        "watch back x={} must clear leading inset {}",
        inset_back[0],
        insets.leading
    );
    assert!(inset_back[0] > base_back[0]);
    for k in ["window-minimize", "window-maximize", "window-close"] {
        assert!(rt.find(k).is_none(), "{k} hidden with native insets");
    }

    let mut fs_insets = rune::ChromeInsets::default();
    fs_insets.top = 40.0;
    rt.set_chrome_insets(fs_insets);
    rt.frame(0.5);
    let shifted_back = rt.presented("back").expect("back").0;
    let shifted_corner = rt.presented("watch-corner").expect("corner").0;
    assert!((shifted_back[1] - (base_back[1] + 40.0)).abs() < 1.0);
    assert!((shifted_corner[1] - (base_corner[1] + 40.0)).abs() < 1.0);
}

#[test]
fn os_driven_fullscreen_stays_in_sync_with_escape_and_toggle() {
    let mut rt = runtime(BREAKWATER);
    assert!(!screen(&rt).is_fullscreen());

    // Simulate clicking macOS green traffic light or native Enter Full Screen.
    rt.set_full_screen(true);
    rt.frame(0.0);
    assert!(screen(&rt).is_fullscreen());

    // Escape exits full screen without leaving the player.
    press(&mut rt, Key::Escape);
    assert!(!screen(&rt).is_fullscreen());
    assert_eq!(rt.state.route, Route::Player(BREAKWATER.to_owned()));

    // Simulate OS confirming exit, then Escape leaves the player.
    rt.set_full_screen(false);
    rt.frame(0.0);
    assert!(!screen(&rt).is_fullscreen());
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::Home);
}

#[test]
fn ctrl_cmd_f_toggles_fullscreen_alongside_f() {
    let mut rt = runtime(BREAKWATER);
    assert!(!screen(&rt).is_fullscreen());
    let ctrl_cmd = Mods {
        ctrl: true,
        cmd: true,
        logo: true,
        ..Mods::NONE
    };
    rt.key(KeyEvent {
        key: Key::Command('f'),
        mods: ctrl_cmd,
    });
    rt.frame(0.0);
    assert!(screen(&rt).is_fullscreen());
    rt.key(KeyEvent {
        key: Key::Command('f'),
        mods: ctrl_cmd,
    });
    rt.frame(0.0);
    assert!(!screen(&rt).is_fullscreen());
}

#[test]
fn watch_corner_clears_native_trailing_caption_insets() {
    let mut rt = runtime(BREAKWATER);
    let mut insets = rune::ChromeInsets::default();
    insets.trailing = 138.0;
    insets.height = crate::ui::shell::HEADER_HEIGHT;
    rt.set_chrome_insets(insets);
    rt.frame(0.0);
    // Let Rune's layout spring settle after removing the custom window buttons.
    for _ in 0..10 {
        rt.frame(0.1);
    }

    for k in ["window-minimize", "window-maximize", "window-close"] {
        assert!(rt.find(k).is_none(), "native caption controls own {k}");
    }
    let [x, _, w, _] = rt.presented("watch-corner-items").expect("corner items").0;
    assert!(
        x + w <= SIZE.0 - 138.0,
        "watch corner items ({x}..{}) must stay clear of 138 px caption controls",
        x + w
    );
}

#[test]
fn fullscreen_state_reconciles_with_host_transitions() {
    let mut rt = runtime(BREAKWATER);
    // OS enters fullscreen externally (without F): Escape should exit fullscreen, not leave.
    rt.set_full_screen(true);
    rt.frame(0.0);
    assert!(screen(&rt).is_fullscreen());
    press(&mut rt, Key::Escape);
    assert!(!screen(&rt).is_fullscreen());
    assert_eq!(rt.state.route, Route::Player(BREAKWATER.to_owned()));

    // Enter via F, confirm via host, then exit externally: Escape should leave the player.
    press(&mut rt, typed("f"));
    assert!(screen(&rt).is_fullscreen());
    rt.set_full_screen(true);
    rt.frame(0.0);
    rt.set_full_screen(false);
    rt.frame(0.0);
    assert!(!screen(&rt).is_fullscreen());
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.route, Route::Home);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn f11_and_alt_enter_toggle_fullscreen_on_non_macos() {
    let mut rt = runtime(BREAKWATER);
    press(&mut rt, Key::Function(11));
    assert!(screen(&rt).is_fullscreen());
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods {
            alt: true,
            ..Mods::NONE
        },
    });
    rt.frame(0.0);
    assert!(!screen(&rt).is_fullscreen());

    // Extra modifiers must not trigger fullscreen.
    rt.key(KeyEvent {
        key: Key::Function(11),
        mods: Mods {
            shift: true,
            ..Mods::NONE
        },
    });
    rt.frame(0.0);
    assert!(!screen(&rt).is_fullscreen());
}

#[test]
fn configured_keys_and_buttons_use_the_same_skip_intervals() {
    let mut rt = runtime(BREAKWATER);
    pause(&mut rt);
    rt.update(|s, _| {
        s.connection.playback.skip_back = 5;
        s.connection.playback.skip_forward = 30;
        s.connection.bind("l", "w".into());
    });
    rt.frame(0.);
    let at = screen(&rt).position;
    press(&mut rt, typed("l"));
    assert_eq!(screen(&rt).position, at);
    press(&mut rt, typed("w"));
    assert_eq!(screen(&rt).position, at + 30.);
    rt.click("back10");
    rt.frame(0.);
    assert_eq!(screen(&rt).position, at + 25.);
}

#[test]
fn profile_changes_discard_the_finder_and_inbox_together() {
    let mut s = crate::app::State::demo();
    s.screens.subtitles.open = true;
    s.shell.notifications.unread = 7;
    s.enter_demo();
    assert!(!s.screens.subtitles.open);
    assert_eq!(s.shell.notifications.unread, 0);

    s.screens.subtitles.open = true;
    s.shell.notifications.unread = 1;
    s.clear_profile();
    assert!(!s.screens.subtitles.open);
    assert_eq!(s.shell.notifications.unread, 0);
}
