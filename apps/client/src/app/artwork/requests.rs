use std::{collections::HashSet, ops::Range};

#[derive(Default)]
pub(in crate::app) struct Requests {
    pub visible: HashSet<String>,
    nearby: Vec<String>,
    next: usize,
}

impl Requests {
    pub fn include(&mut self, url: Option<&str>) {
        self.visible.extend(url.map(str::to_owned));
    }

    pub fn extend<T>(
        &mut self,
        items: &[T],
        visible: &Range<usize>,
        margin: usize,
        url: impl Fn(&T) -> Option<String>,
    ) {
        let start = visible.start.min(items.len());
        let end = visible.end.clamp(start, items.len());
        self.visible
            .extend(items[start..end].iter().filter_map(&url));
        for offset in 0..margin {
            if let Some(item) = items.get(end + offset) {
                self.nearby.extend(url(item));
            }
            if let Some(index) = start.checked_sub(offset + 1) {
                self.nearby.extend(url(&items[index]));
            }
        }
    }

    pub fn nearby(&self, url: &str) -> bool {
        self.nearby.iter().any(|item| item == url)
    }

    pub fn next_prefetch(&mut self) -> Option<String> {
        let url = self.nearby.get(self.next)?;
        self.next += 1;
        Some(url.clone())
    }

    pub fn cancel_prefetch(&mut self) {
        self.nearby.clear();
        self.next = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_nearest_neighbors_after_all_visible_rows() {
        let items: Vec<_> = (0..100).collect();
        let mut requests = Requests::default();
        requests.extend(&items, &(10..80), 2, |item| Some(item.to_string()));
        assert_eq!(requests.visible.len(), 70);
        assert!(requests.visible.contains("79"));
        assert_eq!(requests.nearby, ["80", "9", "81", "8"]);
    }

    #[test]
    fn bounds_initial_and_truncated_windows() {
        let mut requests = Requests::default();
        requests.extend(&[1, 2], &(0..0), 8, |item| Some(item.to_string()));
        assert!(requests.visible.is_empty());
        assert_eq!(requests.nearby, ["1", "2"]);
        let mut requests = Requests::default();
        requests.extend(&[1, 2], &(1..10), 8, |item| Some(item.to_string()));
        assert_eq!(requests.visible, HashSet::from(["2".to_string()]));
        assert_eq!(requests.nearby, ["1"]);
    }
}
