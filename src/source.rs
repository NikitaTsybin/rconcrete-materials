//! Реестр оснований СП 63. Для СП 16 см. [crate::sp16::Source] и SOURCES_SP16.md.
//! Строка таблицы определяется ключом материала,
//! классом Bt или явно переданным условием (влажность, диаметр).
pub const EDITION: &str = "sp63.13330.2018+1+2";
pub const GOST34028: &str = "ГОСТ 34028-2016 (ИУС 3-2018, 1-2022)";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceRef {
    pub document: &'static str,
    pub clause: &'static str,
    pub reference: &'static str,
    pub scope: &'static str,
    pub unit: &'static str,
}
/// Основание нормативной величины. Для пользовательской записи сначала
/// проверяют Origin, для поправок — basis каждой поправки.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Property {
    HeavyClass,
    HeavyDensity,
    ConcreteService,
    ConcreteStrength,
    BtService,
    BtStrength,
    BtFormula,
    ConcreteUse,
    ConcreteFactors,
    DeformationExposure,
    ElasticModulus,
    ShearModulus,
    Poisson,
    Expansion,
    Creep,
    LongModulus,
    ShortStrains,
    LongStrains,
    ConcreteDiagram,
    DiagramPurpose,
    Nonlinear,
    SteelService,
    Diameter,
    SteelStrength,
    Transverse,
    SteelElasticity,
    SteelDiagram,
    Profile,
    SteelUse,
    SteelTemperature,
    NominalMass,
    ReferenceDensity,
}
impl Property {
    pub const fn source(self) -> SourceRef {
        use Property::*;
        let (clause, reference, scope, unit) = match self {
            HeavyClass => ("6.1.4", "6.1", "Тяжёлый бетон, класс B", "МПа"),
            HeavyDensity => (
                "6.1.1",
                "абз. 2",
                "Средняя плотность тяжёлого бетона",
                "кг/м³",
            ),
            ConcreteService => (
                "6.1.10–11",
                "6.7",
                "Тяжёлый бетон по B, норматив и ПС2",
                "МПа",
            ),
            ConcreteStrength => (
                "6.1.11",
                "6.8, прим. 5, (6.1)–(6.2)",
                "Тяжёлый бетон по B, ПС1",
                "МПа",
            ),
            BtService => (
                "6.1.4, 6.1.10–11",
                "6.2, (6.2)",
                "Класс по растяжению Bt, норматив и ПС2",
                "МПа",
            ),
            BtFormula => (
                "6.1.11",
                "(6.2), γbt = 1,3",
                "Bt3,6–Bt4,8 из табл. 6.2, ПС1",
                "МПа",
            ),
            BtStrength => ("6.1.11", "6.9", "Класс по растяжению Bt, ПС1", "МПа"),
            ConcreteUse => (
                "6.1.6",
                "изм. 1, 2",
                "Минимальный класс, передаточная прочность",
                "МПа",
            ),
            DeformationExposure => (
                "6.1.27",
                "γbt ≤ 1",
                "Деформации при замораживании и отрицательных температурах",
                "1",
            ),
            ConcreteFactors => (
                "6.1.12",
                "а–в, γb5",
                "Статическое действие, тяжёлый бетон",
                "1",
            ),
            ElasticModulus => ("6.1.15", "6.11 × 1000", "Тяжёлый бетон", "МПа"),
            ShearModulus => ("6.1.15", "0,4 Eb", "Начальный модуль сдвига", "МПа"),
            Poisson => ("6.1.17", "ν", "Допускаемое значение", "1"),
            Expansion => ("6.1.18", "α", "Тяжёлый бетон, −40…+50 °C", "1/°C"),
            Creep => (
                "6.1.16",
                "6.12, прим.",
                "Класс B и влажность тёплого месяца",
                "1",
            ),
            LongModulus => ("6.1.15", "(6.3)", "Продолжительное действие", "МПа"),
            ShortStrains => (
                "6.1.14, 6.1.20–22",
                "рис. 6.1",
                "Непродолжительное действие",
                "1",
            ),
            LongStrains => (
                "6.1.14",
                "6.10, прим. 1–2",
                "Продолжительное действие, влажность",
                "1",
            ),
            ConcreteDiagram => ("6.1.19–22", "(6.4)–(6.9)", "Одноосное состояние", "МПа, 1"),
            Nonlinear => (
                "Г.1–Г.2",
                "(Г.1)–(Г.10)",
                "Тяжёлый бетон, исходная диаграмма",
                "МПа, 1, мм",
            ),
            DiagramPurpose => ("6.1.23–26", "вид расчёта", "НДМ", "1"),
            SteelService => ("6.2.7–8", "6.13", "Растяжение, норматив и ПС2", "МПа"),
            Diameter => ("6.2.7", "6.13", "Диаметр по классу", "мм"),
            SteelStrength => (
                "6.2.8",
                "(6.10), 6.14, прим.",
                "ПС1, скобки для кратковременной нагрузки",
                "МПа",
            ),
            Transverse => ("6.2.9", "6.15", "Поперечная арматура, ПС1", "МПа"),
            SteelElasticity => ("6.2.12", "Es", "Растяжение и сжатие", "МПа"),
            SteelDiagram => (
                "6.2.11–15",
                "(6.11)–(6.16), рис. 6.2",
                "Явно перечисленные классы",
                "МПа, 1",
            ),
            Profile => (
                "6.2.2–5, 10.3.24",
                "(10.2), изм. 2",
                "Вид, технология и поверхность",
                "—",
            ),
            SteelUse => ("6.2.4", "изм. 1", "Назначение арматуры", "—"),
            SteelTemperature => (
                "6.2.5",
                "марка стали",
                "Статическое и квазистатическое действие",
                "°C",
            ),
            NominalMass => (
                "5.1.2",
                "1",
                "Номинальная масса периодического проката",
                "кг/м",
            ),
            ReferenceDensity => (
                "5.1.2",
                "1, прим. 4",
                "База номинальной массы проката",
                "кг/м³",
            ),
        };
        let document = match self {
            NominalMass | ReferenceDensity => GOST34028,
            _ => EDITION,
        };
        SourceRef {
            document,
            clause,
            reference,
            scope,
            unit,
        }
    }
}

/// Полное основание с ключом строки или указанием автора исходных чисел.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis<'a> {
    Standard { row: &'a str, source: SourceRef },
    User(&'a str),
}
