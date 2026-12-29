use super::*;
use crate::{
    Error,
    material::{positive, reason},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Strength {
    Ryn,
    Run,
    Ry,
    Ru,
    Rs,
    Rp,
    Rlp,
    Rcd,
}
impl Strength {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ryn => "Ryn",
            Self::Run => "Run",
            Self::Ry => "Ry",
            Self::Ru => "Ru",
            Self::Rs => "Rs",
            Self::Rp => "Rp",
            Self::Rlp => "Rlp",
            Self::Rcd => "Rcd",
        }
    }
    fn formula(self) -> Result<(Self, f64, &'static str, &'static str), Error> {
        use Strength::*;
        Ok(match self {
            Ry => (
                Ryn,
                1.,
                "Ryn / γm",
                "Текучесть при растяжении, сжатии и изгибе",
            ),
            Ru => (
                Run,
                1.,
                "Run / γm",
                "Временное сопротивление при растяжении, сжатии и изгибе",
            ),
            Rs => (Ryn, 0.58, "0,58 Ryn / γm", "Сдвиг основного металла"),
            Rp => (
                Run,
                1.,
                "Run / γm",
                "Смятие пригнанной торцевой поверхности",
            ),
            Rlp => (
                Run,
                0.5,
                "0,5 Run / γm",
                "Местное смятие в цилиндрических шарнирах при плотном касании",
            ),
            Rcd => (
                Run,
                0.025,
                "0,025 Run / γm",
                "Свободное касание катков в конструкциях с ограниченной подвижностью",
            ),
            Ryn | Run => {
                return Err(Error::InvalidValue(
                    "для Ryn и Run используется справочный запрос",
                ));
            }
        })
    }
    pub fn formula_source(self) -> Result<Source, Error> {
        let (_, _, equation, scope) = self.formula()?;
        let mut src = Source::new(
            "6.1",
            "2",
            self.name(),
            equation,
            "МПа",
            scope,
            "γm по табл. 3. Без промежуточного округления",
        );
        src.obtained = Obtained::Formula;
        Ok(src)
    }
}

