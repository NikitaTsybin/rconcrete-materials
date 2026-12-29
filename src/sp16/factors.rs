use super::*;
use crate::material::{correction_key, positive, reason};
use std::collections::BTreeSet;

/// Явное условие табл. 3. Неизвестный контроль нельзя выдавать за отсутствие статистического.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    StatisticalRolling,
    NonStatisticalRolling,
    DomesticWeldedTube,
    HotFinishedTube,
    ForeignCertified,
    /// КС-1 одновременно с ограниченным сроком службы и пребыванием людей.
    LimitedKs1,
}
impl Control {
    fn resolve(self, product: Product, ryn: f64) -> Result<(f64, &'static str), Error> {
        use Control::*;
        let tube = product.dimension() == Dimension::Wall;
        match self {
            StatisticalRolling if !tube => Ok((1.025, "1")),
            NonStatisticalRolling if !tube && ryn > 380. => Ok((1.1, "2")),
            NonStatisticalRolling if !tube => Ok((1.05, "3")),
            DomesticWeldedTube if product == Product::WeldedTube => Ok((1.05, "3")),
            HotFinishedTube if product == Product::HotFinishedSeamlessTube => Ok((1.1, "2")),
            ForeignCertified => Ok((1.1, "2")),
            LimitedKs1 => Ok((1., "4")),
            _ => Err(Error::WrongProduct),
        }
    }
}
impl SteelBase {
    pub fn gamma_m(&self, control: Control) -> Result<f64, Error> {
        self.check_interpretation()?;
        Ok(control.resolve(self.product(), self.ryn_mpa())?.0)
    }
    pub fn gamma_source(&self, control: Control) -> Result<Source, Error> {
        let (_, row) = control.resolve(self.product(), self.ryn_mpa())?;
        Ok(Source::new(
            "6.1",
            "3",
            row,
            "γm",
            "1",
            "Условия контроля, происхождение и вид продукции",
            "В строке 2 порог для проката без статистического контроля строго выше 380 МПа. Для строки 4 требуются оба ограничения КС-1",
        ))
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MaterialFactor {
    /// Готовая графа СП. Неизвестное значение нельзя восстанавливать по отношению сопротивлений.
    IncludedInTable(Option<f64>),
    Applied(f64),
    UserDeclared,
}
pub const APPLICATION_FACTORS: [&str; 4] = ["γc", "γc1", "γu", "γn"];

/// Поправка относится к единственной характеристике запроса Calculation.
#[derive(Clone, Debug, PartialEq)]
pub struct Correction {
    pub id: String,
    pub multiplier: f64,
    pub basis: String,
}
impl Correction {
    pub fn validate_id(id: &str) -> Result<(), Error> {
        correction_key(id).map(|_| ())
    }
}
pub(super) fn corrected(mut value: f64, items: &[Correction]) -> Result<f64, Error> {
    let mut keys = BTreeSet::new();
    for x in items {
        if !keys.insert(correction_key(&x.id)?) {
            return Err(Error::DuplicateFactor(x.id.clone()));
        }
        reason(&x.basis)?;
        value = positive(
            value * positive(x.multiplier, "поправки")?,
            "сопротивления после поправки",
        )?;
    }
    Ok(value)
}
