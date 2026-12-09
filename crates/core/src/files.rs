use std::cmp::Ordering;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;

use crate::markdown::{RepoImages, render_markdown_file_with, repository_images};
use crate::{
    CoreError, FileAddress, FileContent, GitHub, RepoRef, TreeEntry, TreeEntryKind,
    render_markdown_file,
};

/// Files above this size are not fetched as text. GitHub's contents API stops returning content
/// at the same size.
const MAX_TEXT_SIZE: u64 = 1024 * 1024;

impl GitHub {
    pub async fn file_tree(
        &self,
        repo: &RepoRef,
        branch: &str,
    ) -> Result<Vec<TreeEntry>, CoreError> {
        let body = self
            .get(
                &["repos", &repo.owner, &repo.name, "git", "trees", branch],
                &[("recursive", "1")],
            )
            .await?;
        tree_from_response(&body)
    }

    pub async fn file_content(
        &self,
        repo: &RepoRef,
        branch: &str,
        path: &str,
    ) -> Result<FileContent, CoreError> {
        let mut segments = vec!["repos", &repo.owner, &repo.name, "contents"];
        segments.extend(path.split('/'));
        let body = self.get(&segments, &[("ref", branch)]).await?;
        let file = FileAddress {
            owner: &repo.owner,
            repo: &repo.name,
            branch,
            path,
        };
        // Only a Markdown file shows images, and only from its own repository.
        let (text, markdown) = match file_content_from_response(&file, &body)? {
            FileContent::Text {
                text,
                markdown: Some(markdown),
            } => (text, markdown),
            other => return Ok(other),
        };
        let paths = repository_images(&text, &file);
        if paths.is_empty() {
            return Ok(FileContent::Text {
                text,
                markdown: Some(markdown),
            });
        }
        let images = self.repo_images(repo, branch, &paths).await?;
        let markdown = if images.is_empty() {
            markdown
        } else {
            render_markdown_file_with(&text, &file, &images)
        };
        Ok(FileContent::Text {
            text,
            markdown: Some(markdown),
        })
    }

    /// Fetches the images at `paths`, one after another. An image GitHub cannot find, or one that
    /// is not a single file of at most `MAX_TEXT_SIZE` in base64, is left out. Any other error
    /// stops the fetches, so a lost connection costs one timeout and not one per image, except
    /// `Unauthorized`, which is passed on so the user is signed out.
    async fn repo_images(
        &self,
        repo: &RepoRef,
        branch: &str,
        paths: &[String],
    ) -> Result<RepoImages, CoreError> {
        let mut images = RepoImages::default();
        for path in paths {
            let mut segments = vec!["repos", &repo.owner, &repo.name, "contents"];
            segments.extend(path.split('/'));
            match self.get(&segments, &[("ref", branch)]).await {
                Ok(body) => {
                    if let Some(bytes) = image_bytes(&body) {
                        images.add(path, &bytes);
                    }
                }
                Err(CoreError::NotFound) => {}
                Err(CoreError::Unauthorized) => return Err(CoreError::Unauthorized),
                Err(_) => break,
            }
        }
        Ok(images)
    }
}

/// The bytes of a contents-API answer for one file of at most `MAX_TEXT_SIZE`, or `None`.
fn image_bytes(body: &str) -> Option<Vec<u8>> {
    let contents: Contents = serde_json::from_str(body).ok()?;
    if contents.kind.as_deref() != Some("file") || contents.size > MAX_TEXT_SIZE {
        return None;
    }
    let (Some("base64"), Some(encoded)) = (contents.encoding.as_deref(), contents.content) else {
        return None;
    };
    let compact: String = encoded.split_whitespace().collect();
    STANDARD.decode(compact).ok()
}

/// Turns a recursive git-trees response into entries in display order: depth first, and within a
/// folder, folders before files, each sorted by name ignoring case. Submodules are left out.
pub fn tree_from_response(body: &str) -> Result<Vec<TreeEntry>, CoreError> {
    let tree: Tree = serde_json::from_str(body).map_err(|error| {
        CoreError::other(format!("GitHub sent an unexpected file tree: {error}"))
    })?;
    let mut entries: Vec<TreeEntry> = tree
        .tree
        .into_iter()
        .filter_map(|node| {
            let kind = match node.kind.as_str() {
                "blob" => TreeEntryKind::File,
                "tree" => TreeEntryKind::Dir,
                _ => return None,
            };
            Some(TreeEntry {
                path: node.path,
                kind,
                size: node.size,
            })
        })
        .collect();
    entries.sort_by(display_order);
    Ok(entries)
}

