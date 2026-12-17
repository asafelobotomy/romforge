//! Which Dashboard cards are shown, in which order and at which size, and
//! whether the retro news banner is (setting [`key::DASHBOARD_LAYOUT`], as
//! JSON). The grid is [`COLUMNS`] wide in rows of one height; each card has
//! the least and the most it may take, so none is drawn too small to read
//! or bigger than it has things to show.

use serde::{Deserialize, Serialize};

use crate::settings::{key, row};

/// The grid's columns at its widest (a narrow window has fewer, and a wide
/// card then takes them all).
pub const COLUMNS: u8 = 4;

/// One card the Dashboard can show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct CardKind {
    /// Kept in the setting: never renamed.
    pub id: &'static str,
    pub name: &'static str,
    /// Columns and rows: least, most, and its size when first added.
    pub w: [u8; 3],
    pub h: [u8; 3],
}

/// Every card, in the order a new layout shows them: that order and those
/// sizes fill four columns with no gaps (2×5 + 1×5 + 1×5, then 1×4 + 1×4
/// + 2×4).
pub const CARDS: &[CardKind] = &[
    CardKind {
        id: "platforms",
        name: "Platforms",
        w: [1, 3, 2],
        h: [3, 9, 5],
    },
    CardKind {
        id: "bios",
        name: "BIOS check",
        w: [1, 2, 1],
        h: [3, 7, 5],
    },
    CardKind {
        id: "storage",
        name: "Disk space",
        w: [1, 2, 1],
        h: [3, 6, 5],
    },
    CardKind {
        id: "saves",
        name: "Save files",
        w: [1, 2, 1],
        h: [2, 5, 4],
    },
    CardKind {
        id: "convert",
        name: "Left to convert",
        w: [1, 2, 1],
        h: [2, 6, 4],
    },
    CardKind {
        id: "recent",
        name: "New arrivals",
        w: [1, 3, 2],
        h: [2, 6, 4],
    },
];

pub fn card(id: &str) -> Option<&'static CardKind> {
    CARDS.iter().find(|c| c.id == id)
}

/// One card on the Dashboard.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub id: String,
    pub w: u8,
    pub h: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layout {
    /// In the order they are drawn; a card not listed is hidden.
    pub cards: Vec<Placed>,
    /// The retro news banner under the scoreboard.
    pub news: bool,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            cards: CARDS
                .iter()
                .map(|c| Placed {
                    id: c.id.to_owned(),
                    w: c.w[2],
                    h: c.h[2],
                })
                .collect(),
            news: true,
        }
    }
}

impl Layout {
    /// Only cards it knows, each once, each within its least and most.
    pub fn cleaned(&self) -> Layout {
        let mut seen = std::collections::HashSet::new();
        let cards = self
            .cards
            .iter()
            .filter_map(|p| {
                let k = card(&p.id)?;
                seen.insert(k.id).then(|| Placed {
                    id: k.id.to_owned(),
                    w: p.w.clamp(k.w[0], k.w[1]),
                    h: p.h.clamp(k.h[0], k.h[1]),
                })
            })
            .collect();
        Layout {
            cards,
            news: self.news,
        }
    }
}

/// The layout kept, or the default one.
pub fn load(conn: &rusqlite::Connection) -> rusqlite::Result<Layout> {
    Ok(row::get(conn, key::DASHBOARD_LAYOUT)?
        .and_then(|t| serde_json::from_str::<Layout>(&t).ok())
        .map(|l| l.cleaned())
        .unwrap_or_default())
}

/// Keep `layout`, cleaned; returns what was kept.
pub fn save(conn: &rusqlite::Connection, layout: &Layout) -> rusqlite::Result<Layout> {
    let l = layout.cleaned();
    let json = serde_json::to_string(&l).unwrap_or_default();
    row::set(conn, key::DASHBOARD_LAYOUT, &json)?;
    Ok(l)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_fills_the_columns() {
        let l = Layout::default();
        let area: u32 = l.cards.iter().map(|c| u32::from(c.w) * u32::from(c.h)).sum();
        assert_eq!(
            area,
            u32::from(COLUMNS) * 9,
            "two bands of rows, 5 and 4 high, no holes"
        );
        for c in CARDS {
            assert!(
                c.w[0] <= c.w[2] && c.w[2] <= c.w[1] && c.w[1] <= COLUMNS,
                "{}",
                c.id
            );
            assert!(c.h[0] <= c.h[2] && c.h[2] <= c.h[1], "{}", c.id);
        }
    }

    #[test]
    fn cleaning_drops_unknown_and_twice_and_clamps() {
        let p = |id: &str, w, h| Placed { id: id.into(), w, h };
        let l = Layout {
            cards: vec![
                p("bios", 9, 0),
                p("nope", 1, 1),
                p("bios", 1, 3),
                p("saves", 2, 2),
            ],
            news: false,
        };
        assert_eq!(
            l.cleaned(),
            Layout {
                cards: vec![p("bios", 2, 3), p("saves", 2, 2)],
                news: false
            }
        );
    }

    #[test]
    fn kept_and_read_back() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute("CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT)", [])
            .unwrap();
        assert_eq!(load(&conn).unwrap(), Layout::default());
        let mine = Layout {
            cards: vec![Placed {
                id: "recent".into(),
                w: 3,
                h: 2,
            }],
            news: false,
        };
        assert_eq!(save(&conn, &mine).unwrap(), mine);
        assert_eq!(load(&conn).unwrap(), mine);
        row::set(&conn, key::DASHBOARD_LAYOUT, "not json").unwrap();
        assert_eq!(
            load(&conn).unwrap(),
            Layout::default(),
            "a broken value: the default"
        );
    }
}
