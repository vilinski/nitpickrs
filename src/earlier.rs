//! The notes of an earlier `review` run and the blocks of the new document that they belong to.

use serde::Deserialize;

use crate::answer::Note;
use crate::diagram::address::{is_diagram, is_part};
use crate::markdown::{Document, collapse};

/// The file of an earlier run cannot be used.
#[derive(Debug, thiserror::Error)]
pub enum EarlierError {
    /// The text is not JSON of the output of `review`.
    #[error(
        "invalid notes file: expected the JSON output of one `review` run \
         (an object with `status` and `notes`): {0}"
    )]
    Json(#[from] serde_json::Error),
    /// The run did not end with `reviewed` or `timeout`.
    #[error("invalid notes file: expected status `reviewed` or `timeout`, found `{0}`")]
    Status(String),
}

/// The output of one earlier run, as far as it is needed here.
#[derive(Deserialize)]
struct Run {
    status: String,
    #[serde(default)]
    notes: Vec<Note>,
}

/// Reads the JSON output of one earlier `review` run.
///
/// The status must be `reviewed` or `timeout`. A missing `notes` list is an empty list.
/// The agent merges the notes of several runs itself.
///
/// # Errors
///
/// Returns [`EarlierError`] when the text is not valid JSON of that shape
/// or when the status is another one (`answered`, `dismissed` or unknown).
pub fn parse(json: &str) -> Result<Vec<Note>, EarlierError> {
    let run: Run = serde_json::from_str(json)?;
    match run.status.as_str() {
        "reviewed" | "timeout" => Ok(run.notes),
        _ => Err(EarlierError::Status(run.status)),
    }
}

/// An earlier note and its place in the new document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed {
    /// The note of the earlier run.
    pub note: Note,
    /// The index into [`Document::blocks`], or `None` when no block was found.
    pub block: Option<usize>,
    /// The block was found by its address only: its text no longer contains the quote.
    pub changed: bool,
}

/// Finds the block of each note in the new document.
///
/// For automatic Gantt IDs, first try the unique task in that chart with the same displayed quote.
/// The result has the order of the notes. A note goes to the first match:
/// 1. the block with the same address that still contains the quote;
/// 2. the only block of the document that contains the quote;
/// 3. the block with the same address (`changed` is true);
/// 4. of the blocks that contain the quote, the only one whose whole text equals it;
/// 5. no block.
///
/// Rule 4 finds a diagram node after its Mermaid id changed: the edges of the node contain its
/// label too, but only the node has the label as its whole text.
///
/// A note on a node or an edge does not look for its quote in a whole diagram block.
/// The text of a whole diagram is its source and contains each label too.
///
/// A note without a quote, or with a blank one, goes to the block with its address, or to no block.
#[must_use]
pub fn place(doc: &Document, notes: Vec<Note>) -> Vec<Placed> {
    let index = TextIndex::new(doc);
    notes
        .into_iter()
        .map(|note| {
            let (block, changed) = find(doc, &index, &note);
            Placed {
                note,
                block,
                changed,
            }
        })
        .collect()
}

