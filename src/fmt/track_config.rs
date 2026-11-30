//! Writing a track `config.json` file in the canonical form.

use crate::pretty::*;
use crate::types::{Concept, ConceptExercise, PracticeExercise, Status, Tags, TrackConfig};

/// Appends a `tags` object with the non-empty `all`, `any` and `not` arrays.
pub fn add_tags_object(s: &mut String, tags: &Tags, indent_level: usize) {
    open(s, "tags", '{', indent_level);
    for (key, val) in [("all", &tags.all), ("any", &tags.any), ("not", &tags.not)] {
        if !val.is_empty() {
            add_array(s, key, val, indent_level + 1);
        }
    }
    close(s, "},", indent_level);
}

fn add_concept(s: &mut String, c: &Concept) {
    open_item(s, 2);
    add_string(s, "uuid", &c.uuid, 3);
    add_string(s, "slug", &c.slug, 3);
    add_string(s, "name", &c.name, 3);
    if let Some(tags) = c.tags.as_ref().filter(|t| !t.is_empty()) {
        add_tags_object(s, tags, 3);
    }
    close(s, "},", 2);
}

fn add_status(s: &mut String, status: Status) {
    if status != Status::Missing {
        add_string(s, "status", status.as_str(), 4);
    }
}

fn add_concept_exercise(s: &mut String, e: &ConceptExercise) {
    open_item(s, 3);
    add_string(s, "slug", &e.slug, 4);
    add_string(s, "name", &e.name, 4);
    add_string(s, "uuid", &e.uuid, 4);
    add_array(s, "concepts", &e.concepts, 4);
    add_array(s, "prerequisites", &e.prerequisites, 4);
    add_status(s, e.status);
    close(s, "},", 3);
}

fn add_practice_exercise(s: &mut String, e: &PracticeExercise) {
    open_item(s, 3);
    add_string(s, "slug", &e.slug, 4);
    add_string(s, "name", &e.name, 4);
    if let Some(slug) = &e.problem_specifications_slug {
        add_string(s, "problem_specifications_slug", slug, 4);
    }
    add_string(s, "uuid", &e.uuid, 4);
    add_array(s, "practices", &e.practices, 4);
    add_array(s, "prerequisites", &e.prerequisites, 4);
    add_int(s, "difficulty", e.difficulty, 4);
    add_status(s, e.status);
    if let Some(topics) = e.topics.as_ref().filter(|t| !t.is_empty()) {
        add_array(s, "topics", topics, 4);
    }
    close(s, "},", 3);
}

/// Serializes `t` as pretty-printed JSON, using the canonical key order.
pub fn pretty_track_config(t: &TrackConfig) -> String {
    let mut s = String::with_capacity(2000);
    s.push('{');
    if !t.language.is_empty() {
        add_string(&mut s, "language", &t.language, 1);
    }
    if !t.slug.is_empty() {
        add_string(&mut s, "slug", &t.slug, 1);
    }
    add_bool(&mut s, "active", t.active, 1);

    open(&mut s, "status", '{', 1);
    add_bool(&mut s, "concept_exercises", t.status.concept_exercises, 2);
    add_bool(&mut s, "test_runner", t.status.test_runner, 2);
    add_bool(&mut s, "representer", t.status.representer, 2);
    add_bool(&mut s, "analyzer", t.status.analyzer, 2);
    close(&mut s, "},", 1);

    if !t.blurb.is_empty() {
        add_string(&mut s, "blurb", &t.blurb, 1);
    }
    add_int(&mut s, "version", t.version, 1);

    let editor = &t.online_editor;
    open(&mut s, "online_editor", '{', 1);
    add_string(&mut s, "indent_style", editor.indent_style.as_str(), 2);
    add_int(&mut s, "indent_size", editor.indent_size, 2);
    if !editor.highlightjs_language.is_empty() {
        add_string(
            &mut s,
            "highlightjs_language",
            &editor.highlightjs_language,
            2,
        );
    }
    close(&mut s, "},", 1);

    if t.test_runner.average_run_time > 0 {
        open(&mut s, "test_runner", '{', 1);
        add_int(
            &mut s,
            "average_run_time",
            t.test_runner.average_run_time,
            2,
        );
        close(&mut s, "},", 1);
    }

    let f = &t.files;
    let file_patterns = [
        ("solution", &f.solution),
        ("test", &f.test),
        ("example", &f.example),
        ("exemplar", &f.exemplar),
        ("editor", &f.editor),
        ("invalidator", &f.invalidator),
    ];
    if file_patterns.iter().any(|(_, v)| !v.is_empty()) {
        open(&mut s, "files", '{', 1);
        for (key, val) in file_patterns {
            if !val.is_empty() {
                add_array(&mut s, key, val, 2);
            }
        }
        close(&mut s, "},", 1);
    }

    let ex = &t.exercises;
    if !ex.concept.is_empty() || !ex.practice.is_empty() || !ex.foregone.is_empty() {
        open(&mut s, "exercises", '{', 1);
        if !ex.concept.is_empty() {
            open(&mut s, "concept", '[', 2);
            ex.concept
                .iter()
                .for_each(|e| add_concept_exercise(&mut s, e));
            close(&mut s, "],", 2);
        }
        if !ex.practice.is_empty() {
            open(&mut s, "practice", '[', 2);
            ex.practice
                .iter()
                .for_each(|e| add_practice_exercise(&mut s, e));
            close(&mut s, "],", 2);
        }
        if !ex.foregone.is_empty() {
            add_array(&mut s, "foregone", &ex.foregone, 2);
        }
        close(&mut s, "},", 1);
    }

    if !t.concepts.is_empty() {
        open(&mut s, "concepts", '[', 1);
        t.concepts.iter().for_each(|c| add_concept(&mut s, c));
        close(&mut s, "],", 1);
    }

    if !t.key_features.is_empty() {
        open(&mut s, "key_features", '[', 1);
        for kf in &t.key_features {
            open_item(&mut s, 2);
            add_string(&mut s, "title", &kf.title, 3);
            add_string(&mut s, "content", &kf.content, 3);
            add_string(&mut s, "icon", &kf.icon, 3);
            close(&mut s, "},", 2);
        }
        close(&mut s, "],", 1);
    }

    if !t.tags.is_empty() {
        let mut tags = t.tags.clone();
        tags.sort();
        add_array(&mut s, "tags", &tags, 1);
    }
    remove_comma(&mut s);
    s.push_str("\n}\n");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_problem_specifications_slug() {
        let contents = r#"{
  "language": "Scott",
  "slug": "scott",
  "active": true,
  "status": {
    "concept_exercises": false,
    "test_runner": true,
    "representer": false,
    "analyzer": false
  },
  "blurb": "Scott is an unreal programming language.",
  "version": 3,
  "online_editor": {
    "indent_style": "space",
    "indent_size": 2
  },
  "exercises": {
    "practice": [
      {
        "slug": "binary-chop",
        "name": "Binary Search",
        "problem_specifications_slug": "binary-search",
        "uuid": "11111111-1111-4111-8111-111111111111",
        "practices": [],
        "prerequisites": [],
        "difficulty": 3
      },
      {
        "slug": "leap",
        "name": "Leap",
        "uuid": "22222222-2222-4222-8222-222222222222",
        "practices": [],
        "prerequisites": [],
        "difficulty": 1
      }
    ]
  }
}
"#;
        assert_eq!(
            pretty_track_config(&TrackConfig::from_contents(contents)),
            contents
        );
    }
}
