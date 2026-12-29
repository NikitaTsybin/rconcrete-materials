use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    UnknownClass(String),
    UnknownId(String),
    InvalidThickness,
    WrongProduct,
    Ambiguous(Vec<String>),
    ThicknessGap,
    DisputedInterval(String),
    NotPermitted(&'static str),
    WrongFamily(String),
    UnknownEdition(String),
    UnsupportedSchema(u16),
    DataVersionMismatch(String),
    SnapshotMismatch,
    MissingCondition(&'static str),
    OutsideScope(&'static str),
    NotTabulated {
        property: &'static str,
        reference: &'static str,
    },
    InvalidValue(&'static str),
    DuplicateFactor(String),
    DiagramNotSpecified(&'static str),
    InvalidDiagram(&'static str),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownId(id) => write!(f, "Неизвестный ключ материала {id}"),
            Self::InvalidThickness => {
                f.write_str("Толщина должна быть положительным конечным числом в мм")
            }
            Self::WrongProduct => {
                f.write_str("Для этой продукции нет соответствующего класса или условия")
            }
            Self::Ambiguous(ids) => write!(f, "Уточните продукцию или толщину. Кандидаты {ids:?}"),
            Self::ThicknessGap => f.write_str("Разрыв между нормативными диапазонами толщины"),
            Self::DisputedInterval(id) => {
                write!(f, "Требуется принять интерпретацию границ для {id}")
            }
            Self::NotPermitted(why) => write!(f, "Применение не допускается ({why})"),
            Self::WrongFamily(s) => write!(f, "Несовместимое нормативное семейство {s}"),
            Self::UnknownClass(s) => write!(f, "Неизвестный класс или ключ {s}"),
            Self::UnknownEdition(s) => write!(f, "Неизвестная редакция {s}"),
            Self::UnsupportedSchema(v) => write!(f, "Неизвестный формат снимка {v}"),
            Self::DataVersionMismatch(v) => write!(f, "Другая версия данных {v}"),
            Self::SnapshotMismatch => f.write_str("Снимок не соответствует указанному источнику"),
            Self::MissingCondition(s) => write!(f, "Требуется указать {s}"),
            Self::OutsideScope(s) => write!(f, "Вне области применения ({s})"),
            Self::NotTabulated {
                property,
                reference,
            } => write!(f, "Для {property} нет значения в {reference}"),
            Self::InvalidValue(s) => write!(f, "Недопустимое значение {s}"),
            Self::DuplicateFactor(s) => write!(f, "Повторный коэффициент {s}"),
            Self::DiagramNotSpecified(s) => write!(f, "Не определена диаграмма ({s})"),
            Self::InvalidDiagram(s) => write!(f, "Проверьте параметры диаграммы ({s})"),
        }
    }
}
impl std::error::Error for Error {}
