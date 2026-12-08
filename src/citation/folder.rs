//! Reads one paper folder: lists its citation files, orders them, merges fields.

use std::path::{Path, PathBuf};

use super::CitationFields;
use super::bibtex::parse_bibtex;
use super::front_matter::parse_front_matter;
use super::ris::parse_ris;

/// Title, authors and year of one paper, with what went wrong on the way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    pub title: String,
    pub authors: Vec<String>,
    pub year: Option<i64>,
    pub warnings: Vec<CitationWarning>,
}

/// A source file that was skipped, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationWarning {
    pub file_name: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CitationError {
    #[error("no title found in any citation file of {}", folder.display())]
    NoTitle { folder: PathBuf },
    #[error("cannot read folder {}: {reason}", folder.display())]
    UnreadableFolder { folder: PathBuf, reason: String },
}

/// Fields come from the first source that has them: every `.ris`, then every
/// `.bib`, then `paper.md` front matter. Bad sources become warnings.
pub fn read_citation(folder: &Path) -> Result<Citation, CitationError> {
    let source_files: Vec<SourceFile> = list_source_files(folder)?;
    let mut warnings: Vec<CitationWarning> = Vec::new();
    let mut all_fields: Vec<CitationFields> = Vec::new();
    for source_file in &source_files {
        collect_fields(source_file, &mut all_fields, &mut warnings);
    }
    collect_front_matter(folder, &mut all_fields, &mut warnings);
    let title: String = first_title(&all_fields).ok_or_else(|| CitationError::NoTitle {
        folder: folder.to_path_buf(),
    })?;
    Ok(Citation {
        title,
        authors: first_authors(&all_fields),
        year: all_fields.iter().find_map(|fields| fields.year),
        warnings,
    })
}

fn first_title(all_fields: &[CitationFields]) -> Option<String> {
    all_fields
        .iter()
        .filter_map(|fields| fields.title.clone())
        .find(|title| !title.is_empty())
}

