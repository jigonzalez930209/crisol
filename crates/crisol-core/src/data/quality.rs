//! Dataset diffing and validation rules.

use super::column::{CellValue, ColumnType};
use super::dataset::Dataset;

/// The differences between two datasets.
///
/// # Example
///
/// ```
/// use crisol_core::data::DatasetDiff;
///
/// assert!(DatasetDiff::default().is_empty());
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct DatasetDiff {
    /// Columns only in the right dataset.
    pub added_columns: Vec<String>,
    /// Columns only in the left dataset.
    pub removed_columns: Vec<String>,
    /// Columns present in both but with a different type.
    pub changed_types: Vec<String>,
    /// Row count of the left dataset.
    pub left_rows: usize,
    /// Row count of the right dataset.
    pub right_rows: usize,
    /// Cells that differ, as `(row, column)` pairs, capped at the smaller row count.
    pub changed_cells: Vec<(usize, usize)>,
}

impl DatasetDiff {
    /// Whether the datasets have the same schema, row count, and cells.
    pub fn is_empty(&self) -> bool {
        self.added_columns.is_empty()
            && self.removed_columns.is_empty()
            && self.changed_types.is_empty()
            && self.left_rows == self.right_rows
            && self.changed_cells.is_empty()
    }
}

/// Compare two datasets by schema and cell values.
///
/// # Example
///
/// ```
/// use crisol_core::data::{Dataset, diff};
///
/// let difference = diff(&Dataset::new(), &Dataset::new());
/// assert!(difference.is_empty());
/// ```
pub fn diff(left: &Dataset, right: &Dataset) -> DatasetDiff {
    let mut difference = DatasetDiff {
        left_rows: left.row_count(),
        right_rows: right.row_count(),
        ..DatasetDiff::default()
    };
    for column in right.columns() {
        if left.column_named(&column.name).is_none() {
            difference.added_columns.push(column.name.clone());
        }
    }
    for column in left.columns() {
        match right.column_named(&column.name) {
            None => difference.removed_columns.push(column.name.clone()),
            Some(other) if other.kind() != column.kind() => difference.changed_types.push(column.name.clone()),
            Some(_) => {}
        }
    }
    for row in 0..left.row_count().min(right.row_count()) {
        for column in 0..left.width().min(right.width()) {
            if left.cell(row, column) != right.cell(row, column) {
                difference.changed_cells.push((row, column));
            }
        }
    }
    difference
}

/// A rule checked by [`validate`].
///
/// # Example
///
/// ```
/// use crisol_core::data::{ColumnType, ValidationRule};
///
/// let rule = ValidationRule::Column { name: "v".to_owned(), kind: ColumnType::Float };
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum ValidationRule {
    /// The column must exist with this type.
    Column {
        /// Column name.
        name: String,
        /// Expected type.
        kind: ColumnType,
    },
    /// Numeric values must stay inside `[min, max]`.
    Range {
        /// Column name.
        name: String,
        /// Lower bound.
        min: f64,
        /// Upper bound.
        max: f64,
    },
    /// The column must not contain a null.
    NotNull {
        /// Column name.
        name: String,
    },
    /// The column must carry this unit.
    Unit {
        /// Column name.
        name: String,
        /// Expected unit.
        unit: String,
    },
}

/// One failed validation.
///
/// # Example
///
/// ```
/// use crisol_core::data::ValidationIssue;
///
/// let issue = ValidationIssue::MissingColumn("v".to_owned());
/// ```
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub enum ValidationIssue {
    /// The column is missing.
    MissingColumn(String),
    /// The column has another type.
    TypeMismatch {
        /// Column name.
        name: String,
        /// Expected type.
        expected: ColumnType,
        /// Actual type.
        actual: ColumnType,
    },
    /// A numeric value is outside the rule.
    OutOfRange {
        /// Column name.
        name: String,
        /// Row index.
        row: usize,
        /// The value.
        value: f64,
    },
    /// A null was found in a non-null column.
    Null {
        /// Column name.
        name: String,
        /// Row index.
        row: usize,
    },
    /// The unit does not match.
    UnitMismatch {
        /// Column name.
        name: String,
        /// Expected unit.
        expected: String,
        /// Actual unit.
        actual: Option<String>,
    },
}

