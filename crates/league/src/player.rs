//! League players: identity, body, ratings, moves, injury status, and the
//! sim profile they play with.
//!
//! Generation: a player of quality `q` (0 an average starter, 1 per σ;
//! `ratings::generate`) with a body drawn around his position's size
//! (`HEIGHT_SD`, `WEIGHT_SD`). There's no hidden potential (D20): what the
//! ratings show is what plays, and training moves them.

use serde::{Deserialize, Serialize};
use sim::players::Position;
use sim::rng::Pcg32;
use sim::skills::Profile;

use crate::names;
use crate::ratings::{self, Attr, Body, Move, Ratings, Style};

const HEIGHT_SD: f32 = 1.8;
const WEIGHT_SD: f32 = 12.0;

/// Where a drafted player went.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftSlot {
    pub round: u8,
    /// Overall pick, from 1.
    pub pick: u16,
    pub team: usize,
}

/// Every position a player can be moved to, as shown (the lines by
/// build).
pub const POSITION_LABELS: [&str; 14] = [
    "QB", "RB", "WR", "TE", "OT", "OG", "C", "DE", "DT", "LB", "CB", "S", "K", "P",
];

/// A shown position's position and line build ("OG": OL, a guard).
pub fn parse_label(label: &str) -> Option<(Position, Option<Style>)> {
    Some(match label {
        "OT" => (Position::Ol, Some(Style::Tackle)),
        "OG" => (Position::Ol, Some(Style::Guard)),
        "C" => (Position::Ol, Some(Style::Center)),
        "DE" => (Position::Dl, Some(Style::Edge)),
        "DT" => (Position::Dl, Some(Style::Interior)),
        "OL" | "DL" => return None,
        _ => (
            Position::ALL.into_iter().find(|p| p.label() == label)?,
            None,
        ),
    })
}

/// A position as shown: DE and DT, OT, OG and C for the lines.
pub fn label_of(position: Position, style: Option<Style>) -> &'static str {
    match style {
        Some(Style::Edge) => "DE",
        Some(Style::Interior) => "DT",
        Some(Style::Tackle) => "OT",
        Some(Style::Guard) => "OG",
        Some(Style::Center) => "C",
        None => position.label(),
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Player {
    pub id: u32,
    pub name: String,
    pub number: u8,
    pub position: Position,
    /// Line build: ends and tackles, or tackles, guards and centers.
    pub style: Option<Style>,
    /// Inches.
    pub height: f32,
    /// Pounds.
    pub weight: f32,
    #[serde(with = "ratings::as_list")]
    pub ratings: Ratings,
    pub moves: Vec<Move>,
    pub team: Option<usize>,
    /// Came through this run's draft.
    pub rookie: bool,
    pub drafted: Option<DraftSlot>,
    /// Games still to miss through injury.
    pub out: u8,
    /// His ratings when he was made, which is where his season started:
    /// only practice changes them. Empty in saves from before it was kept.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub start: Vec<f32>,
    /// The position (and line build) he came in at, once he's been moved
    /// off it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub natural: Option<(Position, Option<Style>)>,
}

/// A body for a new player at `position`: (height, weight), drawn around
/// its means. Stronger players carry a little more weight.
pub(crate) fn draw_body(
    position: Position,
    style: Option<Style>,
    r: &Ratings,
    rng: &mut Pcg32,
) -> (f32, f32) {
    let (h, w) = ratings::body_mean(position, style);
    let height = (h + rng.normal() * HEIGHT_SD).round();
    let strength = r[Attr::Str as usize] - ratings::mean(position, style)[Attr::Str as usize];
    let weight = (w + rng.normal() * WEIGHT_SD + strength * 40.0).round();
    (height, weight)
}

/// A player's season of practice ([`Player::season_gains`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SeasonGains {
    /// His OVR at the start, at his position now.
    pub ovr: u8,
    /// Each rating that grew, and by how much (0–1 scale).
    pub attrs: Vec<(Attr, f32)>,
    pub moves: Vec<Move>,
}

impl Player {
    /// A new player of quality `q` (ratings, body and name from `rng`).
    pub fn generate(
        id: u32,
        position: Position,
        style: Option<Style>,
        q: f32,
        rng: &mut Pcg32,
    ) -> Self {
        let r = ratings::generate(position, style, q, rng);
        Self::with_ratings(id, position, style, r, rng)
    }

    pub fn with_ratings(
        id: u32,
        position: Position,
        style: Option<Style>,
        r: Ratings,
        rng: &mut Pcg32,
    ) -> Self {
        let (height, weight) = draw_body(position, style, &r, rng);
        let mut p = Self {
            id,
            name: names::player_name(rng),
            number: 0,
            position,
            style,
            height,
            weight,
            ratings: r,
            moves: Vec::new(),
            team: None,
            rookie: false,
            drafted: None,
            out: 0,
            start: r.to_vec(),
            natural: None,
        };
        p.unlock();
        p
    }

    /// Adds any moves his ratings have earned; returns the new ones.
    pub fn unlock(&mut self) -> Vec<Move> {
        let carrier = matches!(
            self.position,
            Position::Qb | Position::Rb | Position::Wr | Position::Te
        );
        let mut new = Vec::new();
        if !carrier {
            return new;
        }
        for m in Move::ALL {
            if !self.moves.contains(&m) && m.earned(&self.ratings) {
                self.moves.push(m);
                new.push(m);
            }
        }
        new
    }