fn find(doc: &Document, index: &TextIndex, note: &Note) -> (Option<usize>, bool) {
    let same_at = doc.blocks.iter().position(|b| b.at == note.at);
    let Some(quote) = note
        .quote
        .as_deref()
        .map(collapse)
        .filter(|q| !q.is_empty())
    else {
        return (same_at, false);
    };
    let part = is_part(&note.at);
    let hits: Vec<usize> = index
        .blocks_with(&quote)
        .into_iter()
        .filter(|&i| !part || doc.blocks.get(i).is_some_and(|b| !is_diagram(&b.at)))
        .collect();
    // A row inserted above a Gantt task changes its automatic ID.
    if let Some((diagram, id)) = note.at.rsplit_once("/node:gantt_")
        && id.parse::<usize>().is_ok()
        && doc.blocks.iter().any(|b| {
            b.at == diagram
                && b.text.split_whitespace().next() == Some("gantt")
                && !b.text.contains(&format!("gantt_{id}"))
        })
    {
        let mut exact = hits.iter().copied().filter(|&i| {
            let b = &doc.blocks[i];
            b.at.rsplit_once("/node:")
                .is_some_and(|(parent, _)| parent == diagram)
                && collapse(&b.text)
                    .chars()
                    .take(crate::markdown::QUOTE_CHARS)
                    .collect::<String>()
                    .trim_end()
                    == quote
        });
        if let (Some(i), None) = (exact.next(), exact.next()) {
            return (Some(i), false);
        }
    }
    if let Some(i) = same_at.filter(|i| hits.contains(i)) {
        return (Some(i), false);
    }
    if let [only] = hits[..] {
        return (Some(only), false);
    }
    if same_at.is_some() {
        return (same_at, true);
    }
    let equal: Vec<usize> = hits
        .into_iter()
        .filter(|&i| {
            doc.blocks
                .get(i)
                .is_some_and(|b| collapse(&b.text) == quote)
        })
        .collect();
    match equal[..] {
        [only] => (Some(only), false),
        _ => (None, false),
    }
}

/// The texts of all blocks joined with one space, and the byte range of each block in it.
struct TextIndex {
    joined: String,
    /// `(block index, start, end)` of each block with text, in document order.
    ranges: Vec<(usize, usize, usize)>,
}

impl TextIndex {
    fn new(doc: &Document) -> Self {
        let mut joined = String::new();
        let mut ranges = Vec::new();
        for (i, block) in doc.blocks.iter().enumerate() {
            if block.text.is_empty() {
                continue;
            }
            if !joined.is_empty() {
                joined.push(' ');
            }
            let start = joined.len();
            joined.push_str(&block.text);
            ranges.push((i, start, joined.len()));
        }
        Self { joined, ranges }
    }

