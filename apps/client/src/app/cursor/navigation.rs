use super::Target;
use crate::config::keybindings::Command;
use gpui::UniformListScrollHandle;

pub(in crate::app) fn page_rows(scroll: &UniformListScrollHandle, total: usize) -> usize {
    let Some(size) = scroll.0.borrow().last_item_size else {
        return 1;
    };
    // UniformList reports the viewport and the entire content in last_item_size.
    visible_rows(
        f32::from(size.item.height),
        f32::from(size.contents.height),
        total,
    )
}

fn visible_rows(viewport: f32, content: f32, total: usize) -> usize {
    if content <= 0. || total == 0 {
        return 1;
    }
    ((viewport * total as f32 / content).floor() as usize).clamp(1, total)
}

pub(in crate::app) fn advance(
    targets: &[Target],
    current: Target,
    command: Command,
    columns: usize,
    rows: usize,
) -> Option<Target> {
    use Command::*;
    let end = targets.len().checked_sub(1)?;
    let index = targets.iter().position(|t| *t == current).unwrap_or(0);
    let next = match command {
        Next => (index + 1) % targets.len(),
        Previous => {
            if index == 0 {
                end
            } else {
                index - 1
            }
        }
        First | Last | PageUp | PageDown => {
            let group = |t: &Target| std::mem::discriminant(t) == std::mem::discriminant(&current);
            let (start, stop) = match current {
                Target::Item(_) | Target::Saved(_) | Target::Entry(_) => (
                    targets.iter().position(group)?,
                    targets.iter().rposition(group)?,
                ),
                _ => (0, end),
            };
            match command {
                First => start,
                Last => stop,
                PageUp => index.saturating_sub(rows * columns).max(start),
                _ => (index + rows * columns).min(stop),
            }
        }
        Up | Down if columns > 1 && matches!(current, Target::Item(_)) => {
            let Target::Item(cell) = current else {
                unreachable!()
            };
            let row = cell / columns;
            let first = targets.iter().position(|t| matches!(t, Target::Item(_)))?;
            let last = targets.iter().rposition(|t| matches!(t, Target::Item(_)))?;
            targets
                .iter()
                .enumerate()
                .filter_map(|(index, target)| {
                    let Target::Item(other) = *target else {
                        return None;
                    };
                    let other_row = other / columns;
                    let ahead = if command == Up {
                        other_row < row
                    } else {
                        other_row > row
                    };
                    ahead.then_some((
                        other_row.abs_diff(row),
                        (other % columns).abs_diff(cell % columns),
                        index,
                    ))
                })
                .min()
                .map(|(_, _, index)| index)
                .unwrap_or_else(|| {
                    if command == Up {
                        first.saturating_sub(1)
                    } else {
                        (last + 1).min(end)
                    }
                })
        }
        Left | Up => index.saturating_sub(1),
        Right | Down => (index + 1).min(end),
        _ => index,
    };
    Some(targets[next])
}

#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;
    use Target::Item;

    #[test]
    fn page_distance_uses_complete_rows_and_never_stalls() {
        assert_eq!(visible_rows(530., 5200., 100), 10);
        assert_eq!(visible_rows(30., 5200., 100), 1);
        assert_eq!(visible_rows(530., 104., 2), 2);
        assert_eq!(visible_rows(0., 0., 0), 1);
    }

    #[test]
    fn grid_skips_rows_without_enabled_targets() {
        let items = [Item(0), Item(1), Item(7), Item(8)];
        assert_eq!(advance(&items, Item(1), Down, 3, 1), Some(Item(7)));
        assert_eq!(advance(&items, Item(8), Up, 3, 1), Some(Item(1)));
    }

    #[test]
    fn grid_keeps_columns_and_clamps_short_final_row() {
        let items = [Target::Search, Item(0), Item(1), Item(2), Item(3), Item(4)];
        assert_eq!(advance(&items, Item(2), Down, 3, 2), Some(Item(4)));
        assert_eq!(advance(&items, Item(4), Up, 3, 2), Some(Item(1)));
        assert_eq!(advance(&items, Item(0), PageDown, 3, 2), Some(Item(4)));
        assert_eq!(advance(&items, Item(4), Last, 3, 2), Some(Item(4)));
        assert_eq!(
            advance(&items, Target::Search, Previous, 3, 2),
            Some(Item(4))
        );
        assert_eq!(advance(&[], Item(0), Up, 1, 1), None);
    }
}
