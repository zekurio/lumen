use super::*;
const MOVIES: &str = "movies";

#[test]
fn replacing_episode_links_updates_both_indices() {
    let mut episode = Item::new("e", Kind::Episode, "shows", "Pilot");
    episode.season_number = Some(1);
    episode.series_id = Some("old".into());
    episode.season_id = Some("old-season".into());
    let mut c = Catalog::new(vec![], vec![episode.clone()], vec![], vec![]);
    let seq = c.change_seq();
    episode.series_id = Some("new".into());
    episode.season_id = Some("new-season".into());
    c.update_episode_links(&episode);
    assert!(c.change_seq() > seq);
    assert!(c.episodes("old-season").is_empty());
    assert!(c.series_episodes("old").is_empty());
    assert_eq!(c.episodes("new-season")[0].id, "e");
    assert_eq!(c.series_episodes("new")[0].id, "e");
}

#[test]
fn artwork_debug_output_omits_the_address() {
    let mut item = Item::new("one", Kind::Movie, MOVIES, "Film");
    item.poster.remote = Some(ImageRef::new("private-location".into()));
    assert!(!format!("{item:?}").contains("private-location"));
}

#[test]
fn repeated_home_cards_keep_progress_only_within_the_same_response() {
    let mut catalog = Catalog::new(vec![], vec![], vec![], vec![]);
    let added = Item::new("one", Kind::Movie, MOVIES, "Signal Garden");
    let mut watching = added.clone();
    watching.runtime_seconds = Some(120);
    watching.user.position_seconds = Some(30);
    for pair in [
        vec![watching.clone(), added.clone()],
        vec![added.clone(), watching],
    ] {
        catalog.replace_home(vec![], vec![], pair);
        assert_eq!(catalog.item("one").unwrap().progress(), Some(0.25));
    }
    let rows = vec![Section {
        id: "watching".into(),
        section_type: SectionType::ContinueWatching,
        title: "Continue Watching".into(),
        title_key: None,
        library_id: None,
        item_ids: vec!["one".into()],
        has_more: false,
    }];
    catalog.replace_home(
        vec![],
        rows.clone(),
        vec![catalog.item("one").unwrap().clone()],
    );
    catalog.finish_home(rows.clone(), vec![added.clone()]);
    assert_eq!(catalog.sections(), rows);
    assert_eq!(catalog.item("one").unwrap().progress(), Some(0.25));
    catalog.replace_home(vec![], vec![], vec![added]);
    assert_eq!(catalog.item("one").unwrap().progress(), None);
}