fn display_order(a: &TreeEntry, b: &TreeEntry) -> Ordering {
    let a_parts: Vec<&str> = a.path.split('/').collect();
    let b_parts: Vec<&str> = b.path.split('/').collect();
    let is_dir = |parts: &[&str], index: usize, kind: TreeEntryKind| {
        index + 1 < parts.len() || kind == TreeEntryKind::Dir
    };
    for (index, (a_part, b_part)) in a_parts.iter().zip(&b_parts).enumerate() {
        if a_part == b_part {
            continue;
        }
        let a_dir = is_dir(&a_parts, index, a.kind);
        let b_dir = is_dir(&b_parts, index, b.kind);
        return b_dir
            .cmp(&a_dir)
            .then_with(|| a_part.to_lowercase().cmp(&b_part.to_lowercase()))
            .then_with(|| a_part.cmp(b_part));
    }
    a_parts.len().cmp(&b_parts.len())
}

/// Turns a contents-API response for one file into text, or says why it is not shown as text. A
/// Markdown file's text carries its rendering too, with its relative links resolved against the
/// file's address.
pub fn file_content_from_response(
    file: &FileAddress<'_>,
    body: &str,
) -> Result<FileContent, CoreError> {
    let contents: Contents = serde_json::from_str(body).map_err(|error| {
        CoreError::other(format!("GitHub sent unexpected file content: {error}"))
    })?;
    let size = contents.size;
    if size > MAX_TEXT_SIZE {
        return Ok(FileContent::TooLarge { size });
    }
    let (Some("base64"), Some(encoded)) = (contents.encoding.as_deref(), contents.content) else {
        return Ok(FileContent::Binary { size });
    };
    let compact: String = encoded.split_whitespace().collect();
    let bytes = STANDARD.decode(compact).map_err(|error| {
        CoreError::other(format!(
            "GitHub sent file content that is not base64: {error}"
        ))
    })?;
    if bytes.contains(&0) {
        return Ok(FileContent::Binary { size });
    }
    match String::from_utf8(bytes) {
        Ok(text) => {
            let text = text
                .strip_prefix('\u{feff}')
                .map(str::to_owned)
                .unwrap_or(text);
            let markdown = is_markdown(file.path).then(|| render_markdown_file(&text, file));
            Ok(FileContent::Text { text, markdown })
        }
        Err(_) => Ok(FileContent::Binary { size }),
    }
}

/// Whether the path's extension names a Markdown file, in any case. A file named `.md` alone has
/// no extension, so it is not one.
fn is_markdown(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|extension| {
        ["md", "markdown", "mdown", "mkd", "mkdn"]
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    })
}

#[derive(Deserialize)]
struct Tree {
    tree: Vec<TreeNode>,
}

#[derive(Deserialize)]
struct TreeNode {
    path: String,
    #[serde(rename = "type")]
    kind: String,
    size: Option<u64>,
}

#[derive(Deserialize)]
struct Contents {
    #[serde(rename = "type")]
    kind: Option<String>,
    size: u64,
    encoding: Option<String>,
    content: Option<String>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::render_markdown_file;
    use crate::token::fake;

    const LOGO: &[u8] = b"\x89PNG logo bytes";

    fn repo() -> RepoRef {
        RepoRef {
            owner: "o".to_owned(),
            name: "r".to_owned(),
        }
    }