/// Check `rules` against `data`.
///
/// # Example
///
/// ```
/// use crisol_core::data::{Dataset, ValidationRule, validate};
///
/// assert!(validate(&Dataset::new(), &[ValidationRule::NotNull { name: "v".to_owned() }]).len() == 1);
/// ```
pub fn validate(data: &Dataset, rules: &[ValidationRule]) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    for rule in rules {
        match rule {
            ValidationRule::Column { name, kind } => match data.column_named(name) {
                None => issues.push(ValidationIssue::MissingColumn(name.clone())),
                Some(column) if column.kind() != *kind => issues.push(ValidationIssue::TypeMismatch {
                    name: name.clone(),
                    expected: *kind,
                    actual: column.kind(),
                }),
                Some(_) => {}
            },
            ValidationRule::Range { name, min, max } => {
                let Some(column) = data.column_named(name) else {
                    issues.push(ValidationIssue::MissingColumn(name.clone()));
                    continue;
                };
                for row in 0..data.row_count() {
                    let value = match column.cell(row) {
                        CellValue::Float(value) => Some(value),
                        CellValue::Int(value) => Some(value as f64),
                        _ => None,
                    };
                    if let Some(value) = value
                        && !(*min..=*max).contains(&value)
                    {
                        issues.push(ValidationIssue::OutOfRange {
                            name: name.clone(),
                            row,
                            value,
                        });
                    }
                }
            }
            ValidationRule::NotNull { name } => {
                let Some(column) = data.column_named(name) else {
                    issues.push(ValidationIssue::MissingColumn(name.clone()));
                    continue;
                };
                for row in 0..data.row_count() {
                    if matches!(column.cell(row), CellValue::Null) {
                        issues.push(ValidationIssue::Null {
                            name: name.clone(),
                            row,
                        });
                    }
                }
            }
            ValidationRule::Unit { name, unit } => match data.column_named(name) {
                None => issues.push(ValidationIssue::MissingColumn(name.clone())),
                Some(column) if column.unit.as_deref() != Some(unit.as_str()) => {
                    issues.push(ValidationIssue::UnitMismatch {
                        name: name.clone(),
                        expected: unit.clone(),
                        actual: column.unit.clone(),
                    });
                }
                Some(_) => {}
            },
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Column;

    fn data() -> Dataset {
        Dataset::from_columns([
            Column::floats("v", vec![1.0, 5.0]).with_unit("V"),
            Column::ints("n", vec![1, 2]),
        ])
    }

    #[test]
    fn schema_additions_removals_and_type_changes_are_reported() {
        let left = Dataset::from_columns([Column::ints("a", vec![1]), Column::text("b", ["x"])]);
        let right = Dataset::from_columns([Column::floats("a", vec![1.0]), Column::ints("c", vec![2])]);
        let difference = diff(&left, &right);
        assert_eq!(difference.added_columns, ["c"]);
        assert_eq!(difference.removed_columns, ["b"]);
        assert_eq!(difference.changed_types, ["a"]);
        assert!(!difference.is_empty());
    }

    #[test]
    fn a_modified_cell_is_reported() {
        let changed = Dataset::from_columns([
            Column::floats("v", vec![1.0, 5.0]).with_unit("V"),
            Column::ints("n", vec![1, 3]),
        ]);
        let difference = diff(&data(), &changed);
        assert_eq!(difference.changed_cells, [(1, 1)]);
        assert!(!difference.is_empty());
    }

    #[test]
    fn rules_report_range_type_unit_and_null() {
        let mut bad = data();
        bad.push_column(Column::floats("v2", vec![f64::NAN]).with_validity([false]));
        let issues = validate(
            &bad,
            &[
                ValidationRule::Column {
                    name: "v".to_owned(),
                    kind: ColumnType::Float,
                },
                ValidationRule::Range {
                    name: "v".to_owned(),
                    min: 0.0,
                    max: 2.0,
                },
                ValidationRule::Unit {
                    name: "v".to_owned(),
                    unit: "mV".to_owned(),
                },
                ValidationRule::NotNull { name: "v2".to_owned() },
                ValidationRule::Column {
                    name: "missing".to_owned(),
                    kind: ColumnType::Text,
                },
            ],
        );
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, ValidationIssue::OutOfRange { row: 1, .. }))
        );
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, ValidationIssue::UnitMismatch { .. }))
        );
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, ValidationIssue::Null { row: 0, .. }))
        );
        assert!(
            issues
                .iter()
                .any(|issue| matches!(issue, ValidationIssue::MissingColumn(_)))
        );
    }
}