fn first_authors(all_fields: &[CitationFields]) -> Vec<String> {
    all_fields
        .iter()
        .find(|fields| !fields.authors.is_empty())
        .map(|fields| fields.authors.clone())
        .unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SourceKind {
    Ris,
    Bib,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SourceFile {
    kind: SourceKind,
    file_name: String,
    path: PathBuf,
}

const PREFERRED_FILE_STEM: &str = "citation";
const FRONT_MATTER_FILE_NAME: &str = "paper.md";

/// Regular files directly in `folder`, ordered: all `.ris` then all `.bib`;
/// within a kind `citation.<ext>` first, then by file name in byte order.
fn list_source_files(folder: &Path) -> Result<Vec<SourceFile>, CitationError> {
    let unreadable = |error: std::io::Error| CitationError::UnreadableFolder {
        folder: folder.to_path_buf(),
        reason: error.to_string(),
    };
    let mut source_files: Vec<SourceFile> = Vec::new();
    for entry in std::fs::read_dir(folder).map_err(unreadable)? {
        let entry = entry.map_err(unreadable)?;
        let is_regular_file: bool = entry.file_type().map_err(unreadable)?.is_file();
        let file_name: String = entry.file_name().to_string_lossy().into_owned();
        if let (true, Some(kind)) = (is_regular_file, source_kind(&file_name)) {
            source_files.push(SourceFile {
                kind,
                file_name,
                path: entry.path(),
            });
        }
    }
    source_files.sort_by_key(source_order);
    Ok(source_files)
}

fn source_kind(file_name: &str) -> Option<SourceKind> {
    if file_name.starts_with('.') {
        return None;
    }
    let extension: String = Path::new(file_name)
        .extension()?
        .to_string_lossy()
        .to_lowercase();
    match extension.as_str() {
        "ris" => Some(SourceKind::Ris),
        "bib" => Some(SourceKind::Bib),
        _ => None,
    }
}

fn source_order(source_file: &SourceFile) -> (SourceKind, bool, String) {
    let stem: String = Path::new(&source_file.file_name)
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let is_preferred: bool = stem == PREFERRED_FILE_STEM;
    (
        source_file.kind,
        !is_preferred,
        source_file.file_name.clone(),
    )
}

fn collect_fields(
    source_file: &SourceFile,
    all_fields: &mut Vec<CitationFields>,
    warnings: &mut Vec<CitationWarning>,
) {
    let outcome: Result<CitationFields, String> =
        read_text(&source_file.path).and_then(|text| match source_file.kind {
            SourceKind::Ris => parse_ris(&text).map_err(|error| error.to_string()),
            SourceKind::Bib => parse_bibtex(&text).map_err(|error| error.to_string()),
        });
    record_outcome(&source_file.file_name, outcome, all_fields, warnings);
}

/// A folder without `paper.md` is normal, so a missing file is not a warning.
fn collect_front_matter(
    folder: &Path,
    all_fields: &mut Vec<CitationFields>,
    warnings: &mut Vec<CitationWarning>,
) {
    let path: PathBuf = folder.join(FRONT_MATTER_FILE_NAME);
    if !path.exists() {
        return;
    }
    let outcome: Result<CitationFields, String> = read_text(&path)
        .and_then(|text| parse_front_matter(&text).map_err(|error| error.to_string()));
    record_outcome(FRONT_MATTER_FILE_NAME, outcome, all_fields, warnings);
}

fn record_outcome(
    file_name: &str,
    outcome: Result<CitationFields, String>,
    all_fields: &mut Vec<CitationFields>,
    warnings: &mut Vec<CitationWarning>,
) {
    match outcome {
        Ok(fields) => all_fields.push(fields),
        Err(reason) => warnings.push(CitationWarning {
            file_name: file_name.to_string(),
            reason,
        }),
    }
}

fn read_text(path: &Path) -> Result<String, String> {
    let bytes: Vec<u8> = std::fs::read(path).map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| format!("not valid UTF-8: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::citation::test_folder::TestFolder;

    fn ris(title: &str, year: Option<i64>) -> String {
        let year_line: String = year.map(|y| format!("PY  - {y}\n")).unwrap_or_default();
        format!("TY  - JOUR\nTI  - {title}\nAU  - Smith, Jane\n{year_line}ER  - \n")
    }

    fn read(folder: &TestFolder) -> Citation {
        read_citation(folder.path()).expect("citation")
    }

    #[test]
    fn citation_ris_wins() {
        let folder = TestFolder::new();
        folder.add_file("a.ris", ris("From a", Some(2020)).as_bytes());
        folder.add_file("citation.ris", ris("From citation", Some(2021)).as_bytes());
        let citation = read(&folder);
        assert_eq!(citation.title, "From citation");
        assert_eq!(citation.year, Some(2021));
    }

    #[test]
    fn then_by_name() {
        let folder = TestFolder::new();
        folder.add_file("z.ris", ris("From z", Some(2024)).as_bytes());
        folder.add_file("b.ris", ris("From b", Some(2026)).as_bytes());
        let citation = read(&folder);
        assert_eq!(citation.title, "From b");
        assert_eq!(citation.year, Some(2026));
    }

    #[test]
    fn citation_bib_wins_among_bibs() {
        let folder = TestFolder::new();
        folder.add_file("a.bib", b"@misc{k, title = {From a}, year = {2020}}");
        folder.add_file(
            "citation.bib",
            b"@misc{k, title = {From citation}, year = {2021}}",
        );
        assert_eq!(read(&folder).title, "From citation");
    }

    #[test]
    fn ris_wins_over_bib_and_front_matter() {
        let folder = TestFolder::new();
        folder.add_file("a.bib", b"@misc{k, title = {From bib}, year = {2020}}");
        folder.add_file("x.ris", ris("From ris", Some(2022)).as_bytes());
        folder.add_file("paper.md", b"---\ntitle: \"From md\"\n---\n");
        assert_eq!(read(&folder).title, "From ris");
    }

    #[test]
    fn missing_year_falls_to_bib() {
        let folder = TestFolder::new();
        folder.add_file("a.ris", ris("T", None).as_bytes());
        folder.add_file("a.bib", b"@misc{k, title = {Other}, year = {2019}}");
        let citation = read(&folder);
        assert_eq!(citation.title, "T");
        assert_eq!(citation.year, Some(2019));
    }

    #[test]
    fn missing_authors_fall_to_front_matter() {
        let folder = TestFolder::new();
        folder.add_file("a.ris", b"TY  - GEN\nTI  - T\nPY  - 2020\nER  - \n");
        folder.add_file(
            "paper.md",
            b"---\ntitle: \"Md\"\nauthor: \"Ann Lee; Bo Kim\"\n---\n",
        );
        let citation = read(&folder);
        assert_eq!(citation.authors, ["Ann Lee", "Bo Kim"]);
        assert_eq!(citation.year, Some(2020));
    }

    #[test]
    fn front_matter_alone_gives_title_and_no_year() {
        let folder = TestFolder::new();
        folder.add_file("paper.md", b"---\ntitle: \"Only md\"\n---\nBody\n");
        let citation = read(&folder);
        assert_eq!(citation.title, "Only md");
        assert_eq!(citation.year, None);
        assert!(citation.warnings.is_empty());
    }

    #[test]
    fn bad_utf8_ris_warns_and_falls_back() {
        let folder = TestFolder::new();
        folder.add_file("a.ris", b"TI  - Bad \xff\xfe bytes\nER  - \n");
        folder.add_file("paper.md", b"---\ntitle: \"Fallback\"\n---\n");
        let citation = read(&folder);
        assert_eq!(citation.title, "Fallback");
        assert_eq!(citation.warnings.len(), 1);
        assert_eq!(citation.warnings[0].file_name, "a.ris");
        assert!(citation.warnings[0].reason.contains("UTF-8"));
    }

    #[test]
    fn bib_parse_error_warns() {
        let folder = TestFolder::new();
        folder.add_file("a.bib", b"@article{k, title = {unclosed");
        folder.add_file("b.ris", ris("From ris", Some(2020)).as_bytes());
        let citation = read(&folder);
        assert_eq!(citation.title, "From ris");
        assert_eq!(citation.warnings.len(), 1);
        assert_eq!(citation.warnings[0].file_name, "a.bib");
    }

    #[test]
    fn unclosed_front_matter_warns() {
        let folder = TestFolder::new();
        folder.add_file("a.ris", ris("T", Some(2020)).as_bytes());
        folder.add_file("paper.md", b"---\ntitle: \"No end\"\n");
        let citation = read(&folder);
        assert_eq!(citation.warnings.len(), 1);
        assert_eq!(citation.warnings[0].file_name, "paper.md");
    }

    #[test]
    fn no_title_is_error() {
        let folder = TestFolder::new();
        folder.add_file("paper.md", b"---\npages: 3\n---\n");
        let error = read_citation(folder.path()).unwrap_err();
        assert_eq!(
            error,
            CitationError::NoTitle {
                folder: folder.path().to_path_buf()
            }
        );
    }

    #[test]
    fn empty_folder_is_no_title() {
        let folder = TestFolder::new();
        assert!(matches!(
            read_citation(folder.path()),
            Err(CitationError::NoTitle { .. })
        ));
    }

    fn source(file_name: &str, kind: SourceKind) -> SourceFile {
        SourceFile {
            kind,
            file_name: file_name.to_string(),
            path: PathBuf::from(file_name),
        }
    }

    #[test]
    fn sources_sort_in_documented_order() {
        let mut sources = [
            source("z.ris", SourceKind::Ris),
            source("citation.bib", SourceKind::Bib),
            source("b.ris", SourceKind::Ris),
            source("a.bib", SourceKind::Bib),
            source("Citation.RIS", SourceKind::Ris),
        ];
        sources.sort_by_key(source_order);
        let names: Vec<&str> = sources.iter().map(|s| s.file_name.as_str()).collect();
        assert_eq!(
            names,
            ["Citation.RIS", "b.ris", "z.ris", "citation.bib", "a.bib"]
        );
    }

    #[test]
    fn ris_without_tag_lines_warns() {
        let folder = TestFolder::new();
        folder.add_file("a.ris", b"<html><body>saved page</body></html>");
        folder.add_file("paper.md", b"---\ntitle: \"Fallback\"\n---\n");
        let citation = read(&folder);
        assert_eq!(citation.title, "Fallback");
        assert_eq!(citation.warnings[0].file_name, "a.ris");
    }

    #[test]
    fn bom_prefixed_ris_parses_without_warning() {
        let folder = TestFolder::new();
        folder.add_file(
            "a.ris",
            b"\xef\xbb\xbfTY  - JOUR\nTI  - BOM title\nER  - \n",
        );
        let citation = read(&folder);
        assert_eq!(citation.title, "BOM title");
        assert!(citation.warnings.is_empty());
    }

    #[test]
    fn only_source_with_empty_title_is_no_title() {
        let folder = TestFolder::new();
        folder.add_file("a.ris", b"TI  - <scp></scp>\nAU  - A\nER  - \n");
        assert!(matches!(
            read_citation(folder.path()),
            Err(CitationError::NoTitle { .. })
        ));
    }

    #[test]
    fn missing_folder_is_unreadable() {
        let folder = TestFolder::new();
        let missing: PathBuf = folder.path().join("nope");
        assert!(matches!(
            read_citation(&missing),
            Err(CitationError::UnreadableFolder { .. })
        ));
    }

    #[test]
    fn extensions_are_case_insensitive() {
        let folder = TestFolder::new();
        folder.add_file("PAPER.RIS", ris("Upper", Some(2020)).as_bytes());
        assert_eq!(read(&folder).title, "Upper");
    }

    #[test]
    fn dot_files_are_skipped() {
        let folder = TestFolder::new();
        folder.add_file(".a.ris", ris("Hidden", Some(2020)).as_bytes());
        folder.add_file("b.ris", ris("Visible", Some(2021)).as_bytes());
        assert_eq!(read(&folder).title, "Visible");
    }

    #[test]
    fn subfolders_named_like_sources_are_skipped() {
        let folder = TestFolder::new();
        folder.add_subfolder("a.ris");
        folder.add_file("b.ris", ris("File", Some(2021)).as_bytes());
        let citation = read(&folder);
        assert_eq!(citation.title, "File");
        assert!(citation.warnings.is_empty());
    }

    #[test]
    fn other_extensions_are_ignored() {
        let folder = TestFolder::new();
        folder.add_file("citation.apa.txt", b"Smith (2020). Title.");
        folder.add_file("manifest.json", b"{}");
        assert!(matches!(
            read_citation(folder.path()),
            Err(CitationError::NoTitle { .. })
        ));
    }

    /// Real-library check. Run: `ACSRCH_LIBRARY=<dir> cargo test real_library -- --ignored --nocapture`.
    /// Asserts only 0 errors; counts are printed for the reader to compare with the plan.
    #[test]
    #[ignore]
    fn real_library() {
        let Ok(library) = std::env::var("ACSRCH_LIBRARY") else {
            println!("skipped: set ACSRCH_LIBRARY to the library folder");
            return;
        };
        let paper_folders: Vec<PathBuf> = folders_with_paper_md(Path::new(&library));
        let mut errors: Vec<String> = Vec::new();
        let (mut titles, mut author_lists, mut years) = (0, 0, 0);
        for folder in &paper_folders {
            match read_citation(folder) {
                Ok(citation) => {
                    titles += 1;
                    author_lists += usize::from(!citation.authors.is_empty());
                    years += usize::from(citation.year.is_some());
                    report_gaps(folder, &citation);
                }
                Err(error) => errors.push(error.to_string()),
            }
        }
        println!(
            "folders {} titles {titles} author_lists {author_lists} years {years} errors {}",
            paper_folders.len(),
            errors.len()
        );
        errors.iter().for_each(|error| println!("ERROR {error}"));
        assert!(errors.is_empty());
    }

    fn folders_with_paper_md(library: &Path) -> Vec<PathBuf> {
        let mut folders: Vec<PathBuf> = std::fs::read_dir(library)
            .expect("read library")
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.join("paper.md").is_file())
            .collect();
        folders.sort();
        folders
    }

    fn report_gaps(folder: &Path, citation: &Citation) {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        if citation.authors.is_empty() {
            println!("NO AUTHORS {name}");
        }
        if citation.year.is_none() {
            println!("NO YEAR {name}");
        }
        for warning in &citation.warnings {
            println!("WARNING {name}: {}: {}", warning.file_name, warning.reason);
        }
    }
}
