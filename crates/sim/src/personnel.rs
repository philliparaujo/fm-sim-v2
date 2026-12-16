//! Personnel: who is on the field.
//!
//! - [`Role`]: the label a formation or defensive package gives a player on
//!   one play (X, Y, MLB, NB, ...). His roster [`Position`] is separate.
//! - [`OffPersonnel`] and [`DefPackage`]: the groupings (offense 10, 11, 12,
//!   21, 22; defense 4-3, 4-2-5, 4-1-6, 3-3-5, the 5-2 and the nickel mug).
//! - [`Squad`]: the players a game can use, in depth order. The league
//!   layer builds it from a roster and depth chart; `placeholder` draws one
//!   with random profiles.
//! - Special-teams roles (`K`, `P`, `Ls`, `Ret`, `Gunner`, `St`): kick units
//!   are filled from the back of the depth chart ([`Squad::reserves`]), so
//!   backups cover kicks; only the returner is picked ([`Squad::returner`]).

use serde::Serialize;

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
    /// Second back: a depth-chart slot filled by an RB (decision O4).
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
            Role::Fb => "FB",
            Role::X => "X",
            Role::Z => "Z",
            Role::H => "H",
            Role::A => "A",
            Role::Y => "Y",
            Role::U => "U",
            Role::DeL | Role::DeR => "DE",
            Role::DtL | Role::DtR => "DT",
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
            Role::Rb | Role::Fb => Position::Rb,
            Role::X | Role::Z | Role::H | Role::A => Position::Wr,
            Role::Y | Role::U => Position::Te,
            Role::DeL | Role::DtL | Role::DtR | Role::DeR => Position::Dl,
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
            Role::Rb | Role::Fb | Role::X | Role::Z | Role::H | Role::A | Role::Y | Role::U
        )
    }

    pub fn is_back(self) -> bool {
        matches!(self, Role::Rb | Role::Fb)
    }

    pub fn is_tight_end(self) -> bool {
        matches!(self, Role::Y | Role::U)
    }

    pub fn is_d_line(self) -> bool {
        self.position() == Position::Dl
    }
}

/// Offensive personnel, named by (backs, tight ends): "21" = 2 backs, 1 TE, 2 WRs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum OffPersonnel {
    P10,
    P11,
    P12,
    P21,
    P22,
}

impl OffPersonnel {
    pub const ALL: [OffPersonnel; 5] = [
        OffPersonnel::P10,
        OffPersonnel::P11,
        OffPersonnel::P12,
        OffPersonnel::P21,
        OffPersonnel::P22,
    ];

    pub fn label(self) -> &'static str {
        match self {
            OffPersonnel::P10 => "10",
            OffPersonnel::P11 => "11",
            OffPersonnel::P12 => "12",
            OffPersonnel::P21 => "21",
            OffPersonnel::P22 => "22",
        }
    }

    /// (backs, tight ends, wide receivers).
    pub fn counts(self) -> (usize, usize, usize) {
        match self {
            OffPersonnel::P10 => (1, 0, 4),
            OffPersonnel::P11 => (1, 1, 3),
            OffPersonnel::P12 => (1, 2, 2),
            OffPersonnel::P21 => (2, 1, 2),
            OffPersonnel::P22 => (2, 2, 1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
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
}

impl DefPackage {
    pub const ALL: [DefPackage; 6] = [
        DefPackage::Base,
        DefPackage::Nickel,
        DefPackage::Dime,
        DefPackage::Odd,
        DefPackage::FiveTwo,
        DefPackage::Mug,
    ];

    pub fn label(self) -> &'static str {
        match self {
            DefPackage::Base => "4-3 Base",
            DefPackage::Nickel => "4-2-5 Nickel",
            DefPackage::Dime => "4-1-6 Dime",
            DefPackage::Odd => "3-3-5 Odd",
            DefPackage::FiveTwo => "5-2",
            DefPackage::Mug => "Nickel Mug",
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
        let mut used = [0usize; Position::ALL.len()];
        roles
            .iter()
            .map(|role| {
                if let (Role::Ret(_), Some(r)) = (role, self.returner) {
                    return r;
                }
                let position = role.position();
                // The line takes its slots in the depth chart's end,
                // tackle, tackle, end order, so a three-man front still
                // puts ends at end.
                let nth = match role {
                    Role::DeL => 0,
                    Role::DtL => 1,
                    Role::DtR => 2,
                    Role::DeR => 3,
                    _ => {
                        used[position as usize] += 1;
                        used[position as usize] - 1
                    }
                };
                let mut at_position = self.players.iter().filter(|(p, _)| *p == position);
                let count = at_position.clone().count();
                assert!(count > 0, "squad has no {}", position.label());
                let nth = nth.min(count - 1);
                at_position
                    .nth(if from_back { count - 1 - nth } else { nth })
                    .map(|&(_, phys)| phys)
                    .expect("index clamped to the position's depth")
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_field_eleven_with_three_or_four_down_linemen() {
        for package in DefPackage::ALL {
            let roles = package.roles();
            let line = roles.iter().filter(|r| r.is_d_line()).count();
            assert_eq!(line, if package == DefPackage::Odd { 3 } else { 4 });
            assert_eq!(
                roles
                    .iter()
                    .filter(|r| **r == Role::Fs || **r == Role::Ss)
                    .count(),
                2
            );
        }
    }

    #[test]
    fn squad_fills_every_role_in_depth_order() {
        let squad = Squad::placeholder(&mut Pcg32::new(1, 1));
        let filled = squad.fill(&[Role::X, Role::Z, Role::Rb, Role::Fb]);
        let wrs: Vec<_> = squad
            .players
            .iter()
            .filter(|(p, _)| *p == Position::Wr)
            .collect();
        assert_eq!(filled[0], wrs[0].1);
        assert_eq!(filled[1], wrs[1].1);
        assert_ne!(filled[2], filled[3], "the FB slot takes the second RB");
    }
}