    fn address(path: &str) -> FileAddress<'_> {
        FileAddress {
            owner: "o",
            repo: "r",
            branch: "main",
            path,
        }
    }

    /// The contents-API answer for a file holding `bytes`.
    fn file_answer(bytes: &[u8]) -> String {
        json!({
            "type": "file",
            "size": bytes.len(),
            "encoding": "base64",
            "content": STANDARD.encode(bytes),
        })
        .to_string()
    }

    /// Signs in and queues `text` as the answer for the file itself.
    fn queue_file(text: &str) {
        fake::sign_in();
        fake::queue(200, &[], &file_answer(text.as_bytes()));
    }

    async fn load(path: &str) -> Result<FileContent, CoreError> {
        GitHub::default().file_content(&repo(), "main", path).await
    }

    fn html(content: &FileContent) -> &str {
        match content {
            FileContent::Text {
                markdown: Some(markdown),
                ..
            } => markdown.as_str(),
            other => panic!("not rendered Markdown: {other:?}"),
        }
    }

    fn urls() -> Vec<String> {
        fake::sent().into_iter().map(|sent| sent.url).collect()
    }

    #[tokio::test]
    async fn file_content_markdown_file_with_a_repository_image_embeds_it_as_a_data_url() {
        queue_file("![Logo](img/logo.png)");
        fake::queue(200, &[], &file_answer(LOGO));

        let content = load("docs/intro.md").await.unwrap();

        let sent = fake::sent();
        assert_eq!(sent.len(), 2);
        assert_eq!(sent[1].method, "GET");
        assert_eq!(
            sent[1].url,
            "https://api.github.com/repos/o/r/contents/docs/img/logo.png?ref=main"
        );
        let expected = format!(
            "<img src=\"data:image/png;base64,{}\"",
            STANDARD.encode(LOGO)
        );
        assert!(html(&content).contains(&expected), "{}", html(&content));
        assert!(
            html(&content).contains("alt=\"Logo\""),
            "{}",
            html(&content)
        );
    }

    #[tokio::test]
    async fn file_content_markdown_file_with_an_image_on_another_host_sends_no_request_and_keeps_the_link()
     {
        queue_file("![x](https://example.com/x.png)");

        let content = load("docs/intro.md").await.unwrap();

        assert_eq!(fake::sent().len(), 1);
        assert!(html(&content).contains("<a href=\"https://example.com/x.png\""));
        assert!(!html(&content).contains("<img"));
    }

    #[tokio::test]
    async fn file_content_markdown_file_with_21_repository_images_fetches_20() {
        let text: String = (1..=21)
            .map(|n| format!("![i{n}](img/{n}.png)\n\n"))
            .collect();
        queue_file(&text);
        for _ in 0..20 {
            fake::queue(200, &[], &file_answer(LOGO));
        }

        let content = load("docs/intro.md").await.unwrap();

        assert_eq!(fake::sent().len(), 21);
        assert_eq!(html(&content).matches("<img").count(), 20);
        assert!(
            html(&content).contains("<a href=\"https://github.com/o/r/blob/main/docs/img/21.png\""),
            "{}",
            html(&content)
        );
    }

    #[tokio::test]
    async fn file_content_markdown_file_with_an_image_github_cannot_find_renders_as_today() {
        let text = "![Logo](img/logo.png)";
        queue_file(&format!("{text}\n\n![Next](img/next.png)"));
        fake::queue(404, &[], r#"{"message":"Not Found"}"#);
        fake::queue(200, &[], &file_answer(LOGO));

        let content = load("docs/intro.md").await.unwrap();

        // The image GitHub cannot find renders as today, and the fetches go on past it.
        assert_eq!(fake::sent().len(), 3);
        let missing = render_markdown_file(text, &address("docs/intro.md"));
        assert!(
            html(&content).starts_with(missing.as_str()),
            "{}",
            html(&content)
        );
        assert_eq!(html(&content).matches("<img").count(), 1);
    }

    #[tokio::test]
    async fn file_content_markdown_file_with_an_image_over_one_megabyte_renders_as_today() {
        let text = "![Logo](img/logo.png) ![Big](img/big.png)";
        queue_file(text);
        // GitHub's own answer for a file over 1 MB, then one that claims base64 content anyway.
        fake::queue(
            200,
            &[],
            &json!({ "type": "file", "size": 1_048_577, "encoding": "none", "content": "" })
                .to_string(),
        );
        fake::queue(
            200,
            &[],
            &json!({
                "type": "file",
                "size": 1_048_577,
                "encoding": "base64",
                "content": STANDARD.encode(LOGO),
            })
            .to_string(),
        );

        let content = load("docs/intro.md").await.unwrap();

        assert_eq!(fake::sent().len(), 3);
        assert_eq!(
            html(&content),
            render_markdown_file(text, &address("docs/intro.md")).as_str()
        );
    }

    #[tokio::test]
    async fn file_content_markdown_file_with_an_image_of_another_type_sends_no_request() {
        queue_file("![x](img/x.bmp) ![x](img/) ![x](img.png/)");

        load("docs/intro.md").await.unwrap();

        assert_eq!(fake::sent().len(), 1);
    }

    #[tokio::test]
    async fn file_content_markdown_file_with_an_image_above_the_root_sends_no_request() {
        queue_file("![x](../../x.png)");

        load("docs/intro.md").await.unwrap();

        assert_eq!(fake::sent().len(), 1);
    }

    #[tokio::test]
    async fn file_content_markdown_file_naming_one_image_twice_fetches_it_once() {
        queue_file("![a](img/logo.png) ![b](./img/logo.png) ![c](/docs/img/logo.png)");
        fake::queue(200, &[], &file_answer(LOGO));

        let content = load("docs/intro.md").await.unwrap();

        assert_eq!(fake::sent().len(), 2);
        assert_eq!(html(&content).matches("<img").count(), 3);
    }

    #[tokio::test]
    async fn file_content_markdown_file_stops_fetching_images_after_an_error_other_than_not_found()
    {
        let text = "![a](a.png) ![b](b.png) ![c](c.png)";
        queue_file(text);
        fake::queue(500, &[], r#"{"message":"Server Error"}"#);

        let content = load("docs/intro.md").await.unwrap();

        assert_eq!(
            urls()[1..],
            ["https://api.github.com/repos/o/r/contents/docs/a.png?ref=main"]
        );
        assert_eq!(
            html(&content),
            render_markdown_file(text, &address("docs/intro.md")).as_str()
        );
    }

    #[tokio::test]
    async fn file_content_markdown_file_with_an_image_answered_401_is_unauthorized() {
        queue_file("![Logo](img/logo.png)");
        fake::queue(401, &[], r#"{"message":"Bad credentials"}"#);

        assert_eq!(load("docs/intro.md").await, Err(CoreError::Unauthorized));
    }

    #[tokio::test]
    async fn file_content_of_a_file_that_is_not_markdown_fetches_no_image() {
        queue_file("![Logo](img/logo.png)");

        let content = load("docs/notes.txt").await.unwrap();

        assert_eq!(fake::sent().len(), 1);
        assert!(matches!(content, FileContent::Text { markdown: None, .. }));
    }
}
