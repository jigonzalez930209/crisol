//! Excel and OpenDocument workbooks through `calamine`, one sheet per tab.

use std::io::Cursor;

use calamine::{Data, Reader, open_workbook_auto_from_rs};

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
        let width = range.width();
        total_cells = total_cells.saturating_add(range.get_size().0.saturating_mul(range.get_size().1));
        if total_cells > MAX_VIEWER_CELLS {
            return Err(ViewerError::Spreadsheet(format!(
                "the workbook has more than {MAX_VIEWER_CELLS} cells"
            )));
        }
        let rows: Vec<Vec<Cell>> = range
            .rows()
            .map(|row| {
                let mut cells: Vec<Cell> = row.iter().map(cell).collect();
                cells.resize(width, Cell::empty());
                cells
            })
            .collect();
        sheets.push(Sheet::new(name, Table::new(rows)));
    }
    if sheets.is_empty() {
        return Err(ViewerError::Empty);
    }
    Ok(Workbook::new(sheets))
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
