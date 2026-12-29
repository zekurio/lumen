//! Keep the synopsis readable. Wide windows can put billing beside the
//! synopsis, while compact windows stack the file below both.

use crate::model::{AudioTrackText, BillingLine, BillingLink, CatalogText, MediaVersionText};
use rune::{El, col, el, icon, memo, row, spacer, text};

use super::Target;
use super::actions::VERSION_MENU;
use crate::app::{Route, State};
use crate::i18n::{tr, trf};
use crate::theme::{Theme, tok::space};
use crate::ui::kit::overlay::menu;

use crate::ui::kit::{Button, brand, link};
use crate::ui::{font, icons};

fn billing_names(t: &Theme, row: usize, line: BillingLine) -> El {
    let mut names = text(line.names);
    if line.links.is_empty() {
        return names;
    }

    let mut targets = Vec::new();
    for (i, (range, target)) in line.links.into_iter().enumerate() {
        let key = format!("detail-credit-{row}-{i}");
        names = names.link(link::inline(t, range, &key));
        targets.push((key, target));
    }
    names.on_link(move |s: &mut State, key, _| {
        let Some((_, target)) = targets.iter().find(|(k, _)| k == key) else {
            return;
        };
        let route = match target {
            BillingLink::Person(id) => Route::Person(id.clone()),
            BillingLink::Production(kind, name) => {
                Route::Library(s.catalog.production_list(*kind, name))
            }
        };
        s.go(route);
    })
}

pub fn info(
    s: &State,
    t: &Theme,
    target: &Target,
    width: f32,
    m: f32,
    theme_fp: u64,
    catalog_seq: u64,
) -> El {
    let item = target.item;
    let version = (
        theme_fp,
        catalog_seq,
        item.id.as_str(),
        width.to_bits(),
        s.menus.is(VERSION_MENU),
    );
    memo("detail-info", version, || {
        let available = width - 2. * m;
        let lines = s.catalog.billing(item);
        let version = version_card(s, t, target);
        let has_text =
            item.tagline.is_some() || item.overview.is_some() || item.original_title.is_some();
        let mut synopsis = col().key("detail-main").w_full().max_w(856.).gap(space::S2);
        if let Some(tagline) = &item.tagline {
            synopsis = synopsis.child(text(tagline.clone()).font(font::HEAD_M).color(t.fg).wrap());
        }
        if let Some(overview) = &item.overview {
            synopsis = synopsis.child(
                text(overview.clone())
                    .key("detail-overview")
                    .font(font::BODY_L)
                    .color(t.fg_2)
                    .wrap(),
            );
        }
        if let Some(original) = &item.original_title {
            synopsis = synopsis.child(
                text(trf!("detail.original_title", title = original))
                    .font(font::BODY)
                    .color(t.fg_3)
                    .wrap(),
            );
        }
        let credits = (!lines.is_empty()).then(|| {
            brand::billing(
                t,
                lines
                    .into_iter()
                    .enumerate()
                    .map(|(i, line)| (line.job, billing_names(t, i, line))),
                false,
            )
            .key("detail-billing")
            .max_w(760.)
        });
        let large = available >= 1512.;
        let main = if large && has_text && credits.is_some() {
            row()
                .w_full()
                .items_start()
                .gap(space::S7)
                .child(synopsis.grow(1.).shrink().min_w(0.))
                .children(credits.map(|c| c.grow(1.).shrink().min_w(0.)))
        } else {
            col()
                .w_full()
                .max_w(856.)
                .gap(space::S4)
                .children(has_text.then_some(synopsis))
                .children(credits)
        };
        let body = if available >= 952. {
            row()
                .w_full()
                .items_start()
                .gap(space::S7)
                .child(main.shrink().min_w(0.))
                .children(version.map(|c| c.w((available * 0.32).clamp(340., 520.))))
        } else {
            col()
                .w_full()
                .gap(space::S5)
                .child(main)
                .children(version.map(|c| c.w_full().max_w(640.)))
        };
        el().key("detail-info")
            .w_full()
            .px(m)
            .pt(space::S5)
            .child(body)
    })
}

/// Give the icon one line of height even when the value wraps.
pub(super) fn fact(t: &Theme, glyph: &'static rune::Icon, line: String) -> El {
    let style = font::num(font::BODY_L.lh(22.));
    row()
        .w_full()
        .gap(space::S3)
        .items_start()
        .child(
            el().size(18., style.line_height)
                .center()
                .child(icon(glyph, 18.).color(t.fg_3))
                .a11y_hidden(),
        )
        .child(
            text(line)
                .font(style)
                .color(t.fg_2)
                .wrap()
                .shrink()
                .min_w(0.),
        )
}

