//! Writing a table as CSV (UTF-8 with a byte-order mark, so Excel reads accents and Japanese) or as
//! an Excel workbook. Times are written in UTC.

use laravel::prelude::*;
use rust_xlsxwriter::{ExcelDateTime, Format, Workbook};

use cms_kernel::modules::exports::Cell;

const TIME: &str = "%Y-%m-%d %H:%M:%S";

pub fn csv(columns: &[String], rows: &[Vec<Cell>]) -> Vec<u8> {
    let mut out = String::from("\u{feff}");
    let line = |out: &mut String, fields: Vec<String>| {
        let fields: Vec<String> = fields.iter().map(|field| quote(field)).collect();
        out.push_str(&fields.join(","));
        out.push_str("\r\n");
    };
    line(&mut out, columns.to_vec());
    for row in rows {
        line(&mut out, row.iter().map(text).collect());
    }

    out.into_bytes()
}

fn text(cell: &Cell) -> String {
    match cell {
        // A spreadsheet runs text that starts like a formula: keep it text.
        Cell::Text(text) if text.starts_with(['=', '+', '-', '@', '\t', '\r']) => format!("'{text}"),
        Cell::Text(text) => text.clone(),
        Cell::Integer(number) => number.to_string(),
        Cell::Number(number) => number.to_string(),
        Cell::Bool(true) => "yes".to_owned(),
        Cell::Bool(false) => "no".to_owned(),
        Cell::Time(time) => time.format(TIME).to_string(),
        Cell::Empty => String::new(),
    }
}

fn quote(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_owned()
    }
}

pub fn xlsx(name: &str, columns: &[String], rows: &[Vec<Cell>]) -> laravel::Result<Vec<u8>> {
    let failed = |error: rust_xlsxwriter::XlsxError| laravel::Error::msg(format!("Excel export failed: {error}"));
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name(sheet_name(name)).map_err(failed)?;
    let bold = Format::new().set_bold();
    let date = Format::new().set_num_format("yyyy-mm-dd hh:mm");

    for (column, label) in columns.iter().enumerate() {
        sheet
            .write_string_with_format(0, column as u16, label, &bold)
            .map_err(failed)?;
    }
    for (index, row) in rows.iter().enumerate() {
        let line = index as u32 + 1;
        for (column, cell) in row.iter().enumerate() {
            let column = column as u16;
            match cell {
                Cell::Text(text) => sheet.write_string(line, column, text).map(|_| ()),
                Cell::Integer(number) => sheet.write_number(line, column, *number as f64).map(|_| ()),
                Cell::Number(number) => sheet.write_number(line, column, *number).map(|_| ()),
                Cell::Bool(value) => sheet.write_boolean(line, column, *value).map(|_| ()),
                Cell::Time(time) => {
                    let text = time.format(TIME).to_string();
                    match ExcelDateTime::parse_from_str(&text) {
                        Ok(moment) => sheet
                            .write_datetime_with_format(line, column, &moment, &date)
                            .map(|_| ()),
                        Err(_) => sheet.write_string(line, column, &text).map(|_| ()),
                    }
                }
                Cell::Empty => Ok(()),
            }
            .map_err(failed)?;
        }
    }
    sheet.set_freeze_panes(1, 0).map_err(failed)?;
    sheet.autofit();

    workbook.save_to_buffer().map_err(failed)
}

/// At most 31 characters, none of `[]:*?/\`.
fn sheet_name(name: &str) -> String {
    let name: String = name.chars().filter(|c| !"[]:*?/\\".contains(*c)).take(31).collect();
    if name.trim().is_empty() {
        "Export".to_owned()
    } else {
        name
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn csv_quotes_what_needs_it_and_keeps_formulas_as_text() {
        let csv = csv(
            &["Name".into(), "Note".into()],
            &[
                vec!["Ann, B.".into(), "=HYPERLINK(\"x\")".into()],
                vec![Cell::Integer(3), Cell::Empty],
            ],
        );
        let csv = String::from_utf8(csv).unwrap();
        assert_eq!(
            csv,
            "\u{feff}Name,Note\r\n\"Ann, B.\",\"'=HYPERLINK(\"\"x\"\")\"\r\n3,\r\n"
        );
    }

    #[test]
    fn a_workbook_is_a_zip() {
        let bytes = xlsx("Form submissions: contact", &["名前".into()], &[vec!["花子".into()]]).unwrap();
        assert!(bytes.starts_with(b"PK"));
        assert_eq!(
            sheet_name("Form submissions: contact/2027"),
            "Form submissions contact2027"
        );
    }
}
