use serde::{Deserialize, Serialize};

use crate::color::Painter;

/// Output format shared identically by `driftcheck` CLI and `driftcheck-mcp`.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    #[default]
    Text,
    Json,
    Csv,
}

/// Render tabular findings into Text, Json, or Csv.
pub fn render_table(
    columns: &[String],
    rows: &[Vec<String>],
    format: OutputFormat,
    json_value: &serde_json::Value,
) -> Result<String, String> {
    render_table_painted(columns, rows, format, json_value, Painter::new(false))
}

/// Render tabular findings into Text, Json, or Csv with optional ANSI SGR styling.
pub fn render_table_painted(
    columns: &[String],
    rows: &[Vec<String>],
    format: OutputFormat,
    json_value: &serde_json::Value,
    painter: Painter,
) -> Result<String, String> {
    match format {
        OutputFormat::Json => serde_json::to_string_pretty(json_value).map_err(|e| e.to_string()),
        OutputFormat::Csv => {
            if rows.is_empty() {
                return Ok(String::new());
            }
            let mut out = String::new();
            out.push_str(&csv_row(columns));
            for row in rows {
                out.push('\n');
                out.push_str(&csv_row(row));
            }
            Ok(out)
        }
        OutputFormat::Text => {
            if rows.is_empty() {
                return Ok(String::new());
            }
            let mut widths: Vec<usize> = columns.iter().map(|c| c.chars().count()).collect();
            for row in rows {
                for (i, cell) in row.iter().enumerate() {
                    if let Some(w) = widths.get_mut(i) {
                        *w = (*w).max(cell.chars().count());
                    }
                }
            }
            let mut out = String::new();
            let header_cells: Vec<String> = columns.iter().map(|c| painter.bold(c)).collect();
            out.push_str(&format_aligned_row(columns, &header_cells, &widths));
            out.push('\n');
            let sep: Vec<String> = widths.iter().map(|w| "-".repeat(*w)).collect();
            out.push_str(&painter.dim(&sep.join("  ")));
            for row in rows {
                out.push('\n');
                let styled: Vec<String> = row
                    .iter()
                    .enumerate()
                    .map(|(i, cell)| style_finding_cell(i, cell, painter))
                    .collect();
                out.push_str(&format_aligned_row(row, &styled, &widths));
            }
            let summary = format!(
                "({} finding{})",
                rows.len(),
                if rows.len() == 1 { "" } else { "s" }
            );
            out.push('\n');
            out.push_str(&painter.dim(&summary));
            Ok(out)
        }
    }
}

fn style_finding_cell(col_idx: usize, cell: &str, painter: Painter) -> String {
    match col_idx {
        0 | 1 => painter.cyan(cell),
        2 => match cell {
            "broken_path" | "cli_flag_drift" => painter.red(cell),
            _ => painter.yellow(cell),
        },
        3 => painter.bold(cell),
        _ => cell.to_owned(),
    }
}

fn format_aligned_row(plain: &[String], styled: &[String], widths: &[usize]) -> String {
    let mut parts = Vec::with_capacity(widths.len());
    for (i, width) in widths.iter().copied().enumerate() {
        let raw_len = plain.get(i).map_or(0, |s| s.chars().count());
        let val = styled.get(i).map_or("", String::as_str);
        if i + 1 == widths.len() {
            parts.push(val.to_string());
        } else {
            let pad = width.saturating_sub(raw_len);
            parts.push(format!("{val}{}", " ".repeat(pad)));
        }
    }
    parts.join("  ")
}

fn csv_escape(cell: &str) -> String {
    if cell.contains(',') || cell.contains('"') || cell.contains('\n') || cell.contains('\r') {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_string()
    }
}

fn csv_row(cells: &[String]) -> String {
    cells
        .iter()
        .map(|c| csv_escape(c))
        .collect::<Vec<_>>()
        .join(",")
}
