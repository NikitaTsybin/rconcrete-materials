use super::{concrete::*, reinforcement::*};
use crate::{Error, source::EDITION};

/// Явная редакция. Поиск по ID принимает только канонические ключи.
#[derive(Clone, Copy, Debug)]
pub struct Sp63(());
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Material {
    Concrete(ConcreteBase),
    Rebar(RebarBase),
    TensionClass(Bt),
}
impl Material {
    pub fn id(&self) -> &str {
        match self {
            Self::Concrete(c) => c.id(),
            Self::Rebar(r) => r.id(),
            Self::TensionClass(t) => t.id(),
        }
    }
}

fn normalize(s: &str) -> String {
    s.trim()
        .to_uppercase()
        .replace('А', "A")
        .replace('В', "B")
        .replace('Р', "P")
        .replace('К', "K")
        .replace('Т', "T")
        .replace(',', ".")
}
impl Sp63 {
    pub const fn amendments_1_2() -> Self {
        Self(())
    }
    pub fn edition(self) -> &'static str {
        EDITION
    }
    pub fn for_edition(edition: &str) -> Result<Self, Error> {
        if edition == EDITION {
            Ok(Self(()))
        } else {
            Err(Error::UnknownEdition(edition.into()))
        }
    }
    pub fn concretes(self) -> impl ExactSizeIterator<Item = ConcreteBase> {
        HEAVY.iter().map(ConcreteBase::from_row)
    }
    pub fn tension_classes(self) -> impl ExactSizeIterator<Item = Bt> {
        TENSION.iter().copied()
    }
    pub fn rebars(self) -> impl ExactSizeIterator<Item = RebarBase> {
        STEELS.iter().map(RebarBase::from_row)
    }
    pub fn heavy_concrete(self, name: &str) -> Result<ConcreteBase, Error> {
        let key = normalize(name);
        HEAVY
            .iter()
            .find(|row| row.0 == key)
            .map(ConcreteBase::from_row)
            .ok_or_else(|| Error::UnknownClass(name.into()))
    }
    pub fn bt(self, name: &str) -> Result<Bt, Error> {
        let mut key = normalize(name);
        if key == "BT2" || key == "BT4" {
            key.push_str(".0");
        }
        self.tension_classes()
            .find(|row| row.class().eq_ignore_ascii_case(&key))
            .ok_or_else(|| Error::UnknownClass(name.into()))
    }
    pub fn rebar(self, name: &str) -> Result<RebarBase, Error> {
        let key = normalize(name);
        STEELS
            .iter()
            .find(|row| row.class.eq_ignore_ascii_case(&key))
            .map(RebarBase::from_row)
            .ok_or_else(|| Error::UnknownClass(name.into()))
    }
    /// Локальное обозначение по примечанию к табл. 6.13.
    pub fn gost6727(self, name: &str) -> Result<RebarBase, Error> {
        match normalize(name).as_str() {
            "BP1" | "BP500" => self.rebar("Bp500"),
            _ => Err(Error::UnknownClass(name.into())),
        }
    }
    pub fn by_id(self, id: &str) -> Result<Material, Error> {
        let unknown = || Error::UnknownClass(id.into());
        let value = if let Some(name) = id.strip_prefix("sp63/concrete/heavy/") {
            let mut parts = name.split('+');
            let mut base = self.heavy_concrete(parts.next().ok_or_else(unknown)?)?;
            if let Some(bt) = parts.next() {
                base = base.with_bt(self.bt(bt)?)?;
            }
            Material::Concrete(base)
        } else if let Some(name) = id.strip_prefix("sp63/rebar/") {
            Material::Rebar(self.rebar(name)?)
        } else if let Some(name) = id.strip_prefix("sp63/concrete/tension/") {
            Material::TensionClass(self.bt(name)?)
        } else {
            return Err(unknown());
        };
        if value.id() != id {
            return Err(unknown());
        }
        Ok(value)
    }
}
