//! Draw each period or task as a group. Its label can be outside the shape.
//! The renderer supplies dates and positions. The page supplies all colors.

use super::{DiagramError, Item, Rendered, clean, mark};
use crate::page::escape;
use mermaid_rs_renderer::{
    DiagramKind, Graph, compute_layout,
    ir::GanttStatus,
    layout::{DiagramData, GanttLayout},
};
use std::fmt::Write as _;

/// The drawing and the source items share the same group indices.
#[derive(Default)]
struct Chart {
    body: String,
    items: Vec<Item>,
}

impl Chart {
    fn label(&mut self, x: usize, y: usize, text: &str) {
        let _ = write!(
            self.body,
            r#"<text x="{x}" y="{y}" font-family="sans-serif" font-size="14" fill="var(--dg-tx)">{}</text>"#,
            escape(text)
        );
    }
    fn start(&mut self, block: &str, id: &str, text: String) {
        let _ = write!(self.body, r#"<g data-index="{}">"#, self.items.len());
        self.items.push(Item {
            at: format!("{block}/node:{id}"),
            text,
        });
    }
    fn bar(&mut self, x: usize, y: usize, width: usize, height: usize, color: char) {
        let _ = write!(
            self.body,
            r#"<rect x="{x}" y="{y}" width="{width}" height="{height}" rx="5" fill="var(--dg-{color}f)" stroke="var(--dg-{color}s)"/>"#
        );
    }
}

/// Reserve space for wide characters even without system fonts.
fn width(s: &str) -> usize {
    s.chars()
        .map(|c| {
            if (c.is_ascii_lowercase() && !matches!(c, 'm' | 'w')) || c.is_ascii_digit() {
                10
            } else {
                16
            }
        })
        .sum::<usize>()
        + 24
}

/// Give each section a row. A period and all its events form one card.
fn timeline(chart: &mut Chart, graph: &Graph, block: &str) -> (usize, usize) {
    let mut y = 14;
    let mut right = 0;
    if let Some(title) = &graph.timeline.title {
        chart.label(12, y + 14, title);
        right = width(title);
        y += 32;
    }
    let mut events = graph.timeline.events.iter().enumerate().peekable();
    while let Some((_, first)) = events.peek().copied() {
        if let Some(section) = &first.section {
            chart.label(12, y + 14, section);
            right = right.max(width(section));
            y += 24;
        }
        let mut x = 12;
        let mut bottom = y;
        while let Some((i, event)) = events.next_if(|(_, e)| e.section == first.section) {
            let lines = std::iter::once(&event.time)
                .chain(&event.events)
                .collect::<Vec<_>>();
            let bar_width = lines
                .iter()
                .map(|line| width(line))
                .max()
                .unwrap_or(0)
                .max(156);
            // Wrap long sections before the page scales the text down.
            if x > 12 && x + bar_width > 700 {
                right = right.max(x);
                x = 12;
                y = bottom + 14;
            }
            let card_height = lines.len() * 20 + 16;
            let text = lines
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            chart.start(block, &format!("{}:{}", i + 1, event.time), text);
            chart.bar(
                x,
                y,
                bar_width,
                card_height,
                ['b', 'g', 'a', 'v', 'p'][i % 5],
            );
            for (j, line) in lines.iter().enumerate() {
                chart.label(x + 10, y + 23 + j * 20, line);
            }
            chart.body.push_str("</g>");
            bottom = bottom.max(y + card_height);
            x += bar_width + 14;
        }
        right = right.max(x);
        y = bottom + 20;
    }
    (right, y)
}

/// Use a separate label
/// column so a short task and a milestone have the same click target as their text.
fn gantt(chart: &mut Chart, graph: &Graph, layout: &GanttLayout, block: &str) -> (usize, usize) {
    let mut y = 14;
    let mut right = 0;
    if let Some(title) = &graph.gantt_title {
        chart.label(12, y + 14, title);
        right = width(title);
        y += 32;
    }
    let left = graph
        .gantt_tasks
        .iter()
        .map(|t| width(&t.label))
        .max()
        .unwrap_or(0)
        .max(128);
    let mut section = None;
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Round nonnegative chart positions to whole SVG pixels."
    )]
    let scale = |v: f32| {
        ((v - layout.chart_x) * 480.0 / layout.chart_width)
            .clamp(0.0, 480.0)
            .round() as usize
    };
    for (task, bar) in graph.gantt_tasks.iter().zip(&layout.tasks) {
        if task.section.as_ref() != section {
            section = task.section.as_ref();
            if let Some(name) = section {
                chart.label(12, y + 17, name);
                right = right.max(width(name));
                y += 28;
            }
        }
        let x = left + scale(bar.x);
        let bar_width = scale(bar.x + bar.width).saturating_sub(scale(bar.x)).max(4);
        chart.start(block, &task.id, task.label.clone());
        let color = match task.status {
            Some(GanttStatus::Done) => 'g',
            Some(GanttStatus::Active) => 'a',
            Some(GanttStatus::Crit) => 'p',
            Some(GanttStatus::Milestone) => 'v',
            None => 'b',
        };
        if matches!(task.status, Some(GanttStatus::Milestone)) {
            let _ = write!(
                chart.body,
                r#"<polygon points="{x},{y} {},{} {x},{} {},{}" fill="var(--dg-vf)" stroke="var(--dg-vs)"/>"#,
                x + 10,
                y + 10,
                y + 20,
                x - 10,
                y + 10
            );
        } else {
            chart.bar(x, y, bar_width, 20, color);
        }
        chart.label(16, y + 15, &task.label);
        chart.body.push_str("</g>");
        right = right.max(x + bar_width + 18);
        y += 30;
    }
    let mut next = 0;
    for tick in &layout.ticks {
        let x = left + scale(tick.x);
        if x >= next && !tick.label.is_empty() {
            let _ = write!(
                chart.body,
                r#"<line x1="{x}" x2="{x}" y1="{y}" y2="{}" stroke="var(--dg-ln)"/>"#,
                y + 6
            );
            chart.label(x, y + 24, &tick.label);
            next = x + width(&tick.label);
            right = right.max(next);
        }
    }
    (right.max(left + 496), y + 36)
}

