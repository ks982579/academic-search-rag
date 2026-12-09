//! One paper: read it, fingerprint it, turn it into records for the database.

use std::path::Path;

use crate::chunk::Passage;
use crate::citation::folder::{Citation, read_citation};
use crate::db::{PaperRecord, PassageRecord};
use crate::embed::MODEL;
use crate::error::AppError;
use crate::fingerprint::sha256_hex;

use super::walk::PAPER_FILE_NAME;

/// Bump when chunking or the embedding input changes: every paper is then re-indexed.
pub const INDEX_FORMAT_VERSION: u32 = 1;

/// A paper read from disk, before any embedding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspected {
    pub citation: Citation,
    pub markdown: String,
    pub fingerprint: String,
}

/// Why one paper is skipped, or why the whole run must stop.
#[derive(Debug, PartialEq, Eq)]
pub enum PaperError {
    Skip(String),
    Stop(AppError),
}

/// Changes when the version, model, title, authors, year or `paper.md` bytes change.
pub fn paper_fingerprint(citation: &Citation, markdown_bytes: &[u8]) -> String {
    fingerprint_with_version(INDEX_FORMAT_VERSION, citation, markdown_bytes)
}

fn fingerprint_with_version(version: u32, citation: &Citation, markdown_bytes: &[u8]) -> String {
    let year: String = citation
        .year
        .map(|year| year.to_string())
        .unwrap_or_default();
    let author_count: String = citation.authors.len().to_string();
    let version_bytes: [u8; 4] = version.to_be_bytes();
    let mut parts: Vec<&[u8]> = vec![
        &version_bytes,
        MODEL.as_bytes(),
        citation.title.as_bytes(),
        author_count.as_bytes(),
    ];
    parts.extend(citation.authors.iter().map(|author| author.as_bytes()));
    parts.push(year.as_bytes());
    parts.push(markdown_bytes);
    sha256_hex(&parts)
}

/// Reads citation and `paper.md`; the reason string is for the user.
pub fn inspect_paper(folder: &Path) -> Result<Inspected, String> {
    let paper_path = folder.join(PAPER_FILE_NAME);
    let bytes: Vec<u8> = std::fs::read(&paper_path)
        .map_err(|error| format!("cannot read {PAPER_FILE_NAME}: {error}"))?;
    // Checked before the citation: an unreadable file would otherwise show as "no title".
    let markdown: String =
        String::from_utf8(bytes).map_err(|_| format!("{PAPER_FILE_NAME} is not valid UTF-8"))?;
    let citation: Citation = read_citation(folder).map_err(|error| error.to_string())?;
    let fingerprint: String = paper_fingerprint(&citation, markdown.as_bytes());
    Ok(Inspected {
        citation,
        markdown,
        fingerprint,
    })
}

/// Passages in document order, one embedding each. `vectors` must match `passages`.
pub fn build_records(
    folder: &str,
    inspected: &Inspected,
    passages: &[Passage],
    vectors: Vec<Vec<f32>>,
) -> (PaperRecord, Vec<PassageRecord>) {
    let paper = PaperRecord {
        folder: folder.to_string(),
        content_sha256: inspected.fingerprint.clone(),
        title: inspected.citation.title.clone(),
        authors: inspected.citation.authors.clone(),
        year: inspected.citation.year,
    };
    let records: Vec<PassageRecord> = passages
        .iter()
        .zip(vectors)
        .map(|(passage, embedding)| PassageRecord {
            section: passage.section.clone(),
            text: passage.text.clone(),
            position: passage.position,
            embedding,
        })
        .collect();
    (paper, records)
}

