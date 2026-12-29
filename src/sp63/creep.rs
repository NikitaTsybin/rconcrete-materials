use super::{ConcreteBase, Exposure};
use crate::{Error, material::positive};

/// Среднемесячная относительная влажность наиболее тёплого месяца.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Humidity(f64);
impl Humidity {
    pub fn from_percent(percent: f64) -> Result<Self, Error> {
        if (0.0..=100.0).contains(&percent) {
            Ok(Self(percent))
        } else {
            Err(Error::InvalidValue("относительной влажности, %"))
        }
    }
    pub fn percent(self) -> f64 {
        self.0
    }
    fn band(self) -> usize {
        if self.0 > 75. {
            0
        } else if self.0 >= 40. {
            1
        } else {
            2
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DeformationDuration {
    Short,
    LongTerm(Humidity),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LongTerm {
    pub humidity: Humidity,
    pub creep_coefficient: f64,
    pub eb_tau_mpa: f64,
}
/// Модули относительных деформаций без масштабного множителя таблицы 6.10.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strains {
    pub peak_strain: f64,
    pub ultimate_strain: f64,
    pub reduced_strain: f64,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConcreteStrains {
    pub compression: Strains,
    pub tension: Strains,
}

pub(super) fn creep(b: f64, h: Humidity) -> Result<f64, Error> {
    // Таблица 6.12, по строке на класс. В60–В100 имеют общий столбец.
    let values = match b {
        10. => [2.8, 3.9, 5.6],
        15. => [2.4, 3.4, 4.8],
        20. => [2., 2.8, 4.],
        25. => [1.8, 2.5, 3.6],
        30. => [1.6, 2.3, 3.2],
        35. => [1.5, 2.1, 3.],
        40. => [1.4, 1.9, 2.8],
        45. => [1.3, 1.8, 2.6],
        50. => [1.2, 1.6, 2.4],
        55. => [1.1, 1.5, 2.2],
        60. | 70. | 80. | 90. | 100. => [1., 1.4, 2.],
        _ => {
            return Err(Error::NotTabulated {
                property: "φb,cr",
                reference: "6.12",
            });
        }
    };
    Ok(values[h.band()])
}
pub(super) fn strains(b: f64, duration: DeformationDuration) -> ConcreteStrains {
    let [c0, c2, c1, t0, t2, t1] = match duration {
        DeformationDuration::Short => {
            let limit = if b <= 60. {
                0.0035
            } else {
                0.0033 - (b - 70.) * 0.0005 / 30.
            };
            [0.002, limit, 0.0015, 0.0001, 0.00015, 0.00008]
        }
        DeformationDuration::LongTerm(h) => {
            let mut values = [
                [0.003, 0.0042, 0.0024, 0.00021, 0.00027, 0.00019],
                [0.0034, 0.0048, 0.0028, 0.00024, 0.00031, 0.00022],
                [0.004, 0.0056, 0.0034, 0.00028, 0.00036, 0.00026],
            ][h.band()];
            if b >= 70. {
                values[1] *= (270. - b) / 210.;
            }
            values
        }
    };
    ConcreteStrains {
        compression: Strains {
            peak_strain: c0,
            ultimate_strain: c2,
            reduced_strain: c1,
        },
        tension: Strains {
            peak_strain: t0,
            ultimate_strain: t2,
            reduced_strain: t1,
        },
    }
}
impl ConcreteBase {
    /// Табличное значение. Влияние среды по 6.1.27 проверяется отдельно.
    pub fn creep_coefficient(&self, h: Humidity) -> Result<f64, Error> {
        creep(self.data().class_mpa, h)
    }
    /// Модуль и ползучесть при проверенной области применимости по 6.1.27.
    pub fn long_term_for(
        &self,
        humidity: Humidity,
        exposure: &Exposure,
    ) -> Result<LongTerm, Error> {
        exposure.check_deformations()?;
        self.long_term(humidity)
    }

    /// Базовые параметры без специальных поправок по 6.1.27.
    pub fn long_term(&self, humidity: Humidity) -> Result<LongTerm, Error> {
        let creep_coefficient = self.creep_coefficient(humidity)?;
        let eb_tau_mpa = positive(self.eb_mpa() / (1. + creep_coefficient), "Eb,τ")?;
        Ok(LongTerm {
            humidity,
            creep_coefficient,
            eb_tau_mpa,
        })
    }
    /// Деформации при проверенной области применимости по 6.1.27.
    pub fn strains_for(
        &self,
        duration: DeformationDuration,
        exposure: &Exposure,
    ) -> Result<ConcreteStrains, Error> {
        exposure.check_deformations()?;
        Ok(self.strains(duration))
    }

    /// Базовые деформации без специальных поправок по 6.1.27.
    pub fn strains(&self, duration: DeformationDuration) -> ConcreteStrains {
        strains(self.data().class_mpa, duration)
    }
}
