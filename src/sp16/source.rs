use super::*;
use crate::material::Origin;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Obtained {
    Table,
    Formula,
    Interpretation,
    User {
        basis: String,
        derived_from: Option<String>,
    },
}

/// Для пользовательских данных нормативная привязка относится к исходному
/// правилу или строке. Фактическое основание содержит obtained.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub document: &'static str,
    pub edition: &'static str,
    pub clause: &'static str,
    pub reference: &'static str,
    pub row: String,
    pub column: &'static str,
    pub unit: &'static str,
    pub scope: &'static str,
    pub notes: &'static str,
    pub obtained: Obtained,
}
impl Source {
    pub(super) fn new(
        clause: &'static str,
        reference: &'static str,
        row: impl Into<String>,
        column: &'static str,
        unit: &'static str,
        scope: &'static str,
        notes: &'static str,
    ) -> Self {
        Self {
            document: "СП 16.13330.2017",
            edition: EDITION,
            clause,
            reference,
            row: row.into(),
            column,
            unit,
            scope,
            notes,
            obtained: Obtained::Table,
        }
    }
    pub(super) fn row(row: &Row, key: Strength) -> Self {
        let (scope, note) = match row.table {
            Table::V3 => (
                "Лист, широкополосный универсальный, сортовой прокат и трубы",
                "Нормативные минимумы и готовые расчётные графы. Округление до 5 МПа по примечанию В.3",
            ),
            Table::V4 => (
                "Двутавры с параллельными гранями полок",
                "Толщина полки. Суффикс -1 обозначает вариант химического состава",
            ),
            Table::V5 => (
                "Фасонный прокат кроме двутавров с параллельными гранями полок",
                "Толщина полки. Округление до 5 МПа по примечанию В.5",
            ),
        };
        Self::new(
            "6.1",
            row.table.name(),
            row.id,
            key.name(),
            "МПа",
            scope,
            if row.disputed {
                "Разночтение границ публикаций. Для расчёта принять интерпретацию явно"
            } else {
                note
            },
        )
    }
    pub(super) fn with_origin(mut self, origin: &Origin) -> Self {
        if let Origin::User {
            basis,
            derived_from,
        } = origin
        {
            if derived_from.is_none() {
                self.document = "Пользовательские данные";
                self.edition = "";
                self.clause = "";
                self.reference = "пользовательский материал";
                self.scope = "Только для заданного материала";
                self.notes = "См. основание пользователя";
            }
            self.obtained = Obtained::User {
                basis: basis.clone(),
                derived_from: derived_from.clone(),
            };
        }
        self
    }
}
