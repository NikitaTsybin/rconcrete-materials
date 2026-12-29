use super::{Corrections, LoadSet, Material, Sp63, SteelConditions};
use crate::{
    Error,
    material::{BaseSnapshot, Density, Origin, ResolvedSnapshot, positive},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DiameterRule {
    Interval { min_mm: f64, max_mm: f64 },
    Single(f64),
    Pair(f64, f64),
    Three(f64, f64, f64),
}
impl DiameterRule {
    pub fn check_mm(self, d: f64) -> Result<(), Error> {
        positive(d, "диаметра")?;
        let allowed = match self {
            Self::Interval { min_mm, max_mm } => (min_mm..=max_mm).contains(&d),
            Self::Single(a) => d == a,
            Self::Pair(a, b) => d == a || d == b,
            Self::Three(a, b, c) => d == a || d == b || d == c,
        };
        if allowed {
            Ok(())
        } else {
            Err(Error::OutsideScope("диаметр, табл. 6.13"))
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    SmoothHotRolled,
    RibbedHotRolled,
    RibbedColdWorked,
    SevenWireStrand,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YieldKind {
    Physical,
    Proof,
}

pub(super) struct SteelRow {
    pub(super) class: &'static str,
    diameter: DiameterRule,
    profile: Profile,
    strengths: [f64; 4],
    sw: Option<f64>,
    yield_kind: Option<YieldKind>,
}
const fn range(min_mm: f64, max_mm: f64) -> DiameterRule {
    DiameterRule::Interval { min_mm, max_mm }
}
use DiameterRule::{Pair, Single, Three};
use Profile::*;
use YieldKind::*;
const fn row(
    class: &'static str,
    diameter: DiameterRule,
    profile: Profile,
    strengths: [f64; 4],
    sw: Option<f64>,
    yield_kind: Option<YieldKind>,
) -> SteelRow {
    SteelRow {
        class,
        diameter,
        profile,
        strengths,
        sw,
        yield_kind,
    }
}
// 6.13–6.15, 6.2.13. [Rsn, Rs, Rsc длительное, Rsc кратковременное], Rsw.
#[rustfmt::skip]
pub(super) const STEELS:&[SteelRow]=&[
 row("A240",range(6.,40.),SmoothHotRolled,[240.,210.,210.,210.],Some(170.),Some(Physical)),
 row("A400",range(6.,40.),RibbedHotRolled,[390.,340.,340.,340.],Some(280.),Some(Physical)),
 row("A500",range(6.,40.),RibbedHotRolled,[500.,435.,435.,400.],Some(300.),Some(Physical)),
 row("A600",range(6.,40.),RibbedHotRolled,[600.,520.,470.,400.],None,Some(Proof)),
 row("A800",range(10.,32.),RibbedHotRolled,[800.,695.,500.,400.],None,Some(Proof)),
 row("A1000",range(10.,32.),RibbedHotRolled,[1000.,870.,500.,400.],None,Some(Proof)),
 row("B500",range(3.,16.),RibbedColdWorked,[500.,415.,415.,380.],Some(300.),Some(Physical)),
 row("Bp500",range(3.,5.),RibbedColdWorked,[500.,415.,390.,360.],None,None),
 row("Bp1200",Single(8.),RibbedColdWorked,[1200.,1000.,500.,400.],None,Some(Proof)),
 row("Bp1300",Single(7.),RibbedColdWorked,[1300.,1100.,500.,400.],None,Some(Proof)),
 row("Bp1400",Three(4.,5.,6.),RibbedColdWorked,[1400.,1170.,500.,400.],None,Some(Proof)),
 row("Bp1500",Single(3.),RibbedColdWorked,[1500.,1250.,500.,400.],None,Some(Proof)),
 row("Bp1600",range(3.,5.),RibbedColdWorked,[1600.,1340.,500.,400.],None,None),
 row("K1400",Single(15.2),SevenWireStrand,[1400.,1170.,500.,400.],None,Some(Proof)),
 row("K1450",Single(15.2),SevenWireStrand,[1450.,1200.,500.,400.],None,None),
 row("K1500",range(6.2,12.4),SevenWireStrand,[1500.,1250.,500.,400.],None,Some(Proof)),
 row("K1550",range(6.9,18.),SevenWireStrand,[1550.,1350.,500.,400.],None,None),
 row("K1650",range(6.9,15.7),SevenWireStrand,[1650.,1435.,500.,400.],None,None),
 row("K1750",Pair(9.,9.3),SevenWireStrand,[1740.,1515.,500.,400.],None,None),
 row("K1850",Single(6.9),SevenWireStrand,[1840.,1600.,500.,400.],None,None),
 row("K1900",Single(6.9),SevenWireStrand,[1920.,1670.,500.,400.],None,None),
];

#[derive(Clone, Debug, PartialEq)]
pub struct RebarData {
    pub class: String,
    pub diameter: DiameterRule,
    pub profile: Profile,
    pub yield_kind: Option<YieldKind>,
    pub rsn_mpa: f64,
    pub rs_ser_mpa: f64,
    pub rs_uls_mpa: f64,
    pub rsc_short_mpa: f64,
    pub rsc_sustained_mpa: f64,
    pub rsw_mpa: Option<f64>,
    pub es_mpa: f64,
    pub density: Option<Density>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct RebarBase(BaseSnapshot<RebarData>);
impl RebarBase {
    pub(super) fn from_row(row: &SteelRow) -> Self {
        let [rn, rs, long, short] = row.strengths;
        Self(BaseSnapshot::catalog(
            format!("sp63/rebar/{}", row.class),
            RebarData {
                class: row.class.into(),
                diameter: row.diameter,
                profile: row.profile,
                yield_kind: row.yield_kind,
                rsn_mpa: rn,
                rs_ser_mpa: rn,
                rs_uls_mpa: rs,
                rsc_short_mpa: short,
                rsc_sustained_mpa: long,
                rsw_mpa: row.sw,
                es_mpa: if row.profile == SevenWireStrand {
                    195000.
                } else {
                    200000.
                },
                density: None,
            },
        ))
    }
    pub fn id(&self) -> &str {
        &self.0.id
    }
    pub fn class(&self) -> &str {
        &self.data().class
    }
    pub fn origin(&self) -> &Origin {
        &self.0.origin
    }
    pub fn data(&self) -> &RebarData {
        &self.0.values
    }
    pub fn snapshot(&self) -> BaseSnapshot<RebarData> {
        self.0.clone()
    }
    pub fn custom(id: &str, basis: &str, values: RebarData) -> Result<Self, Error> {
        Self::restore(BaseSnapshot::user(id, basis, None, values))
    }
    pub fn custom_copy(&self, id: &str, basis: &str) -> BaseSnapshot<RebarData> {
        BaseSnapshot::user(id, basis, Some(self.id().into()), self.data().clone())
    }
    pub fn restore(s: BaseSnapshot<RebarData>) -> Result<Self, Error> {
        s.validate_header()?;
        let catalog = Sp63::amendments_1_2();
        if s.origin == Origin::Catalog {
            if !matches!(catalog.by_id(&s.id)?,Material::Rebar(ref b) if b.data() == &s.values) {
                return Err(Error::SnapshotMismatch);
            }
        } else {
            let d = &s.values;
            let base = catalog.rebar(&d.class)?;
            if d.class != base.class()
                || d.profile != base.data().profile
                || d.diameter != base.diameter_rule()
                || d.yield_kind != base.data().yield_kind
            {
                return Err(Error::InvalidValue("класса, профиля или типа текучести"));
            }
            for v in [
                d.es_mpa,
                d.rsn_mpa,
                d.rs_ser_mpa,
                d.rs_uls_mpa,
                d.rsc_short_mpa,
                d.rsc_sustained_mpa,
            ] {
                positive(v, "модуля или сопротивления арматуры")?;
            }
            if let Some(sw) = d.rsw_mpa
                && (positive(sw, "Rsw")? > 300.
                    || !matches!(
                        d.class.as_str(),
                        "A240" | "A400" | "A500" | "B500" | "Bp500"
                    ))
            {
                return Err(Error::OutsideScope("6.2.4, 6.2.9"));
            }
            if let Some(density) = &d.density {
                density.check()?;
            }
        }
        Ok(Self(s))
    }
    pub fn rsn_mpa(&self) -> f64 {
        self.data().rsn_mpa
    }
    pub fn rs_uls_mpa(&self) -> f64 {
        self.data().rs_uls_mpa
    }
    pub fn es_mpa(&self) -> f64 {
        self.data().es_mpa
    }
    pub fn rsw_mpa(&self) -> Result<f64, Error> {
        self.data().rsw_mpa.ok_or(Error::NotTabulated {
            property: "Rsw",
            reference: "6.15",
        })
    }
    pub fn diameter_rule(&self) -> DiameterRule {
        self.data().diameter
    }
    pub fn uls(&self, conditions: impl Into<SteelConditions>) -> Result<RebarUls, Error> {
        let conditions = conditions.into();
        let rsc = match conditions.loads {
            LoadSet::IncludingShortTerm => self.data().rsc_short_mpa,
            LoadSet::PermanentAndLongTerm => self.data().rsc_sustained_mpa,
        };
        let (rsc_mpa, rs_mpa) = conditions.corrections.apply(rsc, self.rs_uls_mpa())?;
        let values = RebarUlsValues { rs_mpa, rsc_mpa };
        Ok(RebarUls(ResolvedSnapshot {
            base: self.snapshot(),
            conditions,
            values,
        }))
    }
    pub fn sls(&self) -> RebarSls {
        RebarSls(ResolvedSnapshot {
            base: self.snapshot(),
            conditions: (),
            values: RebarSlsValues {
                rs_ser_mpa: self.data().rs_ser_mpa,
            },
        })
    }
}

/// Область п. 6.2.4. Для повышенных классов вне основного перечня
/// отдельное экономическое обоснование этот метод не проверяет.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RebarUse {
    Longitudinal { welded_mesh_or_cage: bool },
    Transverse { a240: Option<A240Grade> },
    Prestressed,
    PassiveInPrestressed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A240Grade {
    St3sp { category: u8 },
    St3ps { category: u8 },
    Other,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteelGrade {
    Grade35Gs,
    St3kp,
    Grade20G2sfba,
    Other,
}
impl RebarBase {
    pub fn check_use(&self, usage: RebarUse) -> Result<(), Error> {
        let class = self.class();
        let ok = match usage {
            RebarUse::Longitudinal {
                welded_mesh_or_cage,
            } => match class {
                "A400" | "A500" | "A600" => true,
                "B500" | "Bp500" => welded_mesh_or_cage,
                "A240" => false,
                _ => {
                    return Err(Error::MissingCondition(
                        "экономическое обоснование по 6.2.4",
                    ));
                }
            },
            RebarUse::Transverse { a240 } => match class {
                "A240" => match a240.ok_or(Error::MissingCondition("марку и категорию А240"))?
                {
                    A240Grade::St3sp { category } | A240Grade::St3ps { category } => category >= 2,
                    A240Grade::Other => false,
                },
                "A400" | "A500" | "B500" | "Bp500" => true,
                _ => false,
            },
            RebarUse::Prestressed => {
                matches!(class, "A600" | "A800" | "A1000")
                    || class.starts_with("Bp1")
                    || class.starts_with('K')
            }
            RebarUse::PassiveInPrestressed => {
                matches!(class, "A240" | "A400" | "A500" | "A600" | "B500" | "Bp500")
            }
        };
        if ok {
            Ok(())
        } else {
            Err(Error::OutsideScope("назначение, 6.2.4"))
        }
    }
    /// Наружный воздух или неотапливаемое здание, статическая нагрузка, п. 6.2.5.
    pub fn check_outdoor_static(&self, temperature_c: f64, grade: SteelGrade) -> Result<(), Error> {
        if !temperature_c.is_finite() {
            return Err(Error::InvalidValue("температуры"));
        }
        if !(-70.0..=50.0).contains(&temperature_c) {
            return Err(Error::OutsideScope("температура, раздел 1"));
        }
        let min = match (self.class(), grade) {
            ("A400", SteelGrade::Grade35Gs) | ("A240", SteelGrade::St3kp) => -30.,
            ("A600", SteelGrade::Grade20G2sfba) if temperature_c < -55. => return Ok(()),
            ("A600", SteelGrade::Grade20G2sfba) | (_, SteelGrade::Other) => -40.,
            _ => return Err(Error::InvalidValue("марка не соответствует классу")),
        };
        if temperature_c < min {
            return Err(Error::OutsideScope("нужны специальные указания, 6.2.5"));
        }
        Ok(())
    }

    /// Только периодический прокат А по ГОСТ 34028, при явно выбранном
    /// стандарте изделия. Не определяет существование конкретной поставки.
    pub fn gost34028_mass(&self, diameter_mm: f64) -> Result<NominalMass, Error> {
        if self.data().profile != RibbedHotRolled {
            return Err(Error::OutsideScope("ГОСТ 34028, 5.1.2"));
        }
        self.diameter_rule().check_mm(diameter_mm)?;
        let kg_per_m = NOMINAL
            .iter()
            .find(|row| row.0 == diameter_mm)
            .ok_or(Error::NotTabulated {
                property: "масса",
                reference: "ГОСТ 34028, табл. 1",
            })?
            .1;
        Ok(NominalMass {
            diameter_mm,
            kg_per_m,
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NominalMass {
    pub diameter_mm: f64,
    pub kg_per_m: f64,
}
impl NominalMass {
    /// База табл. 1, прим. 4. Не является паспортной плотностью.
    pub const REFERENCE_DENSITY_KG_M3: f64 = 7850.;
}
// Пересечение табл. 1 ГОСТ 34028 с областью Ø6–40 мм класса А по СП.
#[rustfmt::skip]
const NOMINAL:&[(f64,f64)]=&[
 (6.,0.222),(6.5,0.261),(7.,0.302),(7.5,0.347),(8.,0.395),(8.5,0.445),
 (9.,0.499),(9.5,0.556),(10.,0.617),(11.,0.746),(12.,0.888),(13.,1.042),
 (14.,1.208),(15.,1.387),(16.,1.578),(17.,1.782),(18.,1.998),(19.,2.226),
 (20.,2.466),(22.,2.984),(25.,3.853),(28.,4.834),(32.,6.313),(36.,7.990),(40.,9.865)
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RebarUlsValues {
    pub rs_mpa: f64,
    pub rsc_mpa: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RebarSlsValues {
    pub rs_ser_mpa: f64,
}
pub type RebarUlsSnapshot = ResolvedSnapshot<RebarData, SteelConditions, RebarUlsValues>;
pub type RebarSlsSnapshot = ResolvedSnapshot<RebarData, (), RebarSlsValues>;
#[derive(Clone, Debug, PartialEq)]
pub struct RebarUls(pub(super) RebarUlsSnapshot);
#[derive(Clone, Debug, PartialEq)]
pub struct RebarSls(pub(super) RebarSlsSnapshot);
impl RebarUls {
    pub fn snapshot(&self) -> RebarUlsSnapshot {
        self.0.clone()
    }
    pub fn rs_mpa(&self) -> f64 {
        self.0.values.rs_mpa
    }
    pub fn rsc_mpa(&self) -> f64 {
        self.0.values.rsc_mpa
    }
    pub fn is_custom(&self) -> bool {
        self.0.base.origin != Origin::Catalog || self.0.conditions.corrections != Corrections::None
    }
}
impl RebarSls {
    pub fn snapshot(&self) -> RebarSlsSnapshot {
        self.0.clone()
    }
    pub fn rs_ser_mpa(&self) -> f64 {
        self.0.values.rs_ser_mpa
    }
}
