//! Text the `index` command prints. Pure, so the formats are tested without a run.

use crate::chunk::MarkdownWarning;
use crate::citation::folder::CitationWarning;

use super::walk::PAPER_FILE_NAME;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IndexReport {
    pub new: usize,
    pub changed: usize,
    pub unchanged: usize,
    pub removed: usize,
    pub failed: usize,
    pub passages_stored: usize,
}

pub fn summary_line(report: &IndexReport) -> String {
    format!(
        "new {}, changed {}, unchanged {}, removed {}, failed {}; {} passages stored.",
        report.new,
        report.changed,
        report.unchanged,
        report.removed,
        report.failed,
        report.passages_stored
    )
}

pub fn indexed_line(folder_name: &str, passage_count: usize) -> String {
    format!("indexed {folder_name} ({passage_count} passages)")
}

pub fn markdown_warning_line(folder_name: &str, warning: &MarkdownWarning) -> String {
    format!(
        "{folder_name}/{PAPER_FILE_NAME}:{}: {}",
        warning.line, warning.kind
    )
}

pub fn citation_warning_line(folder_name: &str, warning: &CitationWarning) -> String {
    format!("{folder_name}/{}: {}", warning.file_name, warning.reason)
}

pub fn failure_line(folder_name: &str, reason: &str) -> String {
    format!("{folder_name}: {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::WarningKind;

    #[test]
    fn summary_names_every_count() {
        let report = IndexReport {
            new: 2,
            changed: 3,
            unchanged: 5,
            removed: 1,
            failed: 4,
            passages_stored: 77,
        };
        assert_eq!(
            summary_line(&report),
            "new 2, changed 3, unchanged 5, removed 1, failed 4; 77 passages stored."
        );
    }

    #[test]
    fn indexed_line_names_folder_and_passages() {
        assert_eq!(
            indexed_line("smith2020", 12),
            "indexed smith2020 (12 passages)"
        );
    }

    #[test]
    fn markdown_warning_names_file_line_and_kind() {
        let warning = MarkdownWarning {
            line: 42,
            kind: WarningKind::UnclosedFence,
        };
        assert_eq!(
            markdown_warning_line("smith2020", &warning),
            "smith2020/paper.md:42: unclosed ``` fence"
        );
    }

    #[test]
    fn citation_warning_names_file_and_reason() {
        let warning = CitationWarning {
            file_name: "citation.ris".to_string(),
            reason: "no tag lines".to_string(),
        };
        assert_eq!(
            citation_warning_line("smith2020", &warning),
            "smith2020/citation.ris: no tag lines"
        );
    }

    #[test]
    fn failure_names_folder_and_reason() {
        assert_eq!(failure_line("smith2020", "no title"), "smith2020: no title");
    }
}
