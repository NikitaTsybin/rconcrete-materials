use super::{ConcreteConditions, ConcreteFactors, Corrections, Exposure, Sp63};
use crate::{
    Error,
    material::{BaseSnapshot, Density, Origin, ResolvedSnapshot, positive},
};

// СП 63, табл. 6.1, 6.7, 6.8 и 6.11. Все величины в МПа.
// Класс, B, Rb, Rbt, Rbn, Rbtn, Eb. Примечание 5 к 6.8 уже учтено.
pub(super) type Row = (&'static str, f64, f64, f64, f64, f64, f64);
#[rustfmt::skip]
pub(super) const HEAVY:&[Row]=&[
 ("B3.5",3.5,2.1,0.26,2.7,0.39,9500.),
 ("B5",5.,2.8,0.37,3.5,0.55,13000.),
 ("B7.5",7.5,4.5,0.48,5.5,0.70,16000.),
 ("B10",10.,6.,0.56,7.5,0.85,19000.),
 ("B12.5",12.5,7.5,0.66,9.5,1.00,21500.),
 ("B15",15.,8.5,0.75,11.,1.10,24000.),
 ("B20",20.,11.5,0.90,15.,1.35,27500.),
 ("B25",25.,14.5,1.05,18.5,1.55,30000.),
 ("B30",30.,17.,1.15,22.,1.75,32500.),
 ("B35",35.,19.5,1.30,25.5,1.95,34500.),
 ("B40",40.,22.,1.40,29.,2.10,36000.),
 ("B45",45.,25.,1.50,32.,2.25,37000.),
 ("B50",50.,27.5,1.60,36.,2.45,38000.),
 ("B55",55.,30.,1.70,39.5,2.60,39000.),
 ("B60",60.,33.,1.80,43.,2.75,39500.),
 ("B70",70.,37.,1.90,50.,3.,41000.),
 ("B80",80.,41.,2.10,57.,3.30,42000.),
 ("B90",90.,44.,2.15,64.,3.60,42500.),
 ("B100",100.,47.5,2.20,71.,3.80,43000.),
];

/// Независимая строка по осевому растяжению, табл. 6.2, 6.9 и формула (6.2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bt(&'static str, f64, Option<f64>);
pub(super) const TENSION: &[Bt] = &[
    Bt("sp63/concrete/tension/Bt0.8", 0.8, Some(0.62)),
    Bt("sp63/concrete/tension/Bt1.2", 1.2, Some(0.93)),
    Bt("sp63/concrete/tension/Bt1.6", 1.6, Some(1.25)),
    Bt("sp63/concrete/tension/Bt2.0", 2., Some(1.55)),
    Bt("sp63/concrete/tension/Bt2.4", 2.4, Some(1.85)),
    Bt("sp63/concrete/tension/Bt2.8", 2.8, Some(2.15)),
    Bt("sp63/concrete/tension/Bt3.2", 3.2, Some(2.45)),
    Bt("sp63/concrete/tension/Bt3.6", 3.6, None),
    Bt("sp63/concrete/tension/Bt4.0", 4., None),
    Bt("sp63/concrete/tension/Bt4.4", 4.4, None),
    Bt("sp63/concrete/tension/Bt4.8", 4.8, None),
];
impl Bt {
    pub fn class(self) -> &'static str {
        self.0.trim_start_matches("sp63/concrete/tension/")
    }
    pub fn id(self) -> &'static str {
        self.0
    }
    pub fn rbtn_mpa(self) -> f64 {
        self.1
    }
    pub fn rbt_ser_mpa(self) -> f64 {
        self.1
    }
    pub fn tabulated_rbt_mpa(self) -> Result<f64, Error> {
        self.2.ok_or(Error::NotTabulated {
            property: "Rbt по Bt",
            reference: "6.9",
        })
    }
    /// Только для строк вне табл. 6.9 используется (6.2) без округления.
    pub fn rbt_uls_mpa(self) -> f64 {
        self.2.unwrap_or(self.1 / 1.3)
    }
    pub fn rbt_source(self) -> crate::source::SourceRef {
        use crate::source::Property;
        if self.2.is_some() {
            Property::BtStrength.source()
        } else {
            Property::BtFormula.source()
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConcreteData {
    /// Заявленный класс для проверки применимости, ползучести и деформаций.
    pub class_mpa: f64,
    pub bt_mpa: Option<f64>,
    pub eb_mpa: f64,
    pub poisson_ratio: f64,
    pub rbn_mpa: f64,
    pub rbtn_mpa: f64,
    pub rb_ser_mpa: f64,
    pub rbt_ser_mpa: f64,
    pub rb_uls_mpa: f64,
    pub rbt_uls_mpa: f64,
    pub density: Option<Density>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct ConcreteBase(BaseSnapshot<ConcreteData>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConcreteKind {
    Heavy,
}

impl ConcreteBase {
    pub(super) fn from_row(&(name, b, rb, rt, rn, rtn, e): &Row) -> Self {
        Self(BaseSnapshot::catalog(
            format!("sp63/concrete/heavy/{name}"),
            ConcreteData {
                class_mpa: b,
                bt_mpa: None,
                eb_mpa: e,
                poisson_ratio: 0.2,
                rbn_mpa: rn,
                rbtn_mpa: rtn,
                rb_ser_mpa: rn,
                rbt_ser_mpa: rtn,
                rb_uls_mpa: rb,
                rbt_uls_mpa: rt,
                density: None,
            },
        ))
    }
    pub fn with_bt(&self, bt: Bt) -> Result<Self, Error> {
        if self.origin() != &Origin::Catalog {
            return Err(Error::OutsideScope(
                "выберите Bt до создания пользовательской копии",
            ));
        }
        let mut base = self.clone();
        base.0.id = format!("sp63/concrete/heavy/{}+{}", self.class(), bt.class());
        let data = &mut base.0.values;
        data.bt_mpa = Some(bt.rbtn_mpa());
        data.rbtn_mpa = bt.rbtn_mpa();
        data.rbt_ser_mpa = bt.rbt_ser_mpa();
        data.rbt_uls_mpa = bt.rbt_uls_mpa();
        Ok(base)
    }
    pub fn id(&self) -> &str {
        &self.0.id
    }
    pub fn kind(&self) -> ConcreteKind {
        ConcreteKind::Heavy
    }
    pub fn class(&self) -> &'static str {
        HEAVY
            .iter()
            .find(|r| r.1 == self.data().class_mpa)
            .expect("проверенный класс")
            .0
    }
    pub fn origin(&self) -> &Origin {
        &self.0.origin
    }
    pub fn data(&self) -> &ConcreteData {
        &self.0.values
    }
    pub fn snapshot(&self) -> BaseSnapshot<ConcreteData> {
        self.0.clone()
    }
    pub fn custom(id: &str, basis: &str, values: ConcreteData) -> Result<Self, Error> {
        Self::restore(BaseSnapshot::user(id, basis, None, values))
    }
    pub fn custom_copy(&self, id: &str, basis: &str) -> BaseSnapshot<ConcreteData> {
        BaseSnapshot::user(id, basis, Some(self.id().into()), self.data().clone())
    }
    pub fn restore(s: BaseSnapshot<ConcreteData>) -> Result<Self, Error> {
        s.validate_header()?;
        if s.origin == Origin::Catalog {
            if !matches!(Sp63::amendments_1_2().by_id(&s.id)?,super::Material::Concrete(ref b) if b.data() == &s.values)
            {
                return Err(Error::SnapshotMismatch);
            }
        } else {
            let d = &s.values;
            if !HEAVY.iter().any(|r| r.1 == d.class_mpa)
                || d.bt_mpa.is_some_and(|v| !TENSION.iter().any(|r| r.1 == v))
            {
                return Err(Error::InvalidValue("класса B или Bt"));
            }
            for v in [
                d.eb_mpa,
                d.rbn_mpa,
                d.rbtn_mpa,
                d.rb_ser_mpa,
                d.rbt_ser_mpa,
                d.rb_uls_mpa,
                d.rbt_uls_mpa,
            ] {
                positive(v, "модуля или сопротивления бетона")?;
            }
            if !(d.poisson_ratio > -1. && d.poisson_ratio < 0.5) {
                return Err(Error::InvalidValue("коэффициента Пуассона"));
            }
            if let Some(density) = &d.density {
                density.check()?;
                if !(2200.0..=2500.0).contains(&density.kg_m3) {
                    return Err(Error::OutsideScope("тяжёлый бетон, 6.1.1"));
                }
            }
        }
        Ok(Self(s))
    }
    /// Основание Rbt именно для этой записи, включая независимо заданный Bt.
    pub fn rbt_source(&self) -> crate::source::Basis<'_> {
        use crate::source::{Basis, Property};
        match self.origin() {
            Origin::User { basis, .. } => Basis::User(basis),
            Origin::Catalog => {
                let source = match self.data().bt_mpa {
                    None => Property::ConcreteStrength.source(),
                    Some(bt) => TENSION
                        .iter()
                        .find(|r| r.rbtn_mpa() == bt)
                        .expect("проверенный Bt")
                        .rbt_source(),
                };
                Basis::Standard {
                    row: self.id(),
                    source,
                }
            }
        }
    }
    pub fn rbn_mpa(&self) -> f64 {
        self.data().rbn_mpa
    }
    pub fn rbtn_mpa(&self) -> f64 {
        self.data().rbtn_mpa
    }
    pub fn rb_uls_mpa(&self) -> f64 {
        self.data().rb_uls_mpa
    }
    pub fn rbt_uls_mpa(&self) -> f64 {
        self.data().rbt_uls_mpa
    }
    pub fn eb_mpa(&self) -> f64 {
        self.data().eb_mpa
    }
    pub fn shear_modulus_mpa(&self) -> f64 {
        0.4 * self.eb_mpa()
    }
    pub fn poisson_ratio(&self) -> f64 {
        self.data().poisson_ratio
    }
    pub fn density_range_kg_m3(&self) -> std::ops::RangeInclusive<f64> {
        2200.0..=2500.0
    }
    pub fn expansion_per_c(&self, temperature_c: f64) -> Result<f64, Error> {
        if !temperature_c.is_finite() {
            return Err(Error::InvalidValue("температуры"));
        }
        if !(-40.0..=50.0).contains(&temperature_c) {
            return Err(Error::OutsideScope("6.1.18"));
        }
        Ok(1e-5)
    }
    pub fn uls(&self, conditions: ConcreteConditions) -> Result<ConcreteUls, Error> {
        let factors = conditions.factors()?;
        let values = ConcreteUlsValues {
            rb_mpa: positive(self.rb_uls_mpa() * factors.compression, "Rb")?,
            rbt_mpa: positive(self.rbt_uls_mpa() * factors.tension, "Rbt")?,
            factors,
        };
        Ok(ConcreteUls(ResolvedSnapshot {
            base: self.snapshot(),
            conditions,
            values,
        }))
    }
    /// ПС2 для сред, в которых допустимы базовые деформации по 6.1.27.
    /// Условия среды не входят в снимок сопротивлений ПС2.
    pub fn sls_for(&self, exposure: &Exposure) -> Result<ConcreteSls, Error> {
        exposure.check_deformations()?;
        Ok(self.sls())
    }

    /// Базовая ПС2 без проверки среды. Для диаграмм при известной
    /// экспозиции используйте sls_for.
    pub fn sls(&self) -> ConcreteSls {
        ConcreteSls(ResolvedSnapshot {
            base: self.snapshot(),
            conditions: (),
            values: ConcreteSlsValues {
                rb_ser_mpa: self.data().rb_ser_mpa,
                rbt_ser_mpa: self.data().rbt_ser_mpa,
            },
        })
    }
}

/// Проверка минимума B для железобетона по 6.1.6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prestress {
    None,
    A600,
    A800,
    A1000,
    WireOrStrand,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConcreteUse {
    pub prestress: Prestress,
    pub post_tensioned: bool,
    pub repeated: bool,
}
impl ConcreteUse {
    pub fn minimum_class_mpa(self) -> Result<f64, Error> {
        let mut b: f64 = match self.prestress {
            Prestress::None if self.post_tensioned => {
                return Err(Error::InvalidValue(
                    "натяжения без предварительного напряжения",
                ));
            }
            Prestress::None => 15.,
            Prestress::A600 => 20.,
            Prestress::A800 => 25.,
            Prestress::A1000 => 30.,
            Prestress::WireOrStrand => 35.,
        };
        if self.post_tensioned {
            b = b.max(30.)
        }
        Ok(if self.repeated { b + 5. } else { b })
    }
}
impl ConcreteBase {
    pub fn check_use(&self, usage: ConcreteUse) -> Result<(), Error> {
        if self.data().class_mpa < usage.minimum_class_mpa()? {
            return Err(Error::OutsideScope("минимальный B по 6.1.6"));
        }
        Ok(())
    }
    pub fn minimum_transfer_mpa(&self, usage: ConcreteUse) -> Result<f64, Error> {
        self.check_use(usage)?;
        if usage.prestress == Prestress::None {
            return Err(Error::OutsideScope("нет обжатия"));
        }
        Ok((self.data().class_mpa * if usage.post_tensioned { 0.7 } else { 0.5 }).max(15.))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConcreteUlsValues {
    pub rb_mpa: f64,
    pub rbt_mpa: f64,
    pub factors: ConcreteFactors,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConcreteSlsValues {
    pub rb_ser_mpa: f64,
    pub rbt_ser_mpa: f64,
}
pub type ConcreteUlsSnapshot =
    ResolvedSnapshot<ConcreteData, ConcreteConditions, ConcreteUlsValues>;
pub type ConcreteSlsSnapshot = ResolvedSnapshot<ConcreteData, (), ConcreteSlsValues>;
#[derive(Clone, Debug, PartialEq)]
pub struct ConcreteUls(pub(super) ConcreteUlsSnapshot);
#[derive(Clone, Debug, PartialEq)]
pub struct ConcreteSls(pub(super) ConcreteSlsSnapshot);
impl ConcreteUls {
    pub fn rb_mpa(&self) -> f64 {
        self.0.values.rb_mpa
    }
    pub fn rbt_mpa(&self) -> f64 {
        self.0.values.rbt_mpa
    }
    pub fn factors(&self) -> ConcreteFactors {
        self.0.values.factors
    }
    pub fn is_custom(&self) -> bool {
        self.0.base.origin != Origin::Catalog
            || self.0.conditions.corrections != Corrections::None
            || matches!(self.0.conditions.exposure, Exposure::Special { .. })
    }
    pub fn snapshot(&self) -> ConcreteUlsSnapshot {
        self.0.clone()
    }
}
impl ConcreteSls {
    pub fn rb_ser_mpa(&self) -> f64 {
        self.0.values.rb_ser_mpa
    }
    pub fn rbt_ser_mpa(&self) -> f64 {
        self.0.values.rbt_ser_mpa
    }
    pub fn snapshot(&self) -> ConcreteSlsSnapshot {
        self.0.clone()
    }
}
