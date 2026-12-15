//! The front matter of a decision file: the lines between the first two `---`.

/// What the gate reads from a decision's front matter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrontMatter {
    /// `id: D177`, as a number.
    pub id: Option<u32>,
    /// `status: current`.
    pub status: Option<String>,
    /// `applies-to: all`.
    pub applies_to: Option<String>,
    /// `supersedes: [D90, D91]`, as numbers.
    pub supersedes: Vec<u32>,
    /// `superseded-by: [D3001]`, as numbers.
    pub superseded_by: Vec<u32>,
    /// `imported-from: claudia@52af93e`, on decisions brought over from the predecessor.
    pub imported_from: Option<String>,
}

/// Reads the front matter at the top of a decision file.
///
/// Returns `None` when the file does not begin with a `---` line closed by another.
#[must_use]
pub fn parse(text: &str) -> Option<FrontMatter> {
    let mut lines = text.lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    let mut front = FrontMatter::default();
    for line in lines {
        if line.trim_end() == "---" {
            return Some(front);
        }
        if let Some((key, value)) = line.split_once(':') {
            read_field(&mut front, key.trim(), value.trim());
        }
    }
    None
}

fn read_field(front: &mut FrontMatter, key: &str, value: &str) {
    match key {
        "id" => front.id = decision_number(value),
        "status" => front.status = Some(value.to_owned()),
        "applies-to" => front.applies_to = Some(value.to_owned()),
        "supersedes" => front.supersedes = decision_numbers(value),
        "superseded-by" => front.superseded_by = decision_numbers(value),
        "imported-from" => front.imported_from = Some(value.to_owned()),
        _ => {}
    }
}

fn decision_numbers(list: &str) -> Vec<u32> {
    list.trim_start_matches('[')
        .trim_end_matches(']')
        .split(',')
        .filter_map(|item| decision_number(item.trim()))
        .collect()
}

fn decision_number(word: &str) -> Option<u32> {
    word.trim_matches(|c| c == '"' || c == '\'')
        .strip_prefix('D')?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const D177: &str = r#"---
id: D177
title: "An object is a shared body plus an app-specific anchor"
status: current
applies-to: all
date: 2026-11-08
supersedes: [D90, D91]
superseded-by: []
---

# D177 · An object is a shared body plus an app-specific anchor
"#;

    #[test]
    fn reads_the_fields_the_gate_checks() {
        let front = parse(D177).unwrap();
        assert_eq!(front.id, Some(177));
        assert_eq!(front.status.as_deref(), Some("current"));
        assert_eq!(front.applies_to.as_deref(), Some("all"));
        assert_eq!(front.supersedes, vec![90, 91]);
        assert_eq!(front.superseded_by, Vec::<u32>::new());
        assert_eq!(front.imported_from, None);
    }

    #[test]
    fn reads_where_an_imported_decision_came_from() {
        let front = parse("---\nid: D45\nimported-from: claudia@52af93e\n---\n").unwrap();
        assert_eq!(front.imported_from.as_deref(), Some("claudia@52af93e"));
    }

    #[test]
    fn reads_a_single_number_without_brackets() {
        let front = parse("---\nsuperseded-by: D3001\n---\n").unwrap();
        assert_eq!(front.superseded_by, vec![3001]);
    }

    #[test]
    fn reads_numbers_written_in_quotes() {
        let front = parse("---\nsupersedes: [\"D90\", 'D91']\nid: \"D3000\"\n---\n").unwrap();
        assert_eq!((front.supersedes, front.id), (vec![90, 91], Some(3000)));
    }

    #[test]
    fn ignores_lines_after_the_front_matter() {
        let front = parse("---\nid: D1\n---\nstatus: current\n").unwrap();
        assert_eq!(front.status, None);
    }

    #[test]
    fn finds_no_front_matter_where_the_file_has_none() {
        assert_eq!(parse("# D177 · A title\n"), None);
        assert_eq!(parse("---\nid: D177\n"), None);
    }

    #[test]
    fn leaves_an_id_that_is_not_a_decision_number_empty() {
        assert_eq!(parse("---\nid: 177\n---\n").unwrap().id, None);
    }
}
