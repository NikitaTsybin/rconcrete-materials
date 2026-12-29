use super::*;
use crate::material::{BaseSnapshot, Origin, ResolvedSnapshot, reason};

/// Только архивная метка НДМ. Не участвует в расчёте свойств.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NdmGroup {
    C1,
    C2,
    C3,
    C4,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NdmArchive {
    pub group: NdmGroup,
    pub basis: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SteelData {
    pub family: String,
    pub grade: String,
    pub product: Product,
    pub thickness_mm: Option<f64>,
    pub physical: Physical,
    pub strengths: Strengths,
    pub strength_origins: StrengthOrigins,
    /// Явное принятие границ одной из трёх спорных строк.
    pub interpretation: Option<String>,
    pub ndm: Option<NdmArchive>,
}
pub type SteelSnapshot = BaseSnapshot<SteelData>;
pub type DesignSnapshot = ResolvedSnapshot<SteelData, Calculation, ResultData>;

impl SteelBase {
    pub fn snapshot(&self) -> SteelSnapshot {
        self.0.clone()
    }
    pub fn with_ndm_group(mut self, group: NdmGroup, basis: &str) -> Result<Self, Error> {
        reason(basis)?;
        self.0.values.ndm = Some(NdmArchive {
            group,
            basis: basis.into(),
        });
        Ok(self)
    }
    /// Редактируемая заготовка. Проверка обязательна при restore.
    pub fn custom_copy(&self, id: &str, basis: &str) -> SteelSnapshot {
        SteelSnapshot {
            versions: self.0.versions.clone(),
            id: id.into(),
            origin: Origin::User {
                basis: basis.into(),
                derived_from: self.row().map(|r| r.id.into()),
            },
            values: self.data().clone(),
        }
    }
    pub fn custom(
        id: &str,
        basis: &str,
        grade: &str,
        product: Product,
        thickness_mm: Option<f64>,
        physical: Physical,
        strengths: Strengths,
    ) -> Result<Self, Error> {
        Self::restore(SteelSnapshot {
            versions: Sp16::current().versions(),
            id: id.into(),
            origin: Origin::User {
                basis: basis.into(),
                derived_from: None,
            },
            values: SteelData {
                family: FAMILY.into(),
                grade: grade.into(),
                product,
                thickness_mm,
                physical,
                strengths,
                strength_origins: StrengthOrigins::declared(strengths, basis),
                interpretation: None,
                ndm: None,
            },
        })
    }
    pub fn restore(saved: SteelSnapshot) -> Result<Self, Error> {
        let v = &saved.values;
        if v.family != FAMILY {
            return Err(Error::WrongFamily(v.family.clone()));
        }
        Sp16::current().check_versions(&saved.versions)?;
        saved.validate_origin()?;
        if let Some(t) = v.thickness_mm {
            check_size(t)?;
        }
        if let Some(a) = &v.ndm {
            reason(&a.basis)?;
        }
        let source_id = match &saved.origin {
            Origin::Catalog => Some(saved.id.as_str()),
            Origin::User { derived_from, .. } => {
                if v.grade.trim().is_empty() || v.grade.chars().any(char::is_control) {
                    return Err(Error::InvalidValue("класса стали"));
                }
                v.physical.check()?;
                v.strengths.check()?;
                derived_from.as_deref()
            }
        };
        let row = source_id.map(|id| Sp16::current().by_id(id)).transpose()?;
        if let Some(r) = row {
            if v.product.table() != r.table
                || v.grade != r.grade
                || v.thickness_mm.is_some_and(|t| !r.interval.contains(t))
            {
                return Err(Error::SnapshotMismatch);
            }
            if saved.origin == Origin::Catalog && v.physical != Physical::ROLLED {
                return Err(Error::SnapshotMismatch);
            }
        }
        v.strength_origins.check(v.strengths, row, &saved.origin)?;
        if let Some(b) = &v.interpretation {
            reason(b)?;
            if !row.is_some_and(|r| r.disputed) {
                return Err(Error::SnapshotMismatch);
            }
        }
        Ok(Self(saved))
    }
}
impl Design {
    pub fn snapshot(&self) -> DesignSnapshot {
        self.0.clone()
    }
    pub fn restore(saved: DesignSnapshot) -> Result<Self, Error> {
        let check = SteelBase::restore(saved.base.clone())?.calculate(saved.conditions.clone())?;
        if check.0 != saved {
            return Err(Error::SnapshotMismatch);
        }
        Ok(check)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagramChoice {
    pub path: Path,
    pub plateau: Plateau,
    pub basis: String,
}
pub type DiagramSnapshot = ResolvedSnapshot<SteelData, DiagramChoice, Vec<Point>>;

impl Diagram {
    pub fn snapshot(&self) -> DiagramSnapshot {
        DiagramSnapshot {
            base: self.base.clone(),
            conditions: DiagramChoice {
                path: self.path,
                plateau: self.plateau,
                basis: self.basis.clone(),
            },
            values: self.points.clone(),
        }
    }
    pub fn restore(saved: DiagramSnapshot) -> Result<Self, Error> {
        let c = saved.conditions;
        let check = SteelBase::restore(saved.base)?.diagram(c.path, c.plateau, &c.basis)?;
        if check.points != saved.values {
            return Err(Error::SnapshotMismatch);
        }
        Ok(check)
    }
}
