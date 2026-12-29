//! Происхождение каждой из четырёх исходных граф независимо от владельца записи.
use super::*;
use crate::{
    Error,
    material::{BaseSnapshot, Origin, positive, reason},
};

/// Заявление связано с конкретным числом и, у Ry и Ru, с исходным Ryn или Run.
/// Сверка чисел проверяет заявление, но никогда не создаёт его.
#[derive(Clone, Debug, PartialEq)]
pub enum StrengthOrigin {
    Table,
    Missing,
    Declared {
        basis: String,
        value_mpa: f64,
        input_mpa: Option<f64>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct StrengthOrigins {
    pub ryn: StrengthOrigin,
    pub run: StrengthOrigin,
    pub ry: StrengthOrigin,
    pub ru: StrengthOrigin,
}

impl StrengthOrigins {
    pub(super) fn table(s: Strengths) -> Self {
        use StrengthOrigin::*;
        Self {
            ryn: Table,
            run: Table,
            ry: if s.ry_mpa.is_some() { Table } else { Missing },
            ru: if s.ru_mpa.is_some() { Table } else { Missing },
        }
    }

    pub(super) fn declared(s: Strengths, basis: &str) -> Self {
        let declare = |value_mpa, input_mpa| StrengthOrigin::Declared {
            basis: basis.into(),
            value_mpa,
            input_mpa,
        };
        Self {
            ryn: declare(s.ryn_mpa, None),
            run: declare(s.run_mpa, None),
            ry: s
                .ry_mpa
                .map_or(StrengthOrigin::Missing, |y| declare(y, Some(s.ryn_mpa))),
            ru: s
                .ru_mpa
                .map_or(StrengthOrigin::Missing, |u| declare(u, Some(s.run_mpa))),
        }
    }

    pub fn get(&self, key: Strength) -> Result<&StrengthOrigin, Error> {
        match key {
            Strength::Ryn => Ok(&self.ryn),
            Strength::Run => Ok(&self.run),
            Strength::Ry => Ok(&self.ry),
            Strength::Ru => Ok(&self.ru),
            _ => Err(Error::InvalidValue("ожидается Ryn, Run, Ry или Ru")),
        }
    }

    pub(super) fn check(
        &self,
        s: Strengths,
        row: Option<&Row>,
        origin: &Origin,
    ) -> Result<(), Error> {
        if *origin == Origin::Catalog {
            let r = row.ok_or(Error::SnapshotMismatch)?;
            if self != &Self::table(r.strengths) || s != r.strengths {
                return Err(Error::SnapshotMismatch);
            }
            return Ok(());
        }
        // Готовая графа СП допустима только при сохранении исходной нормативной графы.
        use StrengthOrigin::*;
        if (self.ry == Table && self.ryn != Table) || (self.ru == Table && self.run != Table) {
            return Err(Error::SnapshotMismatch);
        }
        for (key, value, input) in [
            (Strength::Ryn, Some(s.ryn_mpa), None),
            (Strength::Run, Some(s.run_mpa), None),
            (Strength::Ry, s.ry_mpa, Some(s.ryn_mpa)),
            (Strength::Ru, s.ru_mpa, Some(s.run_mpa)),
        ] {
            match (self.get(key)?, value) {
                (Missing, None) => {}
                (Table, Some(x)) => {
                    let r = row.ok_or(Error::SnapshotMismatch)?;
                    if r.strengths.get(key, r.table.name()) != Ok(x) {
                        return Err(Error::SnapshotMismatch);
                    }
                }
                (
                    Declared {
                        basis,
                        value_mpa,
                        input_mpa,
                    },
                    Some(x),
                ) if *value_mpa == x && *input_mpa == input => reason(basis)?,
                _ => return Err(Error::SnapshotMismatch),
            }
        }
        Ok(())
    }
}

impl BaseSnapshot<SteelData> {
    /// Явное задание в пользовательской записи. Новое Ryn снимает Ry, новое Run
    /// снимает Ru даже при совпадении чисел. Сначала задайте исходные графы.
    /// Полная проверка изменённого набора выполняется в SteelBase::restore.
    pub fn declare_strength(
        &mut self,
        key: Strength,
        value_mpa: f64,
        basis: &str,
    ) -> Result<(), Error> {
        if self.origin == Origin::Catalog {
            return Err(Error::OutsideScope(
                "сначала создайте пользовательскую копию",
            ));
        }
        reason(basis)?;
        positive(value_mpa, key.name())?;
        let s = &mut self.values.strengths;
        let sources = &mut self.values.strength_origins;
        let declared = |input_mpa| StrengthOrigin::Declared {
            basis: basis.into(),
            value_mpa,
            input_mpa,
        };
        match key {
            Strength::Ryn => {
                s.ryn_mpa = value_mpa;
                sources.ryn = declared(None);
                s.ry_mpa = None;
                sources.ry = StrengthOrigin::Missing;
            }
            Strength::Run => {
                s.run_mpa = value_mpa;
                sources.run = declared(None);
                s.ru_mpa = None;
                sources.ru = StrengthOrigin::Missing;
            }
            Strength::Ry => {
                s.ry_mpa = Some(value_mpa);
                sources.ry = declared(Some(s.ryn_mpa));
            }
            Strength::Ru => {
                s.ru_mpa = Some(value_mpa);
                sources.ru = declared(Some(s.run_mpa));
            }
            _ => return Err(Error::InvalidValue("ожидается Ryn, Run, Ry или Ru")),
        }
        Ok(())
    }
}