    /// The indexes of the blocks in which a hit of the quote starts, in document order.
    fn blocks_with(&self, quote: &str) -> Vec<usize> {
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(pos) = self.joined[from..].find(quote).map(|p| p + from) {
            let block = self
                .ranges
                .iter()
                .find(|&&(_, s, e)| (s..e).contains(&pos))
                .map(|&(i, ..)| i);
            if let Some(i) = block
                && found.last() != Some(&i)
            {
                found.push(i);
            }
            // The next hit may overlap this one: step over one character only.
            from = pos + self.joined[pos..].chars().next().map_or(1, char::len_utf8);
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::Block;

    fn doc(blocks: &[(&str, &str)]) -> Document {
        Document {
            html: String::new(),
            blocks: blocks
                .iter()
                .map(|(at, text)| Block {
                    at: (*at).into(),
                    text: (*text).into(),
                    notes_at: 0,
                    section: String::new(),
                })
                .collect(),
        }
    }

    fn note(at: &str, quote: Option<&str>) -> Note {
        Note {
            at: at.into(),
            quote: quote.map(String::from),
            note: "remark".into(),
        }
    }

    fn one(d: &Document, n: Note) -> (Option<usize>, bool) {
        let placed = place(d, vec![n]);
        (placed[0].block, placed[0].changed)
    }

    #[test]
    fn step_1_same_address_with_quote() {
        let d = doc(&[("p1", "alpha beta"), ("p2", "gamma delta")]);
        assert_eq!(one(&d, note("p2", Some("delta"))), (Some(1), false));
    }

    #[test]
    fn step_1_wins_when_the_quote_is_also_in_other_blocks() {
        let d = doc(&[
            ("p1", "use Redis"),
            ("p2", "use Redis too"),
            ("p3", "use Redis"),
        ]);
        assert_eq!(one(&d, note("p2", Some("Redis"))), (Some(1), false));
    }

    #[test]
    fn step_2_only_block_with_quote_when_the_address_moved() {
        let d = doc(&[
            ("p1", "new paragraph"),
            ("p2", "alpha beta"),
            ("p3", "gamma delta"),
        ]);
        // The note was made on `p2` (gamma delta) before a paragraph was inserted.
        assert_eq!(one(&d, note("p2", Some("gamma"))), (Some(2), false));
    }

    #[test]
    fn step_3_same_address_when_two_other_blocks_have_the_quote() {
        let d = doc(&[
            ("p1", "cache one"),
            ("p2", "changed text"),
            ("p3", "cache two"),
        ]);
        assert_eq!(one(&d, note("p2", Some("cache"))), (Some(1), true));
    }

    #[test]
    fn step_3_same_address_when_no_block_has_the_quote() {
        let d = doc(&[("p1", "alpha"), ("p2", "beta")]);
        assert_eq!(one(&d, note("p1", Some("gone"))), (Some(0), true));
    }

    #[test]
    fn step_4_the_only_block_whose_whole_text_is_the_quote() {
        let d = doc(&[
            ("d/node:Store", "Cache"),
            ("d/edge:API->Store", "API -> Cache"),
            ("d/edge:Store->DB", "Cache -> DB"),
        ]);
        assert_eq!(
            one(&d, note("d/node:Cache", Some("Cache"))),
            (Some(0), false)
        );
    }

    #[test]
    fn step_3_wins_over_step_4() {
        let d = doc(&[("p1", "cache"), ("p2", "changed"), ("p3", "cache two")]);
        assert_eq!(one(&d, note("p2", Some("cache"))), (Some(1), true));
    }

    #[test]
    fn step_5_when_two_blocks_have_the_quote_as_their_whole_text() {
        let d = doc(&[("p1", "cache"), ("p2", "cache")]);
        assert_eq!(one(&d, note("p9", Some("cache"))), (None, false));
    }

    #[test]
    fn step_5_no_block() {
        let d = doc(&[("p1", "alpha"), ("p2", "beta")]);
        assert_eq!(one(&d, note("p9", Some("gone"))), (None, false));
    }

    #[test]
    fn step_5_when_two_blocks_have_the_quote_and_the_address_is_unknown() {
        let d = doc(&[("p1", "cache one"), ("p2", "cache two")]);
        assert_eq!(one(&d, note("p9", Some("cache"))), (None, false));
    }

    #[test]
    fn unknown_address_with_quote_in_one_block_is_step_2() {
        let d = doc(&[("p1", "alpha"), ("p2", "Cache layer")]);
        assert_eq!(
            one(&d, note("diagram1/node:Cache", Some("Cache"))),
            (Some(1), false)
        );
    }

    #[test]
    fn a_node_note_does_not_go_to_the_source_of_the_whole_diagram() {
        let d = doc(&[
            ("diagram1", "flowchart LR API --> Cache[(Store)]"),
            ("diagram1/node:API", "API"),
            ("diagram1/node:Cache", "Store"),
            ("diagram1/edge:API->Cache", "API -> Store"),
        ]);
        assert_eq!(
            one(&d, note("diagram1/node:Old", Some("Cache"))),
            (None, false)
        );
        assert_eq!(
            one(&d, note("x", Some("flowchart LR API"))),
            (Some(0), false)
        );
    }

    #[test]
    fn unknown_address_without_a_quote_has_no_block() {
        let d = doc(&[("p1", "alpha")]);
        assert_eq!(one(&d, note("diagram1/node:Cache", None)), (None, false));
    }

    #[test]
    fn note_without_quote_goes_to_its_address() {
        let d = doc(&[("p1", "alpha"), ("p2", "beta")]);
        assert_eq!(one(&d, note("p2", None)), (Some(1), false));
        assert_eq!(one(&d, note("p3", None)), (None, false));
    }

    #[test]
    fn blank_quote_counts_as_no_quote() {
        let d = doc(&[("p1", "alpha beta"), ("p2", "beta")]);
        assert_eq!(one(&d, note("p2", Some("  \n "))), (Some(1), false));
    }

    #[test]
    fn quote_is_normalised() {
        let d = doc(&[("p1", "alpha beta gamma")]);
        assert_eq!(
            one(&d, note("p5", Some("  beta \n\t gamma "))),
            (Some(0), false)
        );
    }

    #[test]
    fn quote_over_two_blocks_finds_its_first_block() {
        let d = doc(&[("p1", "one two"), ("p2", "three four"), ("p3", "five")]);
        assert_eq!(one(&d, note("p3", Some("two three"))), (Some(0), false));
        assert_eq!(one(&d, note("p1", Some("two three"))), (Some(0), false));
    }

    #[test]
    fn comparison_is_case_sensitive() {
        let d = doc(&[("p1", "Redis cache")]);
        assert_eq!(one(&d, note("p1", Some("redis"))), (Some(0), true));
    }

    #[test]
    fn cyrillic_quote() {
        let d = doc(&[("p1", "Привет мир"), ("p2", "Это кэш Redis и очередь")]);
        assert_eq!(one(&d, note("p7", Some("кэш  Redis"))), (Some(1), false));
        assert_eq!(one(&d, note("p1", Some("мир"))), (Some(0), false));
    }

    #[test]
    fn several_hits_in_one_block_count_once() {
        let d = doc(&[("p1", "aa aa aa"), ("p2", "beta")]);
        assert_eq!(one(&d, note("p9", Some("aa"))), (Some(0), false));
    }

    #[test]
    fn overlapping_hits_are_found() {
        let d = doc(&[("p1", "x"), ("p2", "aaa")]);
        assert_eq!(one(&d, note("p9", Some("aa"))), (Some(1), false));
    }

    #[test]
    fn result_keeps_the_order_of_the_notes() {
        let d = doc(&[("p1", "alpha"), ("p2", "beta")]);
        let placed = place(
            &d,
            vec![note("p2", None), note("p1", None), note("p9", None)],
        );
        let blocks: Vec<_> = placed.iter().map(|p| p.block).collect();
        assert_eq!(blocks, [Some(1), Some(0), None]);
        assert_eq!(placed[0].note.at, "p2");
    }

    #[test]
    fn parse_reviewed() {
        let json = r#"{"status":"reviewed","notes":[{"at":"p1","quote":"x","note":"fix"}]}"#;
        let notes = parse(json).unwrap();
        assert_eq!(
            notes,
            [Note {
                at: "p1".into(),
                quote: Some("x".into()),
                note: "fix".into()
            }]
        );
    }

    #[test]
    fn parse_reviewed_without_notes_is_empty() {
        assert_eq!(parse(r#"{"status":"reviewed"}"#).unwrap(), []);
    }

    #[test]
    fn parse_timeout_with_and_without_notes() {
        let with = parse(r#"{"status":"timeout","notes":[{"at":"p2","note":"n"}]}"#).unwrap();
        assert_eq!(with.len(), 1);
        assert_eq!(with[0].quote, None);
        assert_eq!(parse(r#"{"status":"timeout"}"#).unwrap(), []);
    }

    #[test]
    fn parse_rejects_other_status() {
        for status in ["answered", "dismissed", "weird"] {
            let err = parse(&format!(r#"{{"status":"{status}"}}"#)).unwrap_err();
            assert!(matches!(err, EarlierError::Status(ref s) if s == status));
            assert!(err.to_string().contains("`reviewed` or `timeout`"));
        }
    }

    #[test]
    fn parse_rejects_invalid_json() {
        for json in [
            "",
            "not json",
            r#"{"notes":[]}"#,
            r#"{"status":"reviewed","notes":3}"#,
        ] {
            let err = parse(json).unwrap_err();
            assert!(matches!(err, EarlierError::Json(_)));
            assert!(err.to_string().contains("expected the JSON output"));
        }
    }
}