/// В.6, числитель и знаменатель. Колонка не устанавливает условия поставки.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContactColumn {
    Gamma1025,
    Gamma1050,
}
impl ContactColumn {
    pub const fn gamma_m(self) -> f64 {
        match self {
            Self::Gamma1025 => 1.025,
            Self::Gamma1050 => 1.05,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Contact {
    pub run_mpa: f64,
    pub column: ContactColumn,
    pub rp_mpa: f64,
    pub rlp_mpa: f64,
    pub rcd_mpa: f64,
}
impl Contact {
    pub fn get(&self, key: Strength) -> Result<f64, Error> {
        match key {
            Strength::Rp => Ok(self.rp_mpa),
            Strength::Rlp => Ok(self.rlp_mpa),
            Strength::Rcd => Ok(self.rcd_mpa),
            _ => Err(Error::NotTabulated {
                property: key.name(),
                reference: "В.6",
            }),
        }
    }
    pub fn source(&self, key: Strength) -> Result<Source, Error> {
        self.get(key)?;
        Ok(Source::new(
            "6.1",
            "В.6",
            format!("Run = {}", self.run_mpa),
            key.name(),
            "МПа",
            key.formula()?.3,
            match self.column {
                ContactColumn::Gamma1025 => "Числитель, γm = 1,025",
                ContactColumn::Gamma1050 => "Знаменатель, γm = 1,050",
            },
        ))
    }
}
/// Строки В.6. Три значения для числителя и три для знаменателя.
#[rustfmt::skip]
const CONTACT: &[(f64,[[f64;3];2])] = &[
    (360.,[[351.,176.,9.],[343.,171.,9.]]),
    (370.,[[361.,180.,9.],[352.,176.,9.]]),
    (380.,[[371.,185.,9.],[362.,181.,9.]]),
    (390.,[[380.,190.,10.],[371.,185.,10.]]),
    (400.,[[390.,195.,10.],[381.,190.,10.]]),
    (430.,[[420.,210.,10.],[409.,204.,10.]]),
    (440.,[[429.,215.,11.],[419.,209.,11.]]),
    (450.,[[439.,220.,11.],[428.,214.,11.]]),
    (460.,[[449.,224.,11.],[438.,219.,11.]]),
    (470.,[[459.,229.,11.],[448.,224.,11.]]),
    (480.,[[468.,234.,12.],[457.,228.,12.]]),
    (490.,[[478.,239.,12.],[467.,233.,12.]]),
    (510.,[[498.,249.,12.],[486.,243.,12.]]),
    (540.,[[527.,263.,13.],[514.,257.,13.]]),
    (570.,[[556.,278.,14.],[543.,271.,14.]]),
    (590.,[[576.,288.,14.],[562.,281.,14.]]),
];
impl Sp16 {
    pub fn contact(self, run_mpa: f64, column: ContactColumn) -> Result<Contact, Error> {
        positive(run_mpa, "Run")?;
        let (_, pairs) = CONTACT
            .iter()
            .find(|x| x.0 == run_mpa)
            .ok_or(Error::NotTabulated {
                property: "Run",
                reference: "В.6",
            })?;
        let [rp_mpa, rlp_mpa, rcd_mpa] = pairs[usize::from(column == ContactColumn::Gamma1050)];
        Ok(Contact {
            run_mpa,
            column,
            rp_mpa,
            rlp_mpa,
            rcd_mpa,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// Готовое значение в строке или в пользовательской записи.
    Published,
    Formula(Control),
    ContactTable(Control),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Rounding {
    None,
    NearestFive { basis: String },
}
#[derive(Clone, Debug, PartialEq)]
pub struct Calculation {
    pub strength: Strength,
    pub method: Method,
    pub corrections: Vec<Correction>,
    pub rounding: Rounding,
}
impl Calculation {
    pub fn new(strength: Strength, method: Method) -> Self {
        Self {
            strength,
            method,
            corrections: Vec::new(),
            rounding: Rounding::None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResultData {
    pub input: Strength,
    pub input_mpa: f64,
    pub gamma_m: MaterialFactor,
    /// Значение до пользовательских поправок.
    pub base_mpa: f64,
    /// После поправок и до округления.
    pub unrounded_mpa: f64,
    pub value_mpa: f64,
}

/// Результат не предоставляет повторного применения условий.
#[derive(Clone, Debug, PartialEq)]
pub struct Design(pub(super) DesignSnapshot);
impl Design {
    pub fn data(&self) -> &ResultData {
        &self.0.values
    }
    pub fn value_mpa(&self) -> f64 {
        self.data().value_mpa
    }
    pub fn conditions(&self) -> &Calculation {
        &self.0.conditions
    }
    pub fn application_factors(&self) -> &'static [&'static str] {
        &APPLICATION_FACTORS
    }
    /// Происхождение базового результата. Пользовательские шаги доступны в conditions().
    pub fn source(&self) -> Source {
        let req = self.conditions();
        let base = SteelBase(self.0.base.clone());
        match req.method {
            Method::Published => base.source(req.strength),
            Method::Formula(_) => req.strength.formula_source(),
            Method::ContactTable(control) => base
                .contact_table(control)
                .and_then(|row| row.source(req.strength)),
        }
        .expect("проверенный результат СП 16")
    }
    pub fn factor_source(&self) -> Result<Source, Error> {
        match self.conditions().method {
            Method::Published => Ok(self.input_source()),
            Method::Formula(c) | Method::ContactTable(c) => {
                SteelBase(self.0.base.clone()).gamma_source(c)
            }
        }
    }
    pub fn input_source(&self) -> Source {
        SteelBase(self.0.base.clone())
            .source(self.data().input)
            .expect("проверенные исходные данные")
    }
    /// Отдельный шаг. Число без округления остаётся доступным в data().
    pub fn round_to_five(mut self, basis: &str) -> Result<Self, Error> {
        if self.0.conditions.rounding != Rounding::None {
            return Err(Error::InvalidValue("повторного округления"));
        }
        self.0.conditions.rounding = Rounding::NearestFive {
            basis: basis.to_owned(),
        };
        self.0.values.value_mpa = rounded(self.data().unrounded_mpa, self.conditions())?;
        Ok(self)
    }
}
fn rounded(x: f64, req: &Calculation) -> Result<f64, Error> {
    match &req.rounding {
        Rounding::None => Ok(x),
        Rounding::NearestFive { basis } => {
            reason(basis)?;
            if !matches!(req.method, Method::Formula(_))
                || !matches!(req.strength, Strength::Ry | Strength::Ru)
            {
                return Err(Error::OutsideScope(
                    "округление до 5 МПа только для формульных Ry и Ru",
                ));
            }
            positive((x / 5.).round() * 5., "округлённого сопротивления")
        }
    }
}
impl SteelBase {
    fn contact_table(&self, control: Control) -> Result<Contact, Error> {
        let column = match self.gamma_m(control)? {
            1.025 => ContactColumn::Gamma1025,
            1.05 => ContactColumn::Gamma1050,
            _ => {
                return Err(Error::NotTabulated {
                    property: "γm",
                    reference: "В.6",
                });
            }
        };
        Sp16::current().contact(self.run_mpa(), column)
    }
    pub fn published(&self, key: Strength) -> Result<Design, Error> {
        self.calculate(Calculation::new(key, Method::Published))
    }
    pub fn formula(&self, key: Strength, control: Control) -> Result<Design, Error> {
        self.calculate(Calculation::new(key, Method::Formula(control)))
    }
    pub fn calculate(&self, req: Calculation) -> Result<Design, Error> {
        self.check_interpretation()?;
        use Strength::*;
        let key = req.strength;
        let (input, input_mpa, gamma_m, raw) = match req.method {
            Method::Published => {
                if !matches!(key, Ry | Ru) {
                    return Err(Error::NotTabulated {
                        property: key.name(),
                        reference: "готовые Ry, Ru",
                    });
                }
                let value = self.reference_mpa(key)?;
                let factor = match self.data().strength_origins.get(key)? {
                    StrengthOrigin::Table if self.product() == Product::HotFinishedSeamlessTube => {
                        return Err(Error::OutsideScope(
                            "для горячедеформированных труб выбрать формульный расчёт по табл. 3",
                        ));
                    }
                    StrengthOrigin::Table => MaterialFactor::IncludedInTable(None),
                    StrengthOrigin::Declared { .. } => MaterialFactor::UserDeclared,
                    StrengthOrigin::Missing => return Err(Error::SnapshotMismatch),
                };
                (key, value, factor, value)
            }
            Method::Formula(control) => {
                let (input, k, _, _) = key.formula()?;
                let x = self.reference_mpa(input)?;
                let gamma = self.gamma_m(control)?;
                (input, x, MaterialFactor::Applied(gamma), k * x / gamma)
            }
            Method::ContactTable(control) => {
                let row = self.contact_table(control)?;
                (
                    Run,
                    row.run_mpa,
                    MaterialFactor::IncludedInTable(Some(row.column.gamma_m())),
                    row.get(key)?,
                )
            }
        };
        let base_mpa = positive(raw, "результата расчёта")?;
        let unrounded_mpa = corrected(base_mpa, &req.corrections)?;
        let value_mpa = rounded(unrounded_mpa, &req)?;
        let values = ResultData {
            input,
            input_mpa,
            gamma_m,
            base_mpa,
            unrounded_mpa,
            value_mpa,
        };
        Ok(Design(DesignSnapshot {
            base: self.snapshot(),
            conditions: req,
            values,
        }))
    }
}
