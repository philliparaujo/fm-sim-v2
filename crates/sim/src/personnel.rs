//! Personnel: who is on the field.
//!
//! - [`Role`]: the label a formation or defensive package gives a player on
//!   one play (X, Y, MLB, NB, ...). His roster [`Position`] is separate.
//! - [`OffPersonnel`] and [`DefPackage`]: the groupings (offense 10, 11, 12,
//!   13, 21; defense 4-3, 4-2-5, 4-1-6, 3-3-5, the 5-2, the nickel mug and
//!   the 5-3 goal line).
//! - [`Squad`]: the players a game can use, in depth order. The league
//!   layer builds it from a roster and depth chart; `placeholder` draws one
//!   with random profiles.
//! - The fullback is a tight end: the FB slot takes the first TE the
//!   formation's own tight ends leave (so TE2 in 12 personnel, TE3 in 13),
//!   or the player the depth chart names. With no tight end left it takes
//!   the next running back. A position out of men (injuries) borrows from
//!   the closest one: a lineman at tight end, corners and safeties for each
//!   other. Two-back sets with two real running backs use
//!   `Rb2`, the second RB on the depth chart.
//! - Receivers fill by rank, not by where a formation lists them: X is
//!   the depth chart's WR1, Z WR2, H WR3, A WR4; Y is TE1 and U TE2.
//! - Special-teams roles (`K`, `P`, `Ls`, `Ret`, `Gunner`, `St`): kick units
//!   are filled from the back of the depth chart ([`Squad::reserves`]), so
//!   backups cover kicks; only the returners are picked ([`Squad::returner`],
//!   [`Squad::returner2`]).

use serde::{Deserialize, Serialize};

use crate::players::Position;
use crate::rng::Pcg32;
use crate::skills::Profile;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Role {
    Lt,
    Lg,
    C,
    Rg,
    Rt,
    Qb,
    /// Tailback.
    Rb,
    /// Second running back, in two-back sets (21 personnel).
    Rb2,
    /// Fullback: a tight end in the backfield (see the module header).
    Fb,
    /// Split end, usually on the line, wide.
    X,
    /// Flanker, usually off the line, wide.
    Z,
    /// Slot receiver.
    H,
    /// Second slot receiver (10 personnel).
    A,
    /// Primary tight end.
    Y,
    /// Second tight end.
    U,
    /// Defensive end over the offense's left side (−y).
    DeL,
    DtL,
    /// Nose tackle over the center: the goal-line front's fifth lineman.
    Nt,
    DtR,
    /// Defensive end over the offense's right side (+y).
    DeR,
    Slb,
    Mlb,
    Wlb,
    /// Corner on the offense's left side.
    Cb1,
    /// Corner on the offense's right side.
    Cb2,
    /// Nickel back (third corner).
    Nb,
    /// Dime back (fourth corner).
    Db,
    Fs,
    Ss,
    /// Placekicker.
    K,
    /// Punter (and holder on kicks).
    P,
    /// Long snapper.
    Ls,
    /// Kick or punt returner, drawn from this position.
    Ret(Position),
    /// Punt-coverage gunner, split wide, drawn from this position.
    Gunner(Position),
    /// Any other special-teams player, drawn from this position.
    St(Position),
}

