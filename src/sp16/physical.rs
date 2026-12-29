use super::*;
use crate::material::positive;

/// Свойства прокатной стали при обычной работе по табл. Б.1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Physical {
    pub elastic_modulus_mpa: f64,
    pub shear_modulus_mpa: f64,
    pub poisson: f64,
    pub density_kg_m3: f64,
    pub expansion_per_c: f64,
}
impl Physical {
    pub const ROLLED: Self = Self {
        elastic_modulus_mpa: 206000.,
        shear_modulus_mpa: 79000.,
        poisson: 0.3,
        density_kg_m3: 7850.,
        expansion_per_c: 12e-6,
    };
    pub(super) fn check(self) -> Result<(), Error> {
        positive(self.elastic_modulus_mpa, "E")?;
        positive(self.shear_modulus_mpa, "G")?;
        positive(self.density_kg_m3, "плотности")?;
        positive(self.expansion_per_c, "температурного расширения")?;
        if !(self.poisson > -1. && self.poisson < 0.5) {
            return Err(Error::InvalidValue("коэффициента Пуассона"));
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PhysicalProperty {
    ElasticModulus,
    ShearModulus,
    Poisson,
    Density,
    Expansion,
}
impl PhysicalProperty {
    pub fn source(self) -> Source {
        use PhysicalProperty::*;
        let (row, unit) = match self {
            ElasticModulus => ("E", "МПа"),
            ShearModulus => ("G", "МПа"),
            Poisson => ("ν", "1"),
            Density => ("ρ", "кг/м³"),
            Expansion => ("α", "°C⁻¹"),
        };
        Source::new(
            "5.1",
            "Б.1",
            row,
            "Значение",
            unit,
            "Прокатная сталь",
            "Обычные условия по 1.1. G приведён независимо от E и ν",
        )
    }
}
