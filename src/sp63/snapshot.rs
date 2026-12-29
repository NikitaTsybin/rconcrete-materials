//! Проверка при возврате из DTO в типизированный результат текущей версии.
//! Контрольный расчёт выполняется только от сохранённой базы.
//! Для чтения прежних чисел напрямую используют открытые поля снимка.

use super::*;
use crate::Error;
impl ConcreteUls {
    pub fn restore(saved: ConcreteUlsSnapshot) -> Result<Self, Error> {
        let check = ConcreteBase::restore(saved.base.clone())?.uls(saved.conditions.clone())?;
        if check.0 != saved {
            return Err(Error::SnapshotMismatch);
        }
        Ok(Self(saved))
    }
}
impl ConcreteSls {
    pub fn restore(saved: ConcreteSlsSnapshot) -> Result<Self, Error> {
        let check = ConcreteBase::restore(saved.base.clone())?.sls();
        if check.0 != saved {
            return Err(Error::SnapshotMismatch);
        }
        Ok(Self(saved))
    }
}
impl RebarUls {
    pub fn restore(saved: RebarUlsSnapshot) -> Result<Self, Error> {
        let check = RebarBase::restore(saved.base.clone())?.uls(saved.conditions.clone())?;
        if check.0 != saved {
            return Err(Error::SnapshotMismatch);
        }
        Ok(Self(saved))
    }
}
impl RebarSls {
    pub fn restore(saved: RebarSlsSnapshot) -> Result<Self, Error> {
        let check = RebarBase::restore(saved.base.clone())?.sls();
        if check.0 != saved {
            return Err(Error::SnapshotMismatch);
        }
        Ok(Self(saved))
    }
}
