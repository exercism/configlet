//! Writing `.approaches/config.json` and `.articles/config.json` files in the
//! canonical form.

use super::track_config::add_tags_object;
use crate::pretty::*;
use crate::types::{ApproachesConfig, ArticlesConfig};

/// Appends the fields shared by an approach and an article.
fn add_common(
    s: &mut String,
    uuid: &str,
    slug: &str,
    title: &str,
    blurb: &str,
    authors: &[String],
    contributors: &[String],
) {
    add_string(s, "uuid", uuid, 3);
    add_string(s, "slug", slug, 3);
    add_string(s, "title", title, 3);
    add_string(s, "blurb", blurb, 3);
    add_array(s, "authors", authors, 3);
    if !contributors.is_empty() {
        add_array(s, "contributors", contributors, 3);
    }
}

pub fn pretty_approaches_config(c: &ApproachesConfig) -> String {
    let mut s = String::from("{");
    let intro = &c.introduction;
    if !intro.authors.is_empty() {
        open(&mut s, "introduction", '{', 1);
        add_array(&mut s, "authors", &intro.authors, 2);
        if !intro.contributors.is_empty() {
            add_array(&mut s, "contributors", &intro.contributors, 2);
        }
        close(&mut s, "},", 1);
    }
    if !c.approaches.is_empty() {
        open(&mut s, "approaches", '[', 1);
        for a in &c.approaches {
            open_item(&mut s, 2);
            add_common(
                &mut s,
                &a.uuid,
                &a.slug,
                &a.title,
                &a.blurb,
                &a.authors,
                &a.contributors,
            );
            if let Some(tags) = a.tags.as_ref().filter(|t| !t.is_empty()) {
                add_tags_object(&mut s, tags, 3);
            }
            close(&mut s, "},", 2);
        }
        close(&mut s, "]", 1);
    }
    remove_comma(&mut s);
    s.push_str("\n}\n");
    s
}

pub fn pretty_articles_config(c: &ArticlesConfig) -> String {
    let mut s = String::from("{");
    if !c.articles.is_empty() {
        open(&mut s, "articles", '[', 1);
        for a in &c.articles {
            open_item(&mut s, 2);
            add_common(
                &mut s,
                &a.uuid,
                &a.slug,
                &a.title,
                &a.blurb,
                &a.authors,
                &a.contributors,
            );
            close(&mut s, "},", 2);
        }
        close(&mut s, "]", 1);
    }
    remove_comma(&mut s);
    s.push_str("\n}\n");
    s
}
