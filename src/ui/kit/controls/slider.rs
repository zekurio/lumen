//! Sliders: a value from 0 to 1 on a track, dragged with the pointer or stepped with the keys.
//! The three theme sliders paint their track with what they change.

use std::f32::consts::FRAC_PI_2;
use std::rc::Rc;

use rune::{Color, El, Shadow, Tx, el, oklch, row};
use rune_kit::headless;

use crate::theme::{Theme, tok::radius};

type OnChange<S> = Rc<dyn Fn(&mut S, f32, &mut Tx)>;

/// What a slider's track shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Track {
    /// A grey track, filled with the accent up to the value.
    #[default]
    Plain,
    /// The hue wheel. The value is the hue over 360 degrees.
    Hue,
    /// Grey to tinted, in the theme's hue. The value is the tint over `TINT_MAX`.
    Tint,
    /// Black to dim, in the theme's hue. The value is the depth over `DEPTH_MAX`.
    Depth,
}

/// A slider that fills the width it is given. The arrow keys step it by a twentieth, Page Up
/// and Page Down by half, Home and End go to the ends.
///
/// `key` names it. `label` is what a screen reader says.
#[must_use]
pub struct Slider<'a, S> {
    key: &'a str,
    label: &'a str,
    value: f32,
    track: Track,
    value_text: Option<String>,
    step: f32,
    disabled: bool,
    on_change: Option<OnChange<S>>,
}

impl<'a, S: 'static> Slider<'a, S> {
    pub fn new(key: &'a str, label: &'a str, value: f32) -> Self {
        Slider {
            key,
            label,
            value,
            track: Track::Plain,
            value_text: None,
            step: 0.05,
            disabled: false,
            on_change: None,
        }
    }

    pub fn track(mut self, track: Track) -> Self {
        self.track = track;
        self
    }

    /// What a screen reader says for the value, such as "25°" or "Subtle".
    pub fn value_text(mut self, text: impl Into<String>) -> Self {
        self.value_text = Some(text.into());
        self
    }

    /// How far one arrow key moves it, as a fraction of the track.
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Called with the new value, while dragging and on every key step.
    pub fn on_change(mut self, f: impl Fn(&mut S, f32, &mut Tx) + 'static) -> Self {
        self.on_change = Some(Rc::new(f));
        self
    }

    pub fn build(self, t: &Theme) -> El {
        let value = self.value.clamp(0.0, 1.0);
        let track = paint_track(t, self.track, value);
        let thumb = el()
            .key("thumb")
            .size(16.0, 16.0)
            .radius(radius::FULL)
            .fill(t.fg)
            .box_shadow(ring(2.0, t.bg))
            .shadow(1.0, 3.0, Color::BLACK.alpha(0.4))
            // The thumb's centre sits on the value, so it overhangs the track's ends.
            .offset(-8.0, 0.0)
            .focus_ring(2.0, 4.0, t.accent_text)
            .focus_ring_radius(radius::FULL);
        let visual = row().h(20.0).w_full().items_center().child(track).child(
            row()
                .absolute(0.0, 0.0)
                .w_full()
                .h(20.0)
                .items_center()
                .child(el().w_frac(value).h(1.0))
                .child(thumb),
        );
        let visual = if self.disabled {
            visual.opacity(0.4)
        } else {
            visual
        };
        let mut slider = headless::Slider::new(self.key, value)
            .knobless(true)
            .keyboard_step(self.step)
            .label(self.label)
            .disabled(self.disabled)
            .content(visual);
        if let Some(text) = self.value_text {
            slider = slider.value_text(text);
        }
        if let Some(f) = self.on_change {
            slider = slider.on_change_tx(move |s: &mut S, v, _done, tx| f(s, v, tx));
        }
        slider.build()
    }
}

/// A CSS `0 0 0 <spread> <color>` ring.
pub(super) fn ring(spread: f32, color: Color) -> Shadow {
    Shadow {
        x: 0.0,
        y: 0.0,
        blur: 0.0,
        spread,
        color,
        inset: false,
    }
}

fn paint_track(t: &Theme, kind: Track, value: f32) -> El {
    let track = el().h(6.0).w_full().radius(radius::FULL).a11y_hidden();
    match kind {
        Track::Plain => track.fill(t.surface_3).child(
            el().h(6.0)
                .w_frac(value)
                .radius(radius::FULL)
                .fill(t.accent),
        ),
        Track::Hue => {
            let stops: [(f32, Color); 7] =
                std::array::from_fn(|i| (i as f32 / 6.0, oklch(0.7, 0.11, i as f32 * 60.0)));
            track.linear_gradient(FRAC_PI_2, stops)
        }
        Track::Tint => track.linear_gradient(
            FRAC_PI_2,
            [
                (0.0, oklch(0.42, 0.0, t.hue)),
                (1.0, oklch(0.5, 0.06, t.hue)),
            ],
        ),
        Track::Depth => track
            .linear_gradient(
                FRAC_PI_2,
                [
                    (0.0, oklch(0.0, 0.0, 0.0)),
                    (1.0, oklch(0.28, 0.012, t.hue)),
                ],
            )
            .border(1.0, t.line_2),
    }
}

#[test]
fn arrow_keys_update_a_standalone_value() {
    use rune::{Env, Key, KeyEvent, Mods, Runtime};
    let mut rt = Runtime::new(
        0.5_f32,
        |value, _| {
            let appearance = crate::theme::Appearance::default();
            let theme = crate::theme::resolve(appearance.variant(true), true, None);
            Slider::new("value", "Value", *value)
                .on_change(|v: &mut f32, next, _| *v = next)
                .build(&theme)
        },
        (200., 80.),
        Env::default(),
    );
    rt.frame(0.);
    rt.update(|_, tx| tx.focus("value", false));
    rt.frame(0.01);
    rt.key(KeyEvent {
        key: Key::Right,
        mods: Mods::default(),
    });
    rt.frame(0.02);
    assert!((rt.state - 0.55).abs() < 0.001);
}
