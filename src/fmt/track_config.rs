//! Writing a track `config.json` file in the canonical form.

use crate::types::TrackConfig;

/// Serializes `t` as pretty-printed JSON, using the canonical key order.
pub fn pretty_track_config(t: &TrackConfig) -> String {
    let mut t = t.clone();
    t.tags.sort();
    serde_json::to_string_pretty(&t).unwrap() + "\n"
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
