//! Writing `.approaches/config.json` and `.articles/config.json` files in the
//! canonical form.

use crate::types::{ApproachesConfig, ArticlesConfig};

pub fn pretty_approaches_config(c: &ApproachesConfig) -> String {
    serde_json::to_string_pretty(c).unwrap() + "\n"
}

pub fn pretty_articles_config(c: &ArticlesConfig) -> String {
    serde_json::to_string_pretty(c).unwrap() + "\n"
}
