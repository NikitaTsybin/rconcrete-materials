use crate::{
    Error,
    material::{positive, reason},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadSet {
    IncludingShortTerm,
    PermanentAndLongTerm,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Structure {
    PlainConcrete,
    Reinforced,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Casting {
    NonVertical,
    Vertical { lift_height_mm: f64 },
}
#[derive(Clone, Debug, PartialEq)]
pub enum Exposure {
    /// Нет воздействия отрицательных температур и циклов замораживания.
    NoFreezing,
    AboveGroundAtmospheric {
        cold_design_c: f64,
    },
    /// Только прочность по 6.1.12. Наличие γb5 не определяет
    /// коэффициент деформаций по 6.1.27, даже если γb5 = 1.
    Special {
        gamma_b5: f64,
        basis: String,
    },
}

impl Exposure {
    // Общая для 6.1.12 и 6.1.27 граница, но разные коэффициенты.
    fn standard_temperature(cold_design_c: f64) -> Result<bool, Error> {
        if !cold_design_c.is_finite() {
            return Err(Error::InvalidValue("температуры"));
        }
        if !(-70.0..=50.0).contains(&cold_design_c) {
            return Err(Error::OutsideScope("температура, раздел 1"));
        }
        Ok(cold_design_c >= -40.0)
    }

    /// Проверяет применимость базовых деформационных параметров по 6.1.27.
    /// При специальных условиях библиотека не знает ни значения γbt,
    /// ни методики корректировки конкретных параметров.
    pub fn check_deformations(&self) -> Result<(), Error> {
        match self {
            Self::NoFreezing => Ok(()),
            Self::AboveGroundAtmospheric { cold_design_c }
                if Self::standard_temperature(*cold_design_c)? =>
            {
                Ok(())
            }
            _ => Err(Error::MissingCondition(
                "отдельный учёт γbt для деформаций по п. 6.1.27",
            )),
        }
    }

    fn strength_factor(&self) -> Result<f64, Error> {
        match self {
            Self::NoFreezing => Ok(1.0),
            Self::AboveGroundAtmospheric { cold_design_c } => {
                if Self::standard_temperature(*cold_design_c)? {
                    Ok(1.0)
                } else {
                    Err(Error::MissingCondition("γb5 по специальным указаниям"))
                }
            }
            Self::Special { gamma_b5, basis } => {
                reason(basis)?;
                if *gamma_b5 > 1.0 {
                    return Err(Error::InvalidValue("γb5"));
                }
                positive(*gamma_b5, "γb5")
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Compression,
    Tension,
    Both,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Correction {
    pub id: String,
    pub target: Target,
    pub multiplier: f64,
    pub basis: String,
}

impl Correction {
    /// Предварительная проверка одного ID. Уникальность проверяет набор.
    pub fn validate_id(id: &str) -> Result<(), Error> {
        crate::material::correction_key(id).map(|_| ())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Corrections {
    None,
    User(Vec<Correction>),
}
impl Corrections {
    pub(crate) fn apply(&self, mut c: f64, mut t: f64) -> Result<(f64, f64), Error> {
        if let Self::User(items) = self {
            if items.is_empty() {
                return Err(Error::MissingCondition("поправку"));
            }
            let mut keys = std::collections::BTreeSet::new();
            for item in items {
                if !keys.insert(crate::material::correction_key(&item.id)?) {
                    return Err(Error::DuplicateFactor(item.id.clone()));
                }
                reason(&item.basis)?;
                let k = positive(item.multiplier, "поправки")?;
                if item.target != Target::Tension {
                    c *= k;
                }
                if item.target != Target::Compression {
                    t *= k;
                }
            }
        }
        Ok((
            positive(c, "сжатия после поправок")?,
            positive(t, "растяжения после поправок")?,
        ))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConcreteConditions {
    pub loads: LoadSet,
    pub structure: Structure,
    pub casting: Casting,
    pub exposure: Exposure,
    pub corrections: Corrections,
}
/// Множители к уже округлённым табличным сопротивлениям, п. 6.1.12.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConcreteFactors {
    pub gamma_b1: f64,
    pub gamma_b2: f64,
    pub gamma_b3: f64,
    pub gamma_b5: f64,
    pub compression: f64,
    pub tension: f64,
}
impl ConcreteConditions {
    pub fn factors(&self) -> Result<ConcreteFactors, Error> {
        let gamma_b1 = match self.loads {
            LoadSet::IncludingShortTerm => 1.,
            LoadSet::PermanentAndLongTerm => 0.9,
        };
        let gamma_b2 = if self.structure == Structure::PlainConcrete {
            0.9
        } else {
            1.
        };
        let gamma_b3 = match self.casting {
            Casting::Vertical { lift_height_mm }
                if positive(lift_height_mm, "высоты слоя")? > 1500. =>
            {
                0.85
            }
            _ => 1.,
        };
        let gamma_b5 = self.exposure.strength_factor()?;
        let (compression, tension) = self.corrections.apply(
            gamma_b1 * gamma_b2 * gamma_b3 * gamma_b5,
            gamma_b1 * gamma_b5,
        )?;
        Ok(ConcreteFactors {
            gamma_b1,
            gamma_b2,
            gamma_b3,
            gamma_b5,
            compression,
            tension,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SteelConditions {
    pub loads: LoadSet,
    pub corrections: Corrections,
}
impl From<LoadSet> for SteelConditions {
    fn from(loads: LoadSet) -> Self {
        Self {
            loads,
            corrections: Corrections::None,
        }
    }
}