/// The layout does not keep task IDs. Send the source position as the label.
/// Restore the order before pairing each bar with its original label and ID.
fn order(layout: &mut GanttLayout) -> Result<(), DiagramError> {
    let index = |task: &mermaid_rs_renderer::layout::GanttTaskLayout| {
        task.label
            .lines
            .first()
            .and_then(|line| line.parse::<usize>().ok())
    };
    layout.tasks.sort_by_key(index);
    if layout
        .tasks
        .iter()
        .enumerate()
        .any(|(i, task)| index(task) != Some(i))
    {
        return Err(DiagramError::Parse(
            "cannot match Gantt tasks to bars".into(),
        ));
    }
    Ok(())
}

/// Clean the drawing before it enters the page.
pub(super) fn render(
    mut graph: Graph,
    block: &str,
    notes: bool,
    number: usize,
) -> Result<Rendered, DiagramError> {
    let mut chart = Chart::default();
    let (w, h) = match graph.kind {
        DiagramKind::Timeline if !graph.timeline.events.is_empty() => {
            timeline(&mut chart, &graph, block)
        }
        DiagramKind::Gantt if !graph.gantt_tasks.is_empty() => {
            let mut ids = std::collections::HashSet::new();
            if graph.gantt_tasks.iter().any(|task| !ids.insert(&task.id)) {
                return Err(DiagramError::Parse("duplicate Gantt task ID".into()));
            }
            let labels = graph
                .gantt_tasks
                .iter_mut()
                .enumerate()
                .map(|(i, task)| std::mem::replace(&mut task.label, i.to_string()))
                .collect::<Vec<_>>();
            let layout = compute_layout(
                &graph,
                &super::theme::theme(graph.kind),
                &super::theme::layout(),
            );
            let DiagramData::Gantt(mut bars) = layout.diagram else {
                return Err(DiagramError::Parse("missing Gantt layout".into()));
            };
            if bars.tasks.len() != labels.len() {
                return Err(DiagramError::Parse("missing Gantt task".into()));
            }
            order(&mut bars)?;
            for (task, label) in graph.gantt_tasks.iter_mut().zip(labels) {
                task.label = label;
            }
            gantt(&mut chart, &graph, &bars, block)
        }
        _ => return Err(DiagramError::Parse("empty schedule".into())),
    };
    let raw = format!(
        r#"<svg width="{w}" height="{h}" viewBox="0 0 {w} {h}">{}</svg>"#,
        chart.body
    );
    let groups = chart.items.iter().map(mark).collect::<Vec<_>>();
    let svg = clean::with_groups(
        &raw,
        &clean::Marks {
            number,
            notes,
            edges: &[],
            nodes: &[],
        },
        &groups,
    )?;
    Ok(Rendered {
        svg,
        items: chart.items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_order_does_not_change_the_source_task() {
        let graph =
            mermaid_rs_renderer::parse_mermaid("gantt\n0 :a, 2026-01-03, 1d\n1 :b, 2026-01-01, 2d")
                .unwrap()
                .graph;
        let layout = compute_layout(
            &graph,
            &crate::diagram::theme::theme(graph.kind),
            &crate::diagram::theme::layout(),
        );
        let DiagramData::Gantt(mut bars) = layout.diagram else {
            panic!("missing bars")
        };
        bars.tasks.reverse();
        order(&mut bars).unwrap();
        assert_eq!(bars.tasks[0].label.lines, ["0"]);
        assert!(bars.tasks[0].x > bars.tasks[1].x);
    }
}
