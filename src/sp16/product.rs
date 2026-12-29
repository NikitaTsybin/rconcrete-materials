use super::*;
use crate::material::{BaseSnapshot, Origin};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Table {
    V3,
    V4,
    V5,
}
impl Table {
    pub const fn name(self) -> &'static str {
        match self {
            Self::V3 => "В.3",
            Self::V4 => "В.4",
            Self::V5 => "В.5",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Product {
    Plate,
    UniversalWideFlat,
    LongBar,
    ParallelFlangeI,
    OtherRolledShape,
    BentFromSheet,
    WeldedTube,
    HotFinishedSeamlessTube,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dimension {
    Stock,
    Flange,
    Wall,
    ParentSheet,
}
impl Product {
    pub const fn table(self) -> Table {
        match self {
            Self::ParallelFlangeI => Table::V4,
            Self::OtherRolledShape => Table::V5,
            _ => Table::V3,
        }
    }
    /// Какую номинальную толщину передавать в запросе, мм.
    pub const fn dimension(self) -> Dimension {
        match self {
            Self::ParallelFlangeI | Self::OtherRolledShape => Dimension::Flange,
            Self::WeldedTube | Self::HotFinishedSeamlessTube => Dimension::Wall,
            Self::BentFromSheet => Dimension::ParentSheet,
            _ => Dimension::Stock,
        }
    }
    pub const fn note(self) -> &'static str {
        match self {
            Self::LongBar => {
                "Сортовой прокат указан в заголовке В.3. Проверить нормируемый размер и применимость по п. 6.1"
            }
            Self::BentFromSheet => "Сопротивления исходного листа, п. 6.2",
            Self::HotFinishedSeamlessTube => {
                "Стенка трубы. Для расчёта учитывать специальное условие табл. 3"
            }
            Self::WeldedTube => "Стенка трубы. Характеристики шва проверяют отдельно",
            Self::ParallelFlangeI | Self::OtherRolledShape => "Номинальная толщина полки",
            _ => "Номинальная толщина проката",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    pub lower_mm: f64,
    pub lower_inclusive: bool,
    pub upper_mm: Option<f64>,
    pub upper_inclusive: bool,
}
impl Interval {
    pub fn contains(self, t: f64) -> bool {
        t.is_finite()
            && t > 0.
            && (t > self.lower_mm || (self.lower_inclusive && t == self.lower_mm))
            && self
                .upper_mm
                .is_none_or(|b| t < b || (self.upper_inclusive && t == b))
    }
}
pub(super) fn check_size(t: f64) -> Result<(), Error> {
    if t.is_finite() && t > 0. {
        Ok(())
    } else {
        Err(Error::InvalidThickness)
    }
}

/// Строка справочника без выбора конкретного изделия. Числа читаются
/// и при спорной границе. Расчёт возможен только от проверенной базы.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub id: &'static str,
    pub grade: &'static str,
    pub table: Table,
    pub interval: Interval,
    pub disputed: bool,
    pub strengths: Strengths,
}
impl Row {
    pub fn interval_source(&self) -> Source {
        let mut s = Source::new(
            "6.1",
            self.table.name(),
            self.id,
            "Толщина",
            "мм",
            "Номинальный определяющий размер",
            if self.disputed {
                "Рабочая трактовка разночтения, не официальная поправка"
            } else {
                "Общий стык относится к предыдущей строке. Явное включение нижней границы сохраняется"
            },
        );
        if self.disputed {
            s.obtained = Obtained::Interpretation
        }
        s
    }
    pub fn elastic_modulus_mpa(&self) -> f64 {
        Physical::ROLLED.elastic_modulus_mpa
    }
    pub fn ryn_mpa(&self) -> f64 {
        self.strengths.ryn_mpa
    }
    pub fn run_mpa(&self) -> f64 {
        self.strengths.run_mpa
    }
    pub fn tabulated_ry_mpa(&self) -> Result<f64, Error> {
        self.strengths.get(Strength::Ry, self.table.name())
    }
    pub fn tabulated_ru_mpa(&self) -> Result<f64, Error> {
        self.strengths.get(Strength::Ru, self.table.name())
    }
    pub fn source(&self, key: Strength) -> Result<Source, Error> {
        self.strengths.get(key, self.table.name())?;
        Ok(Source::row(self, key))
    }
    /// Связать точный ключ с видом продукции и при наличии с толщиной.
    pub fn bind(&self, product: Product, thickness_mm: Option<f64>) -> Result<SteelBase, Error> {
        let sp = Sp16::current();
        if sp.by_id(self.id)? != self {
            return Err(Error::SnapshotMismatch);
        }
        if self.table != product.table() {
            return Err(Error::WrongProduct);
        }
        if let Some(t) = thickness_mm {
            check_size(t)?;
            if !self.interval.contains(t) {
                return Err(Error::OutsideScope("толщина строки СП 16"));
            }
        }
        Ok(SteelBase(BaseSnapshot {
            id: self.id.into(),
            origin: Origin::Catalog,
            versions: sp.versions(),
            values: SteelData {
                family: FAMILY.into(),
                grade: self.grade.into(),
                product,
                thickness_mm,
                physical: Physical::ROLLED,
                strengths: self.strengths,
                strength_origins: StrengthOrigins::table(self.strengths),
                interpretation: None,
                ndm: None,
            },
        }))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Query<'a> {
    pub grade: &'a str,
    pub product: Option<Product>,
    pub thickness_mm: Option<f64>,
}

fn canonical(s: &str) -> String {
    let mut name = String::new();
    for c in s.trim().chars() {
        name.push(match c {
            'c' | 'C' | 'с' => 'С',
            'b' | 'B' | 'б' => 'Б',
            'p' | 'P' | 'п' => 'П',
            'k' | 'K' | 'к' => 'К',
            x => x,
        });
    }
    if name == "С355К" {
        "С355-К".into()
    } else {
        name
    }
}
impl Sp16 {
    pub fn rows(self) -> &'static [Row] {
        catalog::ROWS
    }
    pub fn classes(self, product: Option<Product>) -> Vec<&'static str> {
        let mut grades: Vec<_> = self
            .rows()
            .iter()
            .filter(|r| product.is_none_or(|p| p.table() == r.table))
            .map(|r| r.grade)
            .collect();
        grades.sort_unstable();
        grades.dedup();
        grades
    }
    pub fn by_id(self, id: &str) -> Result<&'static Row, Error> {
        self.rows()
            .iter()
            .find(|r| r.id == id)
            .ok_or_else(|| Error::UnknownId(id.into()))
    }
    pub fn ranges(self, grade: &str, product: Product) -> Result<Vec<&'static Row>, Error> {
        self.candidates(Query {
            grade,
            product: Some(product),
            thickness_mm: None,
        })
    }
    pub fn candidates(self, q: Query<'_>) -> Result<Vec<&'static Row>, Error> {
        if let Some(t) = q.thickness_mm {
            check_size(t)?;
        }
        let name = canonical(q.grade);
        let mut rows: Vec<_> = self.rows().iter().filter(|r| r.grade == name).collect();
        if rows.is_empty() {
            return Err(Error::UnknownClass(q.grade.into()));
        }
        rows.retain(|r| q.product.is_none_or(|p| p.table() == r.table));
        if rows.is_empty() {
            return Err(Error::WrongProduct);
        }
        if let Some(t) = q.thickness_mm {
            let gap = rows
                .iter()
                .any(|r| r.interval.upper_mm.is_some_and(|b| b < t))
                && rows.iter().any(|r| r.interval.lower_mm > t);
            rows.retain(|r| r.interval.contains(t));
            if rows.is_empty() {
                return Err(if gap {
                    Error::ThicknessGap
                } else {
                    Error::OutsideScope("толщина проката по СП 16")
                });
            }
        }
        Ok(rows)
    }
    pub fn select(self, q: Query<'_>) -> Result<SteelBase, Error> {
        let rows = self.candidates(q)?;
        let [row] = rows.as_slice() else {
            return Err(Error::Ambiguous(rows.iter().map(|r| r.id.into()).collect()));
        };
        let product = q.product.ok_or(Error::MissingCondition("вид продукции"))?;
        let t = q
            .thickness_mm
            .ok_or(Error::MissingCondition("номинальную толщину"))?;
        row.bind(product, Some(t))
    }
    pub fn steel(
        self,
        grade: &str,
        product: Product,
        thickness_mm: f64,
    ) -> Result<SteelBase, Error> {
        self.select(Query {
            grade,
            product: Some(product),
            thickness_mm: Some(thickness_mm),
        })
    }
    pub fn plate(self, grade: &str, t: f64) -> Result<SteelBase, Error> {
        self.steel(grade, Product::Plate, t)
    }
    pub fn parallel_flange_i(self, grade: &str, t: f64) -> Result<SteelBase, Error> {
        self.steel(grade, Product::ParallelFlangeI, t)
    }
    pub fn shaped_product(self, grade: &str, t: f64) -> Result<SteelBase, Error> {
        self.steel(grade, Product::OtherRolledShape, t)
    }
}
