//! Конструкционная сталь. Справочный выбор не удостоверяет поставку изделия.
//! Нормативные основания и принятые границы описаны в SOURCES_SP16.md.
mod applicability;
mod catalog;
mod diagrams;
mod factors;
mod physical;
mod product;
mod provenance;
mod resistance;
mod snapshot;
mod source;
mod steel;

use crate::{Error, material::Versions};
pub use applicability::*;
pub use diagrams::*;
pub use factors::*;
pub use physical::*;
pub use product::*;
pub use provenance::*;
pub use resistance::*;
pub use snapshot::*;
pub use source::*;
pub use steel::*;

pub const FAMILY: &str = "sp16";
pub const EDITION: &str = "sp16.13330.2017+1+2+3+4+5+6/corr-2018-10_2021-07_2023-04_2024-03";
pub const DATA_VERSION: &str = "2026-12-29.2";
pub const SNAPSHOT_SCHEMA: u16 = 2;

/// Нормативный комплект с независимой политикой совместимости снимков.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sp16(());
impl Sp16 {
    pub const fn current() -> Self {
        Self(())
    }
    pub fn for_edition(key: &str) -> Result<Self, Error> {
        if key == EDITION {
            Ok(Self::current())
        } else {
            Err(Error::UnknownEdition(key.into()))
        }
    }
    pub fn versions(self) -> Versions {
        Versions {
            schema: SNAPSHOT_SCHEMA,
            edition: EDITION.into(),
            data: DATA_VERSION.into(),
        }
    }
    /// Проверка заголовка СП 16. Для проверки всех полей используйте restore.
    pub fn check_versions(self, versions: &Versions) -> Result<(), Error> {
        versions.check_for(SNAPSHOT_SCHEMA, EDITION, &[DATA_VERSION])
    }
    pub const fn rolled_physical(self) -> Physical {
        Physical::ROLLED
    }
}