    pub fn rating(&self, a: Attr) -> f32 {
        self.ratings[a as usize]
    }

    pub fn ovr(&self) -> u8 {
        ratings::ovr(&self.body(), &self.ratings)
    }

    /// His OVR before rounding, for team ratings.
    pub fn ovr_exact(&self) -> f32 {
        ratings::ovr_exact(&self.body(), &self.ratings)
    }

    /// [`Player::start_ovr`] before rounding.
    pub fn start_ovr_exact(&self) -> f32 {
        self.start_ratings().map_or(self.ovr_exact(), |start| {
            ratings::ovr_exact(&self.body(), &start)
        })
    }

    /// His OVR before rounding as he was drafted: his ratings at the
    /// season's start, at the position he came in at.
    pub fn drafted_ovr_exact(&self) -> f32 {
        let (position, style) = self.came_in_at();
        let body = Body {
            position,
            style,
            ..self.body()
        };
        ratings::ovr_exact(&body, &self.start_ratings().unwrap_or(self.ratings))
    }

    /// The position (and line build) he came in at.
    pub fn came_in_at(&self) -> (Position, Option<Style>) {
        self.natural.unwrap_or((self.position, self.style))
    }

    /// His OVR if he played `position` (and line build).
    pub fn ovr_at(&self, position: Position, style: Option<Style>) -> u8 {
        let body = Body {
            position,
            style,
            ..self.body()
        };
        ratings::ovr(&body, &self.ratings)
    }

    /// His body, at his position.
    pub fn body(&self) -> Body {
        Body {
            position: self.position,
            style: self.style,
            height: self.height,
            weight: self.weight,
        }
    }

    /// Moves him to `position` (and build), remembering where he came in.
    pub fn move_to(&mut self, position: Position, style: Option<Style>) {
        let here = (self.position, self.style);
        if self.natural.is_none() {
            self.natural = Some(here);
        }
        if self.natural == Some((position, style)) {
            self.natural = None;
        }
        self.position = position;
        self.style = style;
    }

    /// His ratings at the season's start, if the save kept them.
    pub fn start_ratings(&self) -> Option<Ratings> {
        ratings::as_list::filled(self.start.clone())
    }

    /// His OVR at the season's start, at his position now (his OVR now if
    /// the save didn't keep his start).
    pub fn start_ovr(&self) -> u8 {
        self.start_ratings()
            .map_or(self.ovr(), |start| ratings::ovr(&self.body(), &start))
    }

    /// What the season has done for him. `None` if the save didn't keep
    /// his start.
    pub fn season_gains(&self) -> Option<SeasonGains> {
        let start = self.start_ratings()?;
        let attrs = Attr::ALL
            .iter()
            .map(|&a| (a, self.rating(a) - start[a as usize]))
            .filter(|&(_, g)| g > 1e-6)
            .collect();
        let moves = self
            .moves
            .iter()
            .copied()
            .filter(|m| !m.earned(&start))
            .collect();
        Some(SeasonGains {
            ovr: ratings::ovr(&self.body(), &start),
            attrs,
            moves,
        })
    }

    /// The position as shown: DE and DT, OT, OG and C for the lines.
    pub fn position_label(&self) -> &'static str {
        label_of(self.position, self.style)
    }

    /// "J. Smith".
    pub fn short_name(&self) -> String {
        let mut parts = self.name.splitn(2, ' ');
        let first = parts.next().unwrap_or("");
        let last = parts.next().unwrap_or("");
        format!("{}. {last}", first.chars().next().unwrap_or('?'))
    }

    /// The sim profile, with `bonus` added to his ratings (this week's
    /// game-plan install).
    pub fn profile(&self, bonus: &Ratings) -> Profile {
        let r: Ratings = core::array::from_fn(|i| (self.ratings[i] + bonus[i]).clamp(0.0, 1.0));
        ratings::profile(self.id, &self.body(), &r, &self.moves)
    }
}

/// A jersey number for `position` not in `taken`.
pub fn number_for(position: Position, taken: &[u8], rng: &mut Pcg32) -> u8 {
    let ranges: &[(u8, u8)] = match position {
        Position::Qb | Position::K | Position::P => &[(1, 19)],
        Position::Rb => &[(20, 49), (1, 9)],
        Position::Wr => &[(10, 19), (80, 89), (1, 9)],
        Position::Te => &[(80, 89), (40, 49)],
        Position::Ol => &[(60, 79), (50, 59)],
        Position::Dl => &[(90, 99), (50, 79)],
        Position::Lb => &[(40, 59), (90, 99)],
        Position::Cb => &[(20, 39), (1, 9)],
        Position::S => &[(20, 49)],
    };
    let free: Vec<u8> = ranges
        .iter()
        .flat_map(|&(lo, hi)| lo..=hi)
        .filter(|n| !taken.contains(n))
        .collect();
    if free.is_empty() {
        return (1..=99).find(|n| !taken.contains(n)).unwrap_or(0);
    }
    free[rng.below(free.len() as u32) as usize]
}
