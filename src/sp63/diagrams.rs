//! Только параметры. Для ломаных деформации и сопротивления даны по модулю.
//! В приложении Г вершины имеют знак (минус при сжатии).
use super::{
    ConcreteData, ConcreteSls, ConcreteUls, DeformationDuration, RebarData, RebarSls, RebarUls,
    Strains, YieldKind, creep,
};
use crate::{
    Error,
    material::{positive, reason},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConcreteLaw {
    TwoLine,
    ThreeLine,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tension {
    Off,
    On,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ServicePurpose {
    CrackFormation,
    CrackOpening,
    Deformation {
        duration: DeformationDuration,
        cracked: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConcreteBranch {
    pub strains: Strains,
    pub resistance_mpa: f64,
    pub initial_slope_mpa: f64,
    pub first_strain: f64,
    pub first_stress_mpa: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConcreteParameters {
    pub law: ConcreteLaw,
    pub duration: DeformationDuration,
    pub compression: ConcreteBranch,
    /// None означает выключенную ветвь. Rbt в результате не меняется.
    pub tension: Option<ConcreteBranch>,
}

fn concrete(
    d: &ConcreteData,
    rb: f64,
    rbt: f64,
    law: ConcreteLaw,
    duration: DeformationDuration,
    tension: Tension,
) -> Result<ConcreteParameters, Error> {
    let strains = creep::strains(d.class_mpa, duration);
    let branch = |r: f64, s: Strains| -> Result<ConcreteBranch, Error> {
        let (slope, x, y) = match law {
            ConcreteLaw::TwoLine => (r / s.reduced_strain, s.reduced_strain, r),
            ConcreteLaw::ThreeLine => {
                let modulus = match duration {
                    DeformationDuration::Short => d.eb_mpa,
                    DeformationDuration::LongTerm(h) => {
                        d.eb_mpa / (1. + creep::creep(d.class_mpa, h)?)
                    }
                };
                let first = 0.6 * r / modulus;
                if first >= s.peak_strain {
                    return Err(Error::InvalidDiagram(
                        "первый излом не предшествует вершине",
                    ));
                }
                (modulus, first, 0.6 * r)
            }
        };
        Ok(ConcreteBranch {
            strains: s,
            resistance_mpa: r,
            initial_slope_mpa: positive(slope, "модуля")?,
            first_strain: positive(x, "деформации")?,
            first_stress_mpa: positive(y, "напряжения")?,
        })
    };
    Ok(ConcreteParameters {
        law,
        duration,
        compression: branch(rb, strains.compression)?,
        tension: match tension {
            Tension::Off => None,
            Tension::On => Some(branch(rbt, strains.tension)?),
        },
    })
}

impl ConcreteUls {
    /// В 6.1.23 приняты непродолжительные деформации для обоих наборов ПС1.
    /// При специальных условиях по 6.1.27 возвращает MissingCondition.
    pub fn strength_parameters(
        &self,
        law: ConcreteLaw,
        tension: Tension,
    ) -> Result<ConcreteParameters, Error> {
        self.0.conditions.exposure.check_deformations()?;
        concrete(
            &self.0.base.values,
            self.rb_mpa(),
            self.rbt_mpa(),
            law,
            DeformationDuration::Short,
            tension,
        )
    }
}
impl ConcreteSls {
    /// Базовые параметры без специальных поправок по 6.1.27.
    /// Общие случаи 6.1.24–26. Специальный вариант с упругой сжатой зоной
    /// при образовании трещин здесь не моделируется.
    pub fn service_parameters(
        &self,
        purpose: ServicePurpose,
        law: ConcreteLaw,
    ) -> Result<ConcreteParameters, Error> {
        let (duration, tension) = match purpose {
            ServicePurpose::CrackOpening => (DeformationDuration::Short, Tension::Off),
            ServicePurpose::CrackFormation => (DeformationDuration::Short, Tension::On),
            ServicePurpose::Deformation { duration, cracked } => {
                (duration, if cracked { Tension::Off } else { Tension::On })
            }
        };
        if tension == Tension::On && law == ConcreteLaw::TwoLine {
            return Err(Error::OutsideScope(
                "6.1.24–25, требуется трёхлинейная модель",
            ));
        }
        concrete(
            &self.0.base.values,
            self.rb_ser_mpa(),
            self.rbt_ser_mpa(),
            law,
            duration,
            tension,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NonlinearTension {
    Axial,
    Bending { height_mm: f64 },
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveShape {
    pub nu0: f64,
    pub omega1: f64,
    pub omega2: f64,
}
impl CurveShape {
    fn new(nu0: f64, omega1: f64) -> Self {
        Self {
            nu0,
            omega1,
            omega2: 1. - omega1,
        }
    }
}
/// Параметры исходной криволинейной диаграммы по приложению Г.
/// Специальные температурные условия по 6.1.27 не учитываются.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CurveParameters {
    pub eb_mpa: f64,
    pub peak_strain: f64,
    pub peak_stress_mpa: f64,
    pub nu_peak: f64,
    pub ascending: CurveShape,
    pub descending: CurveShape,
    pub min_descending_eta: f64,
}
impl CurveParameters {
    fn new(e: f64, x: f64, y: f64, nu: f64) -> Result<Self, Error> {
        if !(nu > 0. && nu < 1. && x.is_finite() && x != 0. && y.is_finite() && y != 0.) {
            return Err(Error::InvalidDiagram("вершина по приложению Г"));
        }
        Ok(Self {
            eb_mpa: e,
            peak_strain: x,
            peak_stress_mpa: y,
            nu_peak: nu,
            ascending: CurveShape::new(1., 2. - 2.5 * nu),
            descending: CurveShape::new(2.05 * nu, 1.95 * nu - 0.138),
            min_descending_eta: 0.85,
        })
    }
}
impl ConcreteSls {
    /// (Г.5)–(Г.8), тяжёлый бетон, λ = 1.
    pub fn nonlinear_compression(&self) -> Result<CurveParameters, Error> {
        let d = &self.0.base.values;
        let b = d.class_mpa;
        let x = -b / d.eb_mpa * (1. + 0.75 * b / 60. + 0.2 / b) / (0.12 + b / 60. + 0.2 / b);
        let y = -self.rb_ser_mpa();
        CurveParameters::new(d.eb_mpa, x, y, y / (x * d.eb_mpa))
    }
    /// (Г.9)–(Г.10). Эталон 30 см представлен как 300 мм.
    pub fn nonlinear_tension(&self, mode: NonlinearTension) -> Result<CurveParameters, Error> {
        let d = &self.0.base.values;
        let gamma = match mode {
            NonlinearTension::Axial => 1.,
            NonlinearTension::Bending { height_mm } => {
                (2. - (positive(height_mm, "высоты")? / 300.).powf(0.2)).max(0.9) + 0.007
            }
        };
        let y = self.rbt_ser_mpa() * gamma;
        let nu = (0.6 + 0.15 * d.rbtn_mpa / 2.5) / gamma;
        CurveParameters::new(d.eb_mpa, y / (nu * d.eb_mpa), y, nu)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteelChoice<'a> {
    ByCode,
    Explicit { kind: YieldKind, basis: &'a str },
}
#[derive(Clone, Debug, PartialEq)]
pub struct SteelParameters {
    pub kind: YieldKind,
    pub choice_basis: Option<String>,
    pub es_mpa: f64,
    pub resistance_mpa: f64,
    pub yield_strain: f64,
    pub first_strain: f64,
    pub first_stress_mpa: f64,
    pub plateau_strain: f64,
    pub plateau_mpa: f64,
    pub ultimate_strain: f64,
}
fn steel(
    d: &RebarData,
    r: f64,
    choice: SteelChoice<'_>,
    compression: bool,
) -> Result<SteelParameters, Error> {
    let (kind, choice_basis) = match choice {
        SteelChoice::ByCode => (
            d.yield_kind.ok_or(Error::DiagramNotSpecified(
                "6.2.13, укажите вид и основание",
            ))?,
            None,
        ),
        SteelChoice::Explicit { kind, basis } => {
            reason(basis)?;
            if d.yield_kind.is_some_and(|k| k != kind) {
                return Err(Error::OutsideScope("тип задан 6.2.13"));
            }
            (kind, Some(basis.to_owned()))
        }
    };
    if compression && kind == YieldKind::Proof {
        return Err(Error::DiagramNotSpecified(
            "сжатая ветвь трёхлинейной стали",
        ));
    }
    let e = d.es_mpa;
    let (first, yield_strain, plateau, limit) = match kind {
        YieldKind::Physical => (r, r / e, r, 0.025),
        YieldKind::Proof => (0.9 * r, r / e + 0.002, 1.1 * r, 0.015),
    };
    let first_strain = first / e;
    let plateau_strain = 2. * yield_strain - first_strain;
    if !plateau.is_finite()
        || first_strain <= 0.
        || !plateau_strain.is_finite()
        || plateau_strain >= limit
    {
        return Err(Error::InvalidDiagram("порядок узлов арматуры"));
    }
    Ok(SteelParameters {
        kind,
        choice_basis,
        es_mpa: e,
        resistance_mpa: r,
        yield_strain,
        first_strain,
        first_stress_mpa: first,
        plateau_strain,
        plateau_mpa: plateau,
        ultimate_strain: limit,
    })
}
impl RebarUls {
    pub fn tension_parameters(&self, choice: SteelChoice<'_>) -> Result<SteelParameters, Error> {
        steel(&self.0.base.values, self.rs_mpa(), choice, false)
    }
    pub fn compression_parameters(
        &self,
        choice: SteelChoice<'_>,
    ) -> Result<SteelParameters, Error> {
        steel(&self.0.base.values, self.rsc_mpa(), choice, true)
    }
}
impl RebarSls {
    /// ПС2 задаёт растяжение. Симметрия сжатия не предполагается.
    pub fn tension_parameters(&self, choice: SteelChoice<'_>) -> Result<SteelParameters, Error> {
        steel(&self.0.base.values, self.rs_ser_mpa(), choice, false)
    }
}
