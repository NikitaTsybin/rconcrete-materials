use super::*;
use crate::material::{Origin, positive, reason};

/// Исходная пара и независимые готовые значения. Прочерк не равен нулю.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strengths {
    pub ryn_mpa: f64,
    pub run_mpa: f64,
    pub ry_mpa: Option<f64>,
    pub ru_mpa: Option<f64>,
}
impl Strengths {
    pub(super) fn get(self, key: Strength, reference: &'static str) -> Result<f64, Error> {
        match key {
            Strength::Ryn => Some(self.ryn_mpa),
            Strength::Run => Some(self.run_mpa),
            Strength::Ry => self.ry_mpa,
            Strength::Ru => self.ru_mpa,
            _ => None,
        }
        .ok_or(Error::NotTabulated {
            property: key.name(),
            reference,
        })
    }
    pub(super) fn check(self) -> Result<(), Error> {
        let yn = positive(self.ryn_mpa, "Ryn")?;
        let un = positive(self.run_mpa, "Run")?;
        if yn > un {
            return Err(Error::InvalidValue("Ryn > Run"));
        }
        for (x, max, name) in [(self.ry_mpa, yn, "Ry"), (self.ru_mpa, un, "Ru")] {
            if let Some(v) = x
                && positive(v, name)? > max
            {
                return Err(Error::InvalidValue(name));
            }
        }
        if let (Some(y), Some(u)) = (self.ry_mpa, self.ru_mpa)
            && y > u
        {
            return Err(Error::InvalidValue("Ry > Ru"));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SteelBase(pub(super) SteelSnapshot);
impl SteelBase {
    pub fn id(&self) -> &str {
        &self.0.id
    }
    pub fn origin(&self) -> &Origin {
        &self.0.origin
    }
    pub fn data(&self) -> &SteelData {
        &self.0.values
    }
    pub fn grade(&self) -> &str {
        &self.data().grade
    }
    pub fn product(&self) -> Product {
        self.data().product
    }
    pub fn physical(&self) -> Physical {
        self.data().physical
    }
    pub fn elastic_modulus_mpa(&self) -> f64 {
        self.physical().elastic_modulus_mpa
    }
    pub fn ryn_mpa(&self) -> f64 {
        self.data().strengths.ryn_mpa
    }
    pub fn run_mpa(&self) -> f64 {
        self.data().strengths.run_mpa
    }
    /// Готовое Ry текущей записи в МПа, включая явное пользовательское значение.
    /// Для исходной графы СП вызовите [Self::row] и затем [Row::tabulated_ry_mpa].
    /// Происхождение показывает [Self::source] с [Strength::Ry].
    /// Это справочный запрос. Для расчёта с проверкой ограничений см. [Self::published].
    pub fn tabulated_ry_mpa(&self) -> Result<f64, Error> {
        self.reference_mpa(Strength::Ry)
    }
    /// Готовое Ru текущей записи в МПа, включая явное пользовательское значение.
    /// Для исходной графы СП вызовите [Self::row] и затем [Row::tabulated_ru_mpa].
    /// Происхождение показывает [Self::source] с [Strength::Ru].
    /// Это справочный запрос. Для расчёта с проверкой ограничений см. [Self::published].
    pub fn tabulated_ru_mpa(&self) -> Result<f64, Error> {
        self.reference_mpa(Strength::Ru)
    }
    /// Справочное чтение. Для расчёта по спорному диапазону см. accept_interpretation.
    pub fn reference_mpa(&self, key: Strength) -> Result<f64, Error> {
        self.data().strengths.get(
            key,
            self.row().map_or("пользовательской базе", |r| {
                r.table.name()
            }),
        )
    }
    pub fn physical_source(&self, key: PhysicalProperty) -> Source {
        key.source().with_origin(self.origin())
    }
    pub fn source(&self, key: Strength) -> Result<Source, Error> {
        self.reference_mpa(key)?;
        let src = match self.row() {
            Some(r) => Source::row(r, key),
            None => Source::new(
                "",
                "пользовательский материал",
                self.id(),
                key.name(),
                "МПа",
                "Только для заданного материала",
                "См. основание пользователя",
            ),
        };
        match self.data().strength_origins.get(key)? {
            StrengthOrigin::Table => Ok(src),
            StrengthOrigin::Declared { basis, .. } => {
                let mut src = src.with_origin(&Origin::User {
                    basis: basis.clone(),
                    derived_from: self.row().map(|r| r.id.into()),
                });
                src.notes =
                    "Задано пользователем. Ссылка на строку СП указывает только на прототип";
                Ok(src)
            }
            StrengthOrigin::Missing => Err(Error::SnapshotMismatch),
        }
    }
    /// Исходная нормативная строка, в том числе для проектной копии.
    /// У самостоятельного пользовательского материала без прототипа возвращает `None`.
    pub fn row(&self) -> Option<&'static Row> {
        let id = match self.origin() {
            Origin::Catalog => self.id(),
            Origin::User { derived_from, .. } => derived_from.as_deref()?,
        };
        Sp16::current().by_id(id).ok()
    }
    pub fn disputed(&self) -> bool {
        self.row().is_some_and(|r| r.disputed)
    }
    pub fn accept_interpretation(mut self, basis: &str) -> Result<Self, Error> {
        if !self.disputed() {
            return Err(Error::InvalidValue("строка без разночтения"));
        }
        reason(basis)?;
        self.0.values.interpretation = Some(basis.to_owned());
        Ok(self)
    }
    pub(super) fn check_interpretation(&self) -> Result<(), Error> {
        if self.disputed() && self.data().interpretation.is_none() {
            return Err(Error::DisputedInterval(self.id().to_owned()));
        }
        Ok(())
    }
}
