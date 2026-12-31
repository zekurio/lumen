use rune::{Cx, Env, Runtime, col};

use super::*;
use crate::app::State;

fn sample(s: &State, cx: &mut Cx<State>) -> El {
    let t = s.theme(cx.system_dark());
    col()
        .child(mark(&t, 32.0).key("mark-32"))
        .child(mark(&t, 24.0).key("mark-24"))
        .child(mark(&t, 20.0).key("mark-20"))
        .child(mark(&t, 16.0).key("mark-16"))
}

fn runtime() -> Runtime<State> {
    let mut rt = Runtime::new(State::default(), sample, (640.0, 480.0), Env::default());
    rt.frame(0.0);
    rt
}

fn beams(rt: &Runtime<State>, key: &str) -> Vec<rune::ElementInfo> {
    let els = rt.elements();
    let host = els
        .iter()
        .find(|e| e.key.as_deref() == Some(key))
        .expect(key)
        .path
        .clone();
    els.into_iter()
        .filter(|e| e.test_id.as_deref() == Some("light-beam") && e.path.starts_with(&host))
        .collect()
}

#[test]
fn desktop_and_window_marks_have_the_same_silhouette() {
    let mark = include_str!("../../../../assets/logo/lumen-mark.svg");
    let launcher = include_str!("../../../../assets/logo/lumen-icon.svg");
    for band in &BEAMS {
        assert_eq!(band.view_box(), Some([0., 0., 64., 64.]));
        let (_, path) = band.body.split_once(" d=\"").unwrap();
        let path = path.split_once('"').unwrap().0;
        assert!(mark.contains(path), "{} in mark", band.name);
        assert!(launcher.contains(path), "{} in launcher", band.name);
    }
}

#[test]
fn the_mark_uses_three_layers_in_the_same_box_at_each_size() {
    let rt = runtime();
    for size in [16, 20, 24, 32] {
        let parts = beams(&rt, &format!("mark-{size}"));
        assert_eq!(parts.len(), 3);
        assert!(parts.iter().all(|beam| beam.rect == parts[0].rect));
    }
}
