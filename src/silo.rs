//! Opt-in desktop checks spanning Silo, Rune and the decoder.
use crate::backend::*;

fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}
mod smoke;