impl Role {
    pub fn label(self) -> &'static str {
        match self {
            Role::Lt => "LT",
            Role::Lg => "LG",
            Role::C => "C",
            Role::Rg => "RG",
            Role::Rt => "RT",
            Role::Qb => "QB",
            Role::Rb => "RB",
            Role::Rb2 => "RB2",
            Role::Fb => "FB",
            Role::X => "X",
            Role::Z => "Z",
            Role::H => "H",
            Role::A => "A",
            Role::Y => "Y",
            Role::U => "U",
            Role::DeL | Role::DeR => "DE",
            Role::DtL | Role::DtR => "DT",
            Role::Nt => "NT",
            Role::Slb => "SLB",
            Role::Mlb => "MLB",
            Role::Wlb => "WLB",
            Role::Cb1 | Role::Cb2 => "CB",
            Role::Nb => "NB",
            Role::Db => "DB",
            Role::Fs => "FS",
            Role::Ss => "SS",
            Role::K => "K",
            Role::P => "P",
            Role::Ls => "LS",
            Role::Ret(_) => "RET",
            Role::Gunner(_) => "GUN",
            Role::St(p) => p.label(),
        }
    }

    /// The roster position that fills this role.
    pub fn position(self) -> Position {
        match self {
            Role::Lt | Role::Lg | Role::C | Role::Rg | Role::Rt => Position::Ol,
            Role::Qb => Position::Qb,
            Role::Rb | Role::Rb2 => Position::Rb,
            Role::X | Role::Z | Role::H | Role::A => Position::Wr,
            Role::Y | Role::U | Role::Fb => Position::Te,
            Role::DeL | Role::DtL | Role::Nt | Role::DtR | Role::DeR => Position::Dl,
            Role::Slb | Role::Mlb | Role::Wlb => Position::Lb,
            Role::Cb1 | Role::Cb2 | Role::Nb | Role::Db => Position::Cb,
            Role::Fs | Role::Ss => Position::S,
            Role::K => Position::K,
            Role::P => Position::P,
            Role::Ls => Position::Ol,
            Role::Ret(p) | Role::Gunner(p) | Role::St(p) => p,
        }
    }

    pub fn is_lineman(self) -> bool {
        matches!(self, Role::Lt | Role::Lg | Role::C | Role::Rg | Role::Rt)
    }

    /// Offensive players who may catch a pass: everyone but the line and the passer.
    pub fn is_eligible(self) -> bool {
        matches!(
            self,
            Role::Rb
                | Role::Rb2
                | Role::Fb
                | Role::X
                | Role::Z
                | Role::H
                | Role::A
                | Role::Y
                | Role::U
        )
    }

    /// Lines up in the backfield: the backs and the fullback.
    pub fn is_back(self) -> bool {
        matches!(self, Role::Rb | Role::Rb2 | Role::Fb)
    }

    pub fn is_tight_end(self) -> bool {
        matches!(self, Role::Y | Role::U)
    }

    pub fn is_d_line(self) -> bool {
        self.position() == Position::Dl
    }
}

/// Offensive personnel, named by (running backs, tight ends): "21" = 2
/// RBs, 1 TE, 2 WRs. A fullback counts as a tight end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum OffPersonnel {
    P10,
    P11,
    P12,
    P13,
    P21,
}

