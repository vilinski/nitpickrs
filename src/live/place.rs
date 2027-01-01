//! The places of the messages: where a block is after an edit, and which new discussion belongs to
//! which message.

use crate::markdown::Block;
use crate::markdown::discussion::{Plan, parts};

/// The type of a block: the last part of its address without the number or the name.
fn kind(at: &str) -> &str {
    let last = at.rsplit('/').next().unwrap_or(at);
    last.split_once(':').map_or_else(
        || last.trim_end_matches(|c: char| c.is_ascii_digit()),
        |(kind, _)| kind,
    )
}

/// The address of the section of a block. A part of a diagram belongs to the section of the diagram.
fn section(at: &str) -> &str {
    let parent = |at: &'_ str| at.rfind('/').unwrap_or(0);
    let up = &at[..parent(at)];
    if matches!(kind(at), "node" | "edge") {
        &up[..parent(up)]
    } else {
        up
    }
}

/// The new address of a block that an edit moved. `None` when the block is gone.
///
/// It is a block of the same type with the same text. A discussion can also have new messages
/// at its end. Of several equal blocks, it is the one with the same number in the section. A block
/// in another section counts only when the plan has as many equal blocks as before: else it can be
/// a copy of a removed block.
pub(super) fn moved(old: &[Block], new: &[Block], at: &str) -> Option<String> {
    let place = old.iter().position(|b| b.at == at)?;
    let block = &old[place];
    let kind_of = kind(at);
    let same = |b: &&Block| {
        kind(&b.at) == kind_of
            && (b.text == block.text || (kind_of == "d" && b.text.starts_with(&block.text)))
    };
    let near = |b: &&Block| section(&b.at) == section(at) && same(b);
    let mut equal = new.iter().filter(near);
    let number = old[..place].iter().filter(near).count();
    let found = equal.clone().nth(number).or_else(|| equal.next_back());
    let found = found.or_else(|| {
        let number = old[..place].iter().filter(same).count();
        let all = new.iter().filter(same);
        (all.clone().count() == old.iter().filter(same).count())
            .then(|| all.clone().nth(number))
            .flatten()
    })?;
    Some(found.at.clone())
}

/// The addresses of the discussions of the new plan that got a copy of this text.
pub(super) fn fresh(old: &Plan, new: &Plan, text: &str) -> Vec<String> {
    let mut places: Vec<String> = copies(new, text).map(String::from).collect();
    for at in copies(old, text) {
        let now = moved(&old.document.blocks, &new.document.blocks, at);
        if let Some(i) = now.and_then(|now| places.iter().position(|p| *p == now)) {
            places.remove(i);
        }
    }
    places
}

/// The address of the discussion of each copy of this text.
pub(super) fn copies<'a>(plan: &'a Plan, text: &'a str) -> impl Iterator<Item = &'a str> {
    let said = plan.messages.iter();
    said.flat_map(move |m| parts(&m.lines, text).into_iter().map(|_| m.at.as_str()))
}

/// How far a discussion is from the block of a message: 0 for the discussion itself or the block
/// directly above it, 1 for the same section, 2 for another one.
pub(super) fn distance(blocks: &[Block], discussion: &str, at: &str) -> u8 {
    let above = blocks
        .iter()
        .take_while(|b| b.at != discussion)
        // The parts of a diagram come after the diagram.
        .filter(|b| match kind(&b.at) {
            "d" => false,
            "node" | "edge" => b.at == at,
            _ => true,
        })
        .last();
    if discussion == at || above.is_some_and(|b| b.at == at) {
        0
    } else {
        2 - u8::from(section(discussion) == section(at) || section(discussion) == at)
    }
}

#[cfg(test)]
mod tests {
    use super::moved;
    use crate::markdown::render;

    fn check(old: &str, new: &str, pairs: &[(&str, Option<&str>)]) {
        let (old, new) = (render(old).blocks, render(new).blocks);
        for (at, to) in pairs {
            assert_eq!(moved(&old, &new, at).as_deref(), *to, "{at}");
        }
    }

    #[test]
    fn a_moved_block_has_the_same_type_and_text() {
        check(
            "## A\n\nsame\n\nsame\n\n- same\n",
            "## A\n\nfirst\n\nsame\n\nsame\n\n- x\n- same\n",
            &[
                ("h2:A/p1", Some("h2:A/p2")),
                ("h2:A/p2", Some("h2:A/p3")),
                ("h2:A/li1", Some("h2:A/li2")),
                ("h2:A", Some("h2:A")),
                ("h2:A/p9", None),
            ],
        );
        check(
            "## A\n\none\n\n## B\n",
            "## A\n\n## B\n\none\n",
            &[("h2:A/p1", Some("h2:B/p1"))],
        );
    }

    #[test]
    fn a_copy_in_another_section_does_not_replace_a_removed_block() {
        let both = "## A\n\nsame\n\n## B\n\nsame\n";
        check(
            both,
            "## A\n\nsame\n\n## B\n",
            &[("h2:A/p1", Some("h2:A/p1")), ("h2:B/p1", None)],
        );
        check(
            both,
            "## A\n\n## B\n\nsame\n",
            &[("h2:A/p1", None), ("h2:B/p1", Some("h2:B/p1"))],
        );
    }
}
