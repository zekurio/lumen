use rune::{Env, Runtime, col};

use super::*;
use crate::app::State;
use crate::ui;

fn sample(_s: &State, t: &Theme, cx: &mut Cx<State>) -> El {
    col()
        .child(ear(t, 32.0).key("ear-32"))
        .child(ear(t, 24.0).key("ear-24"))
        .child(ear(t, 20.0).key("ear-20"))
        .child(ear(t, 16.0).key("ear-16"))
        .child(loader(t, cx, 16.0).key("loader"))
}

fn runtime(reduced: bool) -> Runtime<State> {
    let state = State {
        debug_view: Some(sample),
        ..State::default()
    };
    let mut rt = Runtime::new(state, ui::view, (640.0, 480.0), Env::default());
    rt.set_system_reduced_motion(reduced);
    rt.frame(0.0);
    rt
}

/// The pills drawn inside the element keyed `key`.
fn pills(rt: &Runtime<State>, key: &str) -> usize {
    let els = rt.elements();
    let host = els
        .iter()
        .find(|e| e.key.as_deref() == Some(key))
        .expect(key);
    els.iter()
        .filter(|e| e.test_id.as_deref() == Some("ear-pill") && e.path.starts_with(&host.path))
        .count()
}

#[test]
fn the_ear_draws_six_pills_from_24_and_the_small_cut_below() {
    let rt = runtime(false);
    assert_eq!(pills(&rt, "ear-32"), 6);
    assert_eq!(pills(&rt, "ear-24"), 6);
    assert_eq!(pills(&rt, "ear-20"), 4);
    assert_eq!(pills(&rt, "ear-16"), 4);
    assert_eq!(Cut::of(24.0), Cut::Full);
    assert_eq!(Cut::of(23.9), Cut::Small);
}

fn loader_grains(rt: &Runtime<State>) -> Vec<rune::ElementInfo> {
    rt.elements()
        .into_iter()
        .filter(|e| e.test_id.as_deref() == Some("loader-grain"))
        .collect()
}

#[test]
fn the_loader_cycles_with_motion() {
    let rt = runtime(false);
    let grains = loader_grains(&rt);
    assert_eq!(grains.len(), 3);
    assert!(grains.iter().all(|g| g.loop_phase.is_some()));
}

#[test]
fn the_loader_holds_still_under_reduced_motion() {
    let mut rt = runtime(true);
    for at in [0.0, 0.25, 0.5, 0.9] {
        rt.frame(at);
        let grains = loader_grains(&rt);
        assert_eq!(grains.len(), 3);
        for g in grains {
            assert!(g.loop_phase.is_none(), "{:?}", g.path);
            assert_eq!(g.opacity, 1.0);
        }
    }
}