impl OffPersonnel {
    pub const ALL: [OffPersonnel; 5] = [
        OffPersonnel::P10,
        OffPersonnel::P11,
        OffPersonnel::P12,
        OffPersonnel::P13,
        OffPersonnel::P21,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OffPersonnel::P10 => "10",
            OffPersonnel::P11 => "11",
            OffPersonnel::P12 => "12",
            OffPersonnel::P13 => "13",
            OffPersonnel::P21 => "21",
        }
    }

    /// (running backs, tight ends, wide receivers).
    pub fn counts(self) -> (usize, usize, usize) {
        match self {
            OffPersonnel::P10 => (1, 0, 4),
            OffPersonnel::P11 => (1, 1, 3),
            OffPersonnel::P12 => (1, 2, 2),
            OffPersonnel::P13 => (1, 3, 1),
            OffPersonnel::P21 => (2, 1, 2),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DefPackage {
    /// 4-3: four linemen, three linebackers, two corners, two safeties.
    Base,
    /// 4-2-5: a nickel back replaces a linebacker.
    Nickel,
    /// 4-1-6: nickel and dime backs replace two linebackers.
    Dime,
    /// 3-3-5 odd stack: a nose and two ends, three linebackers stacked
    /// behind them, a nickel back; a linebacker always comes.
    Odd,
    /// 5-2: the base 4-3 with the strong-side linebacker walked up on the
    /// line as a fifth edge and the tackles pinched over the guards.
    FiveTwo,
    /// Nickel with both linebackers walked up in the A gaps (the "mug"):
    /// they blitz or drop out at the snap.
    Mug,
    /// 5-3 goal line: a nose tackle (the fifth lineman, from the depth
    /// chart's next DL) replaces the strong safety; the linebackers crowd
    /// the line and the corners press. Man coverage only
    /// ([`DefPackage::allows`]).
    GoalLine,
}

impl DefPackage {
    pub const ALL: [DefPackage; 7] = [
        DefPackage::Base,
        DefPackage::Nickel,
        DefPackage::Dime,
        DefPackage::Odd,
        DefPackage::FiveTwo,
        DefPackage::Mug,
        DefPackage::GoalLine,
    ];

    /// Whether the package can play `coverage`: the goal-line front has
    /// one safety, so it plays man (Cover 0, or Cover 1 with him deep).
    pub fn allows(self, coverage: crate::playbook::Coverage) -> bool {
        use crate::playbook::Coverage;
        self != DefPackage::GoalLine || matches!(coverage, Coverage::Cover0 | Coverage::Cover1)
    }

    pub fn label(self) -> &'static str {
        match self {
            DefPackage::Base => "4-3 Base",
            DefPackage::Nickel => "4-2-5 Nickel",
            DefPackage::Dime => "4-1-6 Dime",
            DefPackage::Odd => "3-3-5 Odd",
            DefPackage::FiveTwo => "5-2",
            DefPackage::Mug => "Nickel Mug",
            DefPackage::GoalLine => "5-3 Goal Line",
        }
    }

    /// On-field order for this package.
    pub fn roles(self) -> [Role; 11] {
        use Role::*;
        match self {
            DefPackage::Base | DefPackage::FiveTwo => {
                [DeL, DtL, DtR, DeR, Slb, Mlb, Wlb, Cb1, Cb2, Fs, Ss]
            }
            DefPackage::Nickel | DefPackage::Mug => {
                [DeL, DtL, DtR, DeR, Mlb, Wlb, Cb1, Cb2, Nb, Fs, Ss]
            }
            DefPackage::Odd => [DeL, DtL, DeR, Slb, Mlb, Wlb, Cb1, Cb2, Nb, Fs, Ss],
            DefPackage::Dime => [DeL, DtL, DtR, DeR, Mlb, Cb1, Cb2, Nb, Db, Fs, Ss],
            DefPackage::GoalLine => [DeL, DtL, Nt, DtR, DeR, Slb, Mlb, Wlb, Cb1, Cb2, Fs],
        }
    }
}

/// A team's players, each position's best first (its depth chart). The
/// league builds one from a roster ([`Squad::placeholder`] makes an
/// exhibition squad).
#[derive(Clone, Debug, Default)]
pub struct Squad {
    pub players: Vec<(Position, Profile)>,
    /// Who returns kicks and punts (the special-teams depth chart); `None`
    /// takes the back of the depth chart at the returner's position.
    pub returner: Option<Profile>,
    /// The other man back on kickoffs (and first when `returner` is hurt);
    /// `None` takes the next man from the back of the chart.
    pub returner2: Option<Profile>,
    /// The fullback the depth chart names (a player id in `players`);
    /// `None` takes the next tight end (see the module header).
    pub fullback: Option<u32>,
}

impl Squad {
    /// Players generated per position: enough for every personnel group.
    pub const DEPTH: [(Position, usize); 11] = [
        (Position::Qb, 1),
        (Position::Rb, 2),
        (Position::Wr, 4),
        (Position::Te, 2),
        (Position::Ol, 5),
        (Position::Dl, 4),
        (Position::Lb, 3),
        (Position::Cb, 4),
        (Position::S, 2),
        (Position::K, 1),
        (Position::P, 1),
    ];

    pub fn placeholder(rng: &mut Pcg32) -> Self {
        let mut players = Vec::new();
        for (position, count) in Self::DEPTH {
            for k in 0..count {
                let mut profile = Profile::placeholder(position, rng);
                if position == Position::Dl {
                    // Every front fills its line end, tackle, tackle, end:
                    // ends are lighter, quicker finesse rushers, tackles
                    // heavier and stronger.
                    if k == 0 || k == 3 {
                        profile.phys.mass -= 32.0;
                        profile.phys.speed += 0.5;
                        profile.phys.accel += 0.6;
                        profile.skills.finesse = (profile.skills.finesse + 0.15).min(1.0);
                        profile.skills.power = (profile.skills.power - 0.05).max(0.0);
                    } else {
                        profile.phys.mass += 15.0;
                        profile.phys.speed -= 0.2;
                        profile.phys.accel -= 0.2;
                        profile.skills.power = (profile.skills.power + 0.1).min(1.0);
                        profile.skills.finesse = (profile.skills.finesse - 0.1).max(0.0);
                    }
                }
                profile.id = players.len() as u32 + 1;
                players.push((position, profile));
            }
        }
        Self {
            players,
            returner: None,
            returner2: None,
            fullback: None,
        }
    }

    /// Profiles for `roles`, taking each position's players in depth order.
    pub fn fill(&self, roles: &[Role]) -> Vec<Profile> {
        self.take(roles, false)
    }

    /// Profiles for `roles`, taking each position's players from the back
    /// of the depth chart (special teams).
    pub fn reserves(&self, roles: &[Role]) -> Vec<Profile> {
        self.take(roles, true)
    }

    fn take(&self, roles: &[Role], from_back: bool) -> Vec<Profile> {
        // A named fullback plays there and nowhere else on the play.
        let fullback = self
            .fullback
            .filter(|_| !from_back && roles.contains(&Role::Fb))
            .and_then(|id| self.players.iter().find(|(_, p)| p.id == id))
            .map(|&(_, p)| p);
        let skip = fullback.map(|f| f.id);
        let at = |position: Position| {
            self.players
                .iter()
                .filter(move |(p, pr)| *p == position && Some(pr.id) != skip)
                .map(|&(_, pr)| pr)
        };
        let mut used = [0usize; Position::ALL.len()];
        // Special teams put nobody on twice: the named returners return, in
        // order (unnamed, the next man back does), the kicker and
        // the punter (who holds) are the starters, and the rest come from
        // the back of each position, skipping anyone on already.
        let mut chosen: Vec<u32> = Vec::new();
        let mut out = Vec::with_capacity(roles.len());
        for role in roles {
            let p = if from_back {
                let position = role.position();
                let named = [self.returner, self.returner2]
                    .into_iter()
                    .flatten()
                    .find(|r| !chosen.contains(&r.id));
                match (role, named) {
                    (Role::Ret(_), Some(r)) => Some(r),
                    (Role::K | Role::P, _) => at(position).next(),
                    _ => at(position).rfind(|p| !chosen.contains(&p.id)),
                }
                .or_else(|| at(position).next_back())
                .unwrap_or_else(|| panic!("squad has no {}", position.label()))
            } else {
                self.starter(role, roles, fullback, &at, &mut used)
            };
            chosen.push(p.id);
            out.push(p);
        }
        out
    }

    /// The player for `role` on an offense or defense.
    fn starter<I: Iterator<Item = Profile> + Clone>(
        &self,
        role: &Role,
        roles: &[Role],
        fullback: Option<Profile>,
        at: &impl Fn(Position) -> I,
        used: &mut [usize; Position::ALL.len()],
    ) -> Profile {
        if *role == Role::Fb {
            if let Some(f) = fullback {
                return f;
            }
            // The tight end after the formation's own, else the running
            // back after its own.
            let tes = roles.iter().filter(|r| r.is_tight_end()).count();
            let rbs = roles
                .iter()
                .filter(|r| matches!(r, Role::Rb | Role::Rb2))
                .count();
            if let Some(p) = at(Position::Te).nth(tes) {
                return p;
            }
            let backs: Vec<Profile> = at(Position::Rb).collect();
            if let Some(&p) = backs.get(rbs).or(backs.last()) {
                return p;
            }
        }
        let position = role.position();
        // The line takes its slots in the depth chart's end, tackle, tackle,
        // end order, so a three-man front still puts ends at end.
        if *role == Role::Nt {
            // The next lineman, else the linebacker after the package's own.
            let lbs = roles
                .iter()
                .filter(|r| r.position() == Position::Lb)
                .count();
            if let Some(p) = at(Position::Dl)
                .nth(4)
                .or_else(|| at(Position::Lb).nth(lbs))
            {
                return p;
            }
        }
        // Receivers and tight ends by rank, whatever order the formation
        // lists them in: X is WR1, Z WR2, H WR3, A WR4; Y is TE1, U TE2.
        let rank = |order: &[Role]| {
            order
                .iter()
                .take_while(|r| *r != role)
                .filter(|r| roles.contains(r))
                .count()
        };
        let nth = match role {
            Role::DeL => 0,
            Role::DtL => 1,
            Role::DtR => 2,
            Role::DeR => 3,
            Role::Nt => 4,
            Role::X | Role::Z | Role::H | Role::A => rank(&[Role::X, Role::Z, Role::H, Role::A]),
            Role::Y | Role::U => rank(&[Role::Y, Role::U]),
            _ => {
                used[position as usize] += 1;
                used[position as usize] - 1
            }
        };
        let mut at_position = at(position);
        let count = at_position.clone().count();
        assert!(count > 0, "squad has no {}", position.label());
        // Out of men there (injuries): the next one from the closest
        // position, rather than somebody twice.
        let stand_in = match position {
            Position::Te => Some(Position::Ol),
            Position::S => Some(Position::Cb),
            Position::Cb => Some(Position::S),
            _ => None,
        };
        if nth >= count
            && let Some(other) = stand_in
        {
            let ahead = roles.iter().filter(|r| r.position() == other).count();
            if let Some(p) = at(other).nth(ahead + nth - count) {
                return p;
            }
        }
        at_position
            .nth(nth.min(count - 1))
            .expect("index clamped to the position's depth")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_field_eleven_with_three_to_five_down_linemen() {
        for package in DefPackage::ALL {
            let roles = package.roles();
            let line = roles.iter().filter(|r| r.is_d_line()).count();
            let (want_line, want_safeties) = match package {
                DefPackage::Odd => (3, 2),
                DefPackage::GoalLine => (5, 1),
                _ => (4, 2),
            };
            assert_eq!(line, want_line);
            assert_eq!(
                roles
                    .iter()
                    .filter(|r| **r == Role::Fs || **r == Role::Ss)
                    .count(),
                want_safeties
            );
        }
    }

    #[test]
    fn squad_fills_every_role_in_depth_order() {
        let squad = Squad::placeholder(&mut Pcg32::new(1, 1));
        let filled = squad.fill(&[Role::X, Role::Z, Role::Rb, Role::Fb, Role::Y]);
        let at = |position: Position| -> Vec<Profile> {
            squad
                .players
                .iter()
                .filter(|(p, _)| *p == position)
                .map(|&(_, p)| p)
                .collect()
        };
        let (wrs, rbs, tes) = (at(Position::Wr), at(Position::Rb), at(Position::Te));
        assert_eq!(filled[0], wrs[0]);
        assert_eq!(filled[1], wrs[1]);
        assert_eq!(filled[2], rbs[0]);
        assert_eq!(filled[3], tes[1], "the FB slot takes the TE after the Y");
        assert_eq!(filled[4], tes[0]);
        let two_backs = squad.fill(&[Role::Rb, Role::Rb2]);
        assert_eq!(two_backs, [rbs[0], rbs[1]]);
        // Three tight ends' worth of slots with two: the FB is the second RB.
        let heavy = squad.fill(&[Role::Rb, Role::Fb, Role::Y, Role::U]);
        assert_eq!(heavy[1], rbs[1]);
    }

    #[test]
    fn kick_units_play_the_starting_kicker_and_nobody_twice() {
        let mut rng = Pcg32::new(1, 1);
        let mut squad = Squad::placeholder(&mut rng);
        // A backup kicker and punter behind the starters.
        for position in [Position::K, Position::P] {
            let mut p = Profile::placeholder(position, &mut rng);
            p.id = 900 + position as u32;
            squad.players.push((position, p));
        }
        // The named returner is a receiver at the back of the chart.
        let last_wr = squad
            .players
            .iter()
            .rev()
            .find(|(p, _)| *p == Position::Wr)
            .map(|&(_, p)| p)
            .unwrap();
        squad.returner = Some(last_wr);
        let first = |position: Position| {
            squad
                .players
                .iter()
                .find(|(p, _)| *p == position)
                .map(|&(_, p)| p.id)
                .unwrap()
        };
        for kind in [
            crate::kicking::KickKind::Kickoff,
            crate::kicking::KickKind::Punt,
            crate::kicking::KickKind::FieldGoal,
        ] {
            let roles = crate::kicking::roles(kind);
            for unit in [&roles[..11], &roles[11..]] {
                let on = squad.reserves(unit);
                let mut ids: Vec<u32> = on.iter().map(|p| p.id).collect();
                for (role, p) in unit.iter().zip(&on) {
                    if matches!(role, Role::K | Role::P) {
                        assert_eq!(p.id, first(role.position()), "{kind:?}: the starter");
                    }
                }
                ids.sort_unstable();
                ids.dedup();
                assert_eq!(ids.len(), 11, "{kind:?}: eleven different players");
            }
        }
    }

    #[test]
    fn a_named_fullback_plays_only_there() {
        let mut squad = Squad::placeholder(&mut Pcg32::new(1, 1));
        let te1 = squad
            .players
            .iter()
            .find(|(p, _)| *p == Position::Te)
            .map(|&(_, p)| p)
            .unwrap();
        squad.fullback = Some(te1.id);
        let filled = squad.fill(&[Role::Rb, Role::Fb, Role::Y]);
        assert_eq!(filled[1], te1);
        assert_ne!(filled[2], te1, "the Y is the next TE");
        // Without an FB slot he plays his own spot.
        assert_eq!(squad.fill(&[Role::Y])[0], te1);
    }
}
