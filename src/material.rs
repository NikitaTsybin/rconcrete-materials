//! Значения в снимках открыты для записи в формат приложения.
//! Только проверенные базовые материалы допускают применение условий.
use crate::Error;
use crate::source::EDITION;

pub const SNAPSHOT_SCHEMA: u16 = 1;
pub const DATA_VERSION: &str = "2026-12-29.2";
// В 0.1.1 изменилась проверка применимости. Строки каталога 0.1.0 идентичны.
// При восстановлении сохраняем версию исходной базы и проверяем сами поля.
const DATA_010: &str = "2026-12-29.1";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Versions {
    pub schema: u16,
    pub edition: String,
    pub data: String,
}
impl Versions {
    pub fn current() -> Self {
        Self {
            schema: SNAPSHOT_SCHEMA,
            edition: EDITION.into(),
            data: DATA_VERSION.into(),
        }
    }
    /// Проверка перед восстановлением расчётного объекта. Для просмотра старой
    /// записи достаточно читать поля снимка без обращения к каталогу.
    pub fn check(&self) -> Result<(), Error> {
        self.check_for(SNAPSHOT_SCHEMA, EDITION, &[DATA_VERSION, DATA_010])
    }

    pub(crate) fn check_for(&self, schema: u16, edition: &str, data: &[&str]) -> Result<(), Error> {
        if self.schema != schema {
            return Err(Error::UnsupportedSchema(self.schema));
        }
        if self.edition != edition {
            return Err(Error::UnknownEdition(self.edition.clone()));
        }
        if !data.contains(&self.data.as_str()) {
            return Err(Error::DataVersionMismatch(self.data.clone()));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    Catalog,
    User {
        basis: String,
        derived_from: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct BaseSnapshot<T> {
    pub versions: Versions,
    pub id: String,
    pub origin: Origin,
    pub values: T,
}
impl<T> BaseSnapshot<T> {
    pub(crate) fn catalog(id: String, values: T) -> Self {
        Self {
            versions: Versions::current(),
            id,
            origin: Origin::Catalog,
            values,
        }
    }
    pub(crate) fn user(id: &str, basis: &str, derived_from: Option<String>, values: T) -> Self {
        Self {
            versions: Versions::current(),
            id: id.into(),
            origin: Origin::User {
                basis: basis.into(),
                derived_from,
            },
            values,
        }
    }
    pub(crate) fn validate_header(&self) -> Result<(), Error> {
        self.versions.check()?;
        self.validate_origin()
    }
    pub(crate) fn validate_origin(&self) -> Result<(), Error> {
        if let Origin::User {
            basis,
            derived_from,
        } = &self.origin
        {
            user_id(&self.id)?;
            reason(basis)?;
            if let Some(parent) = derived_from {
                reason(parent)?;
                if *parent == self.id {
                    return Err(Error::InvalidValue("ID копии совпадает с исходным"));
                }
            }
        }
        Ok(())
    }
}

/// Архив результата. Параметр C хранит условия, V — уже полученные числа.
/// Никаких методов повторного применения коэффициентов у архива нет.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedSnapshot<T, C, V> {
    pub base: BaseSnapshot<T>,
    pub conditions: C,
    pub values: V,
}

/// Плотность по паспорту или данным пользователя. Объёмный вес конструкции
/// задаёт приложение, независимо от этой величины.
#[derive(Clone, Debug, PartialEq)]
pub struct Density {
    pub kg_m3: f64,
    pub basis: String,
}
impl Density {
    pub fn new(kg_m3: f64, basis: &str) -> Result<Self, Error> {
        positive(kg_m3, "плотности")?;
        reason(basis)?;
        Ok(Self {
            kg_m3,
            basis: basis.into(),
        })
    }
    pub(crate) fn check(&self) -> Result<(), Error> {
        positive(self.kg_m3, "плотности")?;
        reason(&self.basis)
    }
}

pub(crate) fn positive(v: f64, field: &'static str) -> Result<f64, Error> {
    if v.is_finite() && v > 0.0 {
        Ok(v)
    } else {
        Err(Error::InvalidValue(field))
    }
}
pub(crate) fn reason(s: &str) -> Result<(), Error> {
    if s.trim().is_empty() || s.chars().any(char::is_control) {
        Err(Error::MissingCondition("основание"))
    } else {
        Ok(())
    }
}
pub(crate) fn user_id(id: &str) -> Result<(), Error> {
    let Some(key) = id.strip_prefix("user/") else {
        return Err(Error::InvalidValue("ID user/…"));
    };
    if key.is_empty()
        || key
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '/')
    {
        return Err(Error::InvalidValue("ID user/…"));
    }
    Ok(())
}

/// Полный ID имеет вид user/lot-17. Для сравнения игнорируем регистр,
/// дефис и подчёркивание. Исходная запись сохраняется в снимке.
pub(crate) fn correction_key(id: &str) -> Result<String, Error> {
    let invalid = Error::InvalidValue("ID поправки user/…");
    let name = id.strip_prefix("user/").ok_or_else(|| invalid.clone())?;
    let key = name.to_ascii_lowercase().replace(['-', '_'], "");
    // Сохраняем диагностику повтора и для прежних обозначений через γ.
    // Остальные нестандартные записи отсекает положительный список ASCII.
    if key.starts_with("gamma") || key.starts_with(['γ', 'Γ']) {
        return Err(Error::DuplicateFactor(id.into()));
    }
    if name
        .split(['-', '_'])
        .any(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return Err(invalid);
    }
    Ok(key)
}