/// Maps an embedding failure: a too-long passage skips the paper, anything else
/// (Ollama down, model missing, bad reply) stops the run.
pub fn classify_embed_error(error: AppError, passages: &[Passage]) -> PaperError {
    if let AppError::EmbeddingInputTooLong { index, chars } = &error
        && let Some(passage) = passages.get(*index)
    {
        return PaperError::Skip(format!(
            "passage {} ({}) is {chars} characters, more than the model reads",
            passage.position, passage.section
        ));
    }
    PaperError::Stop(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::citation::test_folder::TestFolder;

    fn citation() -> Citation {
        Citation {
            title: "Verified Maths".to_string(),
            authors: vec!["Ada Lovelace".to_string(), "Alan Turing".to_string()],
            year: Some(2021),
            warnings: vec![],
        }
    }

    fn fingerprint(citation: &Citation) -> String {
        paper_fingerprint(citation, b"body")
    }

    #[test]
    fn fingerprint_is_stable_for_equal_input() {
        assert_eq!(fingerprint(&citation()), fingerprint(&citation()));
    }

    #[test]
    fn fingerprint_changes_with_each_input() {
        let base: String = fingerprint(&citation());
        let mut other_title = citation();
        other_title.title = "Verified Maths 2".to_string();
        let mut other_authors = citation();
        other_authors.authors = vec!["Ada Lovelace Alan Turing".to_string()];
        let mut fewer_authors = citation();
        fewer_authors.authors.pop();
        let mut other_year = citation();
        other_year.year = Some(2022);
        let mut no_year = citation();
        no_year.year = None;
        for changed in [
            other_title,
            other_authors,
            fewer_authors,
            other_year,
            no_year,
        ] {
            assert_ne!(fingerprint(&changed), base, "{changed:?}");
        }
        assert_ne!(paper_fingerprint(&citation(), b"body 2"), base);
        assert_ne!(
            fingerprint_with_version(INDEX_FORMAT_VERSION + 1, &citation(), b"body"),
            base
        );
    }

    #[test]
    fn fingerprint_ignores_warnings() {
        let mut warned = citation();
        warned
            .warnings
            .push(crate::citation::folder::CitationWarning {
                file_name: "x.ris".to_string(),
                reason: "bad".to_string(),
            });
        assert_eq!(fingerprint(&warned), fingerprint(&citation()));
    }

    #[test]
    fn inspect_reads_citation_markdown_and_fingerprint() {
        let folder = TestFolder::new();
        let markdown = "---\ntitle: A Title\nauthor: Ann One\n---\n# Intro\n\nBody.\n";
        folder.add_file("paper.md", markdown.as_bytes());
        let inspected: Inspected = inspect_paper(folder.path()).unwrap();
        assert_eq!(inspected.citation.title, "A Title");
        assert_eq!(inspected.markdown, markdown);
        assert_eq!(
            inspected.fingerprint,
            paper_fingerprint(&inspected.citation, markdown.as_bytes())
        );
    }

    #[test]
    fn inspect_without_title_gives_the_reason() {
        let folder = TestFolder::new();
        folder.add_file("paper.md", b"# Intro\n\nBody.\n");
        let reason: String = inspect_paper(folder.path()).unwrap_err();
        assert!(reason.contains("no title found"), "{reason}");
    }

    #[test]
    fn inspect_non_utf8_paper_gives_the_reason() {
        let folder = TestFolder::new();
        folder.add_file("paper.md", b"---\ntitle: T\n---\n\xff\xfe");
        let reason: String = inspect_paper(folder.path()).unwrap_err();
        assert!(reason.contains("UTF-8"), "{reason}");
    }

    #[test]
    fn records_carry_citation_passages_and_vectors() {
        let inspected = Inspected {
            citation: citation(),
            markdown: String::new(),
            fingerprint: "fp".to_string(),
        };
        let passages = [
            Passage {
                section: "Intro".to_string(),
                text: "one".to_string(),
                position: 0,
            },
            Passage {
                section: "Method".to_string(),
                text: "two".to_string(),
                position: 1,
            },
        ];
        let vectors = vec![vec![0.5], vec![0.25]];
        let (paper, records) = build_records("/lib/a", &inspected, &passages, vectors);
        assert_eq!(
            paper,
            PaperRecord {
                folder: "/lib/a".to_string(),
                content_sha256: "fp".to_string(),
                title: "Verified Maths".to_string(),
                authors: vec!["Ada Lovelace".to_string(), "Alan Turing".to_string()],
                year: Some(2021),
            }
        );
        assert_eq!(records.len(), 2);
        assert_eq!(records[1].section, "Method");
        assert_eq!(records[1].text, "two");
        assert_eq!(records[1].position, 1);
        assert_eq!(records[1].embedding, vec![0.25]);
    }

    #[test]
    fn too_long_input_skips_the_paper_naming_passage_and_section() {
        let passages = [
            Passage {
                section: "Intro".to_string(),
                text: "a".to_string(),
                position: 0,
            },
            Passage {
                section: "3 Proofs".to_string(),
                text: "b".to_string(),
                position: 1,
            },
        ];
        let error = AppError::EmbeddingInputTooLong {
            index: 1,
            chars: 9000,
        };
        assert_eq!(
            classify_embed_error(error, &passages),
            PaperError::Skip(
                "passage 1 (3 Proofs) is 9000 characters, more than the model reads".to_string()
            )
        );
    }

    #[test]
    fn other_embedding_errors_stop_the_run() {
        let unreachable = || AppError::OllamaUnreachable {
            endpoint: "e".to_string(),
        };
        assert_eq!(
            classify_embed_error(unreachable(), &[]),
            PaperError::Stop(unreachable())
        );
    }
}
