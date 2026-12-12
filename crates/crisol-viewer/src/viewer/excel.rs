//! Excel and OpenDocument workbooks through `calamine`, one sheet per tab.

use std::io::Cursor;

use calamine::{Data, Range, Reader, open_workbook_auto_from_rs};

use super::ViewerError;
use super::table::{Cell, Sheet, Table, Workbook};

/// Read every sheet of a workbook from bytes.
const MAX_WORKBOOK_BYTES: usize = 64 * 1024 * 1024;
const MAX_VIEWER_CELLS: usize = 5_000_000;
const MAX_UNCOMPRESSED: u64 = 256 * 1024 * 1024;
const MAX_RATIO: u64 = 1_000;

fn check_zip_limits(bytes: &[u8]) -> Result<(), ViewerError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| ViewerError::Spreadsheet(format!("invalid workbook archive: {error}")))?;
    if archive.len() > 10_000 {
        return Err(ViewerError::Spreadsheet(
            "the workbook has too many ZIP members".to_owned(),
        ));
    }
    let mut total = 0u64;
    for index in 0..archive.len() {
        let member = archive
            .by_index(index)
            .map_err(|error| ViewerError::Spreadsheet(error.to_string()))?;
        let size = member.size();
        let compressed = member.compressed_size().max(1);
        if size > MAX_UNCOMPRESSED || size / compressed > MAX_RATIO {
            return Err(ViewerError::Spreadsheet(
                "a ZIP member expands past the workbook limit".to_owned(),
            ));
        }
        total = total.saturating_add(size);
        if total > MAX_UNCOMPRESSED {
            return Err(ViewerError::Spreadsheet(
                "the workbook expands past the limit".to_owned(),
            ));
        }
    }
    Ok(())
}

pub(super) fn workbook(bytes: &[u8]) -> Result<Workbook, ViewerError> {
    if bytes.len() > MAX_WORKBOOK_BYTES {
        return Err(ViewerError::Spreadsheet("the workbook is too large".to_owned()));
    }
    check_zip_limits(bytes)?;
    let cursor = Cursor::new(bytes.to_vec());
    let mut workbook =
        open_workbook_auto_from_rs(cursor).map_err(|error| ViewerError::Spreadsheet(error.to_string()))?;
    let names = workbook.sheet_names();
    let mut sheets = Vec::with_capacity(names.len());
    let mut total_cells = 0usize;
    for name in names {
        let range = workbook
            .worksheet_range(&name)
            .map_err(|error| ViewerError::Spreadsheet(error.to_string()))?;
        // The used range starts at the first filled cell; pad up to it so that B3 is
        // still shown as B3.
        let (top, left) = origin(&range);
        let (height, width) = (range.height() + top, range.width() + left);
        total_cells = total_cells.saturating_add(height.saturating_mul(width));
        if total_cells > MAX_VIEWER_CELLS {
            return Err(ViewerError::Spreadsheet(format!(
                "the workbook has more than {MAX_VIEWER_CELLS} cells"
            )));
        }
        let rows = place(&range, width);
        sheets.push(Sheet::new(name, Table::new(rows)));
    }
    if sheets.is_empty() {
        return Err(ViewerError::Empty);
    }
    Ok(Workbook::new(sheets))
}

fn origin(range: &Range<Data>) -> (usize, usize) {
    range
        .start()
        .map_or((0, 0), |(row, column)| (row as usize, column as usize))
}

/// The used range laid out from A1.
fn place(range: &Range<Data>, width: usize) -> Vec<Vec<Cell>> {
    let (top, left) = origin(range);
    let used = range.rows().map(|row| {
        let mut cells = vec![Cell::empty(); left];
        cells.extend(row.iter().map(cell));
        cells.resize(width, Cell::empty());
        cells
    });
    std::iter::repeat_with(|| vec![Cell::empty(); width])
        .take(top)
        .chain(used)
        .collect()
}

fn cell(value: &Data) -> Cell {
    match value {
        Data::Int(number) => Cell::number(number.to_string()),
        Data::Float(number) => Cell::number(number.to_string()),
        Data::String(text) => Cell::text(text.clone()),
        Data::Bool(value) => Cell::boolean(*value),
        Data::DateTime(value) => Cell::date(value.to_string()),
        Data::DateTimeIso(value) => Cell::date(value.clone()),
        Data::DurationIso(value) => Cell::text(value.clone()),
        Data::Error(error) => Cell::error(error.to_string()),
        Data::Empty => Cell::empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_keep_their_position_when_the_sheet_starts_late() {
        let mut range = Range::new((2, 1), (2, 1));
        range.set_value((2, 1), Data::String("B3".to_owned()));
        let rows = place(&range, 2);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows.get(2).and_then(|row| row.get(1)), Some(&Cell::text("B3")));
        assert_eq!(rows.first().and_then(|row| row.first()), Some(&Cell::empty()));
    }
}