/// Only show the selector when there is another file to play.
fn version_card(s: &State, t: &Theme, target: &Target) -> Option<El> {
    let playable = s.catalog.playable(target.item)?;
    let version = playable.versions.first()?;
    let mut head = row().w_full().items_center().child(
        text(tr("detail.media"))
            .key("detail-version-title")
            .font(font::HEAD_M)
            .color(t.fg)
            .role("heading"),
    );
    if playable.versions.len() > 1 {
        let open = s.menus.is(VERSION_MENU);
        let change = menu::trigger(
            Button::new(tr("detail.change_version"))
                .sm()
                .trailing(if open {
                    &icons::CHEVRON_UP
                } else {
                    &icons::CHEVRON_DOWN
                })
                .build(t),
            VERSION_MENU,
            open,
        )
        .key("detail-version-change")
        .on_press(super::actions::open_versions);
        head = head.child(spacer()).child(change);
    }
    let mut body = col()
        .w_full()
        .py(space::S4)
        .gap(space::S2)
        .child(head.mb(space::S1))
        .child(fact(t, &icons::FILM, version.label()).key("detail-version-video"));
    if let Some(audio) = version.default_audio() {
        body = body.child(fact(t, &icons::AUDIO, audio.label()));
    }
    if let Some(subs) = version.subtitles_line() {
        body = body.child(fact(t, &icons::SUBTITLES, subs));
    }
    Some(body.key("detail-version"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Session;
    use crate::model::{CastCredit, Catalog, CrewCredit, Item, Kind, Production};
    use rune::{Env, Runtime};

    #[test]
    fn each_credit_opens_its_own_page() {
        let mut film = Item::new("film", Kind::Movie, "lib", "Film");
        film.crew = ["Writer", "Screenplay"]
            .map(|job| CrewCredit {
                name: "Zoë Lee".into(),
                person_id: "writer".into(),
                job: job.into(),
                photo: None,
            })
            .into();
        film.cast = [
            (2, "Zoë Lee", "actor"),
            (0, "Renée", "first"),
            (1, "Guest", ""),
        ]
        .into_iter()
        .map(|(order, name, id)| CastCredit {
            name: name.into(),
            person_id: id.into(),
            order,
            character: String::new(),
            photo: None,
        })
        .collect();
        film.studios = vec!["".into(), "North".into()];
        film.networks = vec!["North".into()];
        let mut other = Item::new("other", Kind::Series, "lib", "Other");
        other.networks = vec!["North".into()];
        let s = State {
            session: Session::SignedIn,
            route: Route::Detail("film".into()),
            catalog: Catalog::new(vec![], vec![film, other], vec![], vec![]),
            ..State::default()
        };
        let mut rt = Runtime::new(s, crate::ui::view, (920., 1400.), Env::default());
        rt.frame(0.);
        assert!(rt.find("detail-credit-0-2").is_none());
        assert!(rt.find("detail-credit-1-1").is_none());
        for (key, destination) in [
            ("detail-credit-0-0", Route::Person("first".into())),
            ("detail-credit-0-1", Route::Person("actor".into())),
            ("detail-person-2", Route::Person("actor".into())),
            ("detail-credit-1-0", Route::Person("writer".into())),
            (
                "detail-credit-2-0",
                Route::Library(Production::Studio.list("North")),
            ),
            (
                "detail-credit-3-0",
                Route::Library(Production::Network.list("North")),
            ),
        ] {
            assert!(rt.find(key).is_some(), "{key}");
            rt.click(key);
            rt.frame(0.1);
            assert_eq!(rt.state.route, destination, "{key}");
            if let Route::Library(id) = destination {
                assert_eq!(rt.state.catalog.library(&id).unwrap().name, "North");
                assert!(rt.find("library-tile-film").is_some());
                assert_eq!(
                    rt.find("library-tile-other").is_some(),
                    id == Production::Network.list("North")
                );
                assert!(rt.state.catalog.libraries().is_empty());
            }
            rt.update(|s, _| assert!(s.back()));
            rt.frame(0.1);
            assert_eq!(rt.state.route, Route::Detail("film".into()));
        }

        // Tab skips the guest without a profile, even between two links on one line.
        rt.update(|_, tx| tx.focus("detail-more-trigger", true));
        rt.frame(0.1);
        for key in [rune::Key::Tab, rune::Key::Tab, rune::Key::Enter] {
            rt.key(key.into());
            rt.frame(0.1);
        }
        assert_eq!(rt.state.route, Route::Person("actor".into()));
    }
}
