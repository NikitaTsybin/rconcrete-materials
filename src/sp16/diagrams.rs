//! Только безразмерные координаты. Масштаб, знак и ветвь не выбираются.
use super::*;
use crate::material::reason;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Path {
    Obd,
    Oacd,
    Oacde,
    Oacef,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plateau {
    Present,
    Absent,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub label: char,
    pub strain: f64,
    pub stress: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coordinates {
    pub group: u8,
    /// O, A, B, C, D, E, F в порядке букв, не ломаная.
    pub points: [Point; 7],
}
impl Coordinates {
    pub fn source(&self) -> Source {
        Source::new(
            "4.2.4",
            "рис. В.1, В.9",
            "O, A, B, C, D, E, F",
            match self.group {
                1 => "С245, С255, С255Б, С255Б-1",
                2 => "С345, С345К, С355, С355-1, С355П, С345Б, С345Б-1, С355Б, С355Б-1",
                3 => "С390, С390-1, С390Б, С390П",
                4 => "С440, С440Б",
                _ => "С550, С590",
            },
            "1",
            "ПС1, безразмерные координаты",
            "B и ордината D по рис. В.1. При отсутствии CD у стали от С390 применять OACEF",
        )
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Diagram {
    pub(super) base: SteelSnapshot,
    pub path: Path,
    pub plateau: Plateau,
    pub basis: String,
    pub points: Vec<Point>,
    pub source: Source,
}
impl Row {
    pub fn coordinates(&self) -> Result<Coordinates, Error> {
        let (group, a, d, e, se, f, sf) = match self.grade {
            "С245" | "С255" | "С255Б" | "С255Б-1" => (1, 0.8, 14., 141.6, 1.653, 251., 1.35),
            "С345" | "С345К" | "С355" | "С355-1" | "С355П" | "С345Б" | "С345Б-1" | "С355Б"
            | "С355Б-1" => (2, 0.8, 16., 88.3, 1.415, 153., 1.26),
            "С390" | "С390-1" | "С390Б" | "С390П" => (3, 0.9, 17., 67.1, 1.345, 115., 1.23),
            "С440" | "С440Б" => (4, 0.9, 17., 49.6, 1.33, 87.2, 1.2),
            "С550" | "С590" => (5, 0.9, 18., 26.2, 1.16, 51.1, 1.1),
            _ => return Err(Error::DiagramNotSpecified("класс не указан в В.9")),
        };
        let point = |label, strain, stress| Point {
            label,
            strain,
            stress,
        };
        Ok(Coordinates {
            group,
            points: [
                point('O', 0., 0.),
                point('A', a, a),
                point('B', 1., 1.),
                point('C', 1.7, 1.),
                point('D', d, 1.),
                point('E', e, se),
                point('F', f, sf),
            ],
        })
    }
}
impl SteelBase {
    pub fn coordinates(&self) -> Result<Coordinates, Error> {
        self.row()
            .ok_or(Error::DiagramNotSpecified("нет исходной строки СП 16"))?
            .coordinates()
    }
    /// Основание выбора по пп. 4.2.4, 4.2.7 указывает категорию поставки и класс элемента.
    pub fn diagram(&self, path: Path, plateau: Plateau, basis: &str) -> Result<Diagram, Error> {
        self.check_interpretation()?;
        let c = self.coordinates()?;
        reason(basis)?;
        match (plateau, path) {
            (Plateau::Unknown, _) => {
                return Err(Error::MissingCondition(
                    "наличие или отсутствие площадки текучести CD",
                ));
            }
            (Plateau::Absent, Path::Oacef) if c.group >= 3 => {}
            (Plateau::Absent, _) if c.group >= 3 => {
                return Err(Error::NotPermitted(
                    "при отсутствии CD применять OACEF по В.9",
                ));
            }
            (Plateau::Absent, _) => {
                return Err(Error::DiagramNotSpecified(
                    "нет правила для этой стали без CD",
                ));
            }
            (Plateau::Present, Path::Oacef) => {
                return Err(Error::NotPermitted("подтверждена площадка CD"));
            }
            (Plateau::Present, _) => {}
        }
        let [o, a, b, c1, d, e, f] = c.points;
        let points = match path {
            Path::Obd => vec![o, b, d],
            Path::Oacd => vec![o, a, c1, d],
            Path::Oacde => vec![o, a, c1, d, e],
            Path::Oacef => vec![o, a, c1, e, f],
        };
        Ok(Diagram {
            base: self.snapshot(),
            path,
            plateau,
            basis: basis.into(),
            points,
            source: c.source(),
        })
    }
}
