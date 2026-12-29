//! Отдельные проверки СП 16. Не являются проверкой сертификата или всей конструкции.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureGroup {
    One,
    Two,
    Three,
    Four,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImpactRequirement {
    TestNotRequired,
    NotPermitted,
    /// Знак «+». Нужны данные партии и условия из пояснения к В.1.
    ActualResults,
    /// Сноска 2 для С235.
    C235WithoutGuarantee,
    /// Сноска 3, 34 Дж/см² только для сооружений с указанными ограничениями.
    LimitedUse34,
    Minimum(u8),
}
impl Sp16 {
    pub fn check_temperature(self, celsius: f64) -> Result<(), Error> {
        if !celsius.is_finite() {
            return Err(Error::InvalidValue("температуры"));
        }
        if !(-60.0..=100.0).contains(&celsius) {
            return Err(Error::OutsideScope("температура эксплуатации по 1.1"));
        }
        Ok(())
    }
}
impl SteelBase {
    /// Требование В.1 для уже определённой группы конструкции. Не назначает
    /// группу по форме изделия. Температура района и испытания в °C.
    pub fn impact_requirement(
        &self,
        group: StructureGroup,
        climate_c: f64,
        test_c: i16,
    ) -> Result<ImpactRequirement, Error> {
        use ImpactRequirement::*;
        use StructureGroup::*;
        self.check_interpretation()?;
        Sp16::current().check_temperature(climate_c)?;
        let t = self
            .data()
            .thickness_mm
            .ok_or(Error::MissingCondition("толщину для В.1"))?;
        if t < 5. {
            return Ok(TestNotRequired);
        }
        let y = self.ryn_mpa();
        // Графы В.1 слева направо по диапазону Ryn и температуре испытаний.
        let (start, temps): (usize, &[i16]) = if y < 290. {
            (0, &[20, 0, -20])
        } else if y < 390. {
            (3, &[-20, -40])
        } else if y < 440. {
            (5, &[-40, -60])
        } else if y < 540. {
            (7, &[-40, -60])
        } else {
            (9, &[-60])
        };
        let j = start
            + temps
                .iter()
                .position(|&x| x == test_c)
                .ok_or(Error::NotTabulated {
                    property: "температура испытаний",
                    reference: "В.1",
                })?;
        let i = if climate_c >= -45. {
            if group == Four { 1 } else { 0 }
        } else if climate_c >= -55. {
            match group {
                One => 2,
                Two | Three => 3,
                Four => 4,
            }
        } else if group == Four {
            6
        } else {
            5
        };
        use ImpactCell::*;
        Ok(match IMPACT[i][j] {
            No => NotPermitted,
            Actual => ActualResults,
            Only235 if self.grade() == "С235" => C235WithoutGuarantee,
            Only235 => NotPermitted,
            Limited => LimitedUse34,
            Value(n) => Minimum(n),
            ByThickness => match self.product() {
                Product::Plate | Product::WeldedTube | Product::HotFinishedSeamlessTube => {
                    Minimum(if t > 40. { 66 } else { 34 })
                }
                Product::OtherRolledShape | Product::ParallelFlangeI => Minimum(34),
                _ => {
                    return Err(Error::OutsideScope(
                        "для данного вида не уточнена сноска 4 В.1",
                    ));
                }
            },
        })
    }

    pub fn impact_source(
        &self,
        group: StructureGroup,
        climate_c: f64,
        test_c: i16,
    ) -> Result<Source, Error> {
        self.impact_requirement(group, climate_c, test_c)?;
        Ok(Source::new(
            "5.2",
            "В.1",
            format!(
                "{group:?}, {climate_c} °C, Ryn {} МПа, испытание при {test_c} °C",
                self.ryn_mpa()
            ),
            "KCV",
            "Дж/см²",
            "Для выбранной группы конструкции",
            "Сноски 1–6. Учесть толщину, направление образцов, металл шва и границу сплавления. Знак + требует проверки данных партии по пояснению В.1",
        ))
    }
    /// Базовые предельные значения В.2, в процентах. Особые допуски
    /// из примечаний автоматически не применяются.
    pub fn composition_limits(&self) -> Result<CompositionLimits, Error> {
        self.check_interpretation()?;
        let y = self.ryn_mpa();
        let (row, c, p, s, ce, sum) = if y < 290. {
            ("Ryn < 290", 0.22, 0.040, 0.025, None, None)
        } else if y < 390. {
            ("290 ≤ Ryn < 390", 0.14, 0.025, 0.025, Some(0.46), None)
        } else if y < 540. {
            (
                "390 ≤ Ryn < 540",
                0.12,
                0.017,
                0.010,
                Some(0.47),
                Some(0.020),
            )
        } else if y < 590. {
            ("540 ≤ Ryn < 590", 0.13, 0.015, 0.010, Some(0.48), None)
        } else {
            ("Ryn ≥ 590", 0.15, 0.015, 0.004, Some(0.60), None)
        };
        Ok(CompositionLimits {
            carbon: c,
            phosphorus: p,
            sulfur: s,
            carbon_equivalent: ce,
            sulfur_plus_phosphorus: sum,
            source: Source::new(
                "5.2",
                "В.2",
                row,
                "C, P, S, Cэ, S + P",
                "%",
                "Базовые ограничения по Ryn",
                "См. примечания 1–4 В.2 о расчёте Cэ, повышении C для отдельных сталей и двутавров и гарантии свариваемости. Допуски готовой продукции по НД",
            ),
        })
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct CompositionLimits {
    pub carbon: f64,
    pub phosphorus: f64,
    pub sulfur: f64,
    pub carbon_equivalent: Option<f64>,
    pub sulfur_plus_phosphorus: Option<f64>,
    pub source: Source,
}
#[derive(Clone, Copy)]
enum ImpactCell {
    No,
    Actual,
    Only235,
    Limited,
    Value(u8),
    ByThickness,
}

// В.1. Строки по климату и группе, столбцы по Ryn и температуре испытаний.
#[rustfmt::skip]
const IMPACT:[[ImpactCell;10];7]={
    use ImpactCell::*;
    const M:ImpactCell=Value(34);
    [
        [No,M,Actual,M,Actual,M,Actual,ByThickness,Value(40),Value(66)],
        [Only235,Limited,Actual,Actual,Actual,Actual,Actual,Actual,Actual,No],
        [No,No,No,No,M,M,Actual,ByThickness,Actual,Value(66)],
        [No,M,M,M,Actual,M,Actual,ByThickness,Actual,Value(66)],
        [No,M,Actual,Limited,Actual,Actual,Actual,Actual,Actual,No],
        [No,No,No,No,M,No,M,No,ByThickness,Value(66)],
        [No,No,No,M,Actual,Actual,Actual,Actual,Actual,No],
    ]
};
