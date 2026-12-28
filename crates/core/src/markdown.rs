use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use percent_encoding::percent_decode_str;
use pulldown_cmark::{
    CowStr, Event, LinkType, Options, Parser, Tag, TagEnd, TextMergeStream, html,
};
use reqwest::Url;
use serde::{Serialize, Serializer};

/// HTML made from GitHub text by `render_markdown`, `render_markdown_file` or
/// `render_markdown_file_with`, the only ways to build one, so text anyone can write on an issue
/// or in a file reaches the interface as HTML only through them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderedHtml(String);

impl RenderedHtml {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Serialize for RenderedHtml {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.0)
    }
}

/// What a link or image start became, so its end is written to match.
enum Opened {
    Link,
    Image,
    Dropped,
}

/// At most this many images of one Markdown file are fetched from its repository.
const MAX_REPO_IMAGES: usize = 20;

/// The image types fetched from a repository, by extension, with the media type each is shown as.
const IMAGE_TYPES: [(&str, &str); 6] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("gif", "image/gif"),
    ("webp", "image/webp"),
    ("svg", "image/svg+xml"),
];

/// Images fetched from a file's repository, each a `data:` URL keyed by its repository path. `add`
/// is the one way in, and it builds the URL itself, so the only `src` a rendered file can hold is
/// `data:image/<one of five types>;base64,` followed by the bytes GitHub sent.
#[derive(Default)]
pub(crate) struct RepoImages {
    urls: HashMap<String, String>,
}

impl RepoImages {
    /// Keeps the image at `path`, typed by its extension. A path of no known image type is left
    /// out.
    pub(crate) fn add(&mut self, path: &str, bytes: &[u8]) {
        if let Some(media_type) = media_type(path) {
            let url = format!("data:{media_type};base64,{}", STANDARD.encode(bytes));
            self.urls.insert(path.to_owned(), url);
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.urls.is_empty()
    }

    fn get(&self, path: &str) -> Option<&str> {
        self.urls.get(path).map(String::as_str)
    }
}

fn media_type(path: &str) -> Option<&'static str> {
    let extension = Path::new(path).extension()?;
    IMAGE_TYPES
        .iter()
        .find(|(known, _)| extension.eq_ignore_ascii_case(known))
        .map(|(_, media_type)| *media_type)
}

/// Where a Markdown file lives, so a relative link in it can be resolved to a GitHub address.
#[derive(Clone, Copy, Debug)]
pub struct FileAddress<'a> {
    pub owner: &'a str,
    pub repo: &'a str,
    pub branch: &'a str,
    pub path: &'a str,
}

/// Renders GitHub Markdown to HTML that runs nothing when shown. Raw HTML is shown as text, a link
/// keeps its destination only when it is `http` or `https`, with that destination as its title so
/// hovering shows where it goes, and an image becomes a link to its source showing its alt text,
/// because the app loads no remote image. A bare `http` or `https` address in the text becomes the
/// link `<address>` would give.
pub fn render_markdown(markdown: &str) -> RenderedHtml {
    render(markdown, None, &RepoImages::default())
}

/// Renders a Markdown file as `render_markdown` does, except that a `#` link is kept as written, a
/// relative link becomes the GitHub address of the path it resolves to, never one above the
/// repository root, each heading gets a `user-content-` id a `#` link can find, and a bare address
/// stays text.
pub fn render_markdown_file(markdown: &str, file: &FileAddress<'_>) -> RenderedHtml {
    render(markdown, Some(file), &RepoImages::default())
}

/// Renders a Markdown file as `render_markdown_file` does, except that an image whose source
/// resolves to a path held in `images` is shown, from its `data:` URL.
pub(crate) fn render_markdown_file_with(
    markdown: &str,
    file: &FileAddress<'_>,
    images: &RepoImages,
) -> RenderedHtml {
    render(markdown, Some(file), images)
}

/// The repository paths of the images a Markdown file shows from its own repository, to fetch for
/// `render_markdown_file_with`: each source that is relative or starts with `/`, resolves inside
/// the repository to a file and ends in one of `IMAGE_TYPES`. Distinct, in document order, and at
/// most `MAX_REPO_IMAGES`.
pub(crate) fn repository_images(markdown: &str, file: &FileAddress<'_>) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for event in Parser::new_ext(markdown, options()) {
        let Event::Start(Tag::Image { dest_url, .. }) = event else {
            continue;
        };
        let Some(path) = image_path(&dest_url, file) else {
            continue;
        };
        if !paths.contains(&path) {
            paths.push(path);
            if paths.len() == MAX_REPO_IMAGES {
                break;
            }
        }
    }
    paths
}

/// The repository path of an image source that names a file of one of `IMAGE_TYPES` in the
/// repository, or `None`.
fn image_path(dest: &str, file: &FileAddress<'_>) -> Option<String> {
    if dest.is_empty() || dest.starts_with(['#', '?']) || dest.starts_with("//") || has_scheme(dest)
    {
        return None;
    }
    let resolved = resolve_path(dest, file.path)?;
    if resolved.folder {
        return None;
    }
    let path = resolved.path.join("/");
    media_type(&path).map(|_| path)
}

fn options() -> Options {
    Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS
}

fn render(markdown: &str, file: Option<&FileAddress<'_>>, images: &RepoImages) -> RenderedHtml {
    let mut opened = Vec::new();
    let mut in_code_block = false;
    let mut events: Vec<Event<'_>> = Vec::new();
    // The parser splits text at `&`, `[` and `]`, which an address can hold.
    for event in TextMergeStream::new(Parser::new_ext(markdown, options())) {
        let kept = match event {
            Event::Text(text) if file.is_none() && opened.is_empty() && !in_code_block => {
                push_text_with_links(&mut events, text);
                None
            }
            Event::Start(Tag::CodeBlock(kind)) => {
                in_code_block = true;
                Some(Event::Start(Tag::CodeBlock(kind)))
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code_block = false;
                Some(Event::End(TagEnd::CodeBlock))
            }
            Event::Html(text) | Event::InlineHtml(text) => Some(Event::Text(text)),
            Event::Start(Tag::HtmlBlock) => Some(Event::Start(Tag::Paragraph)),
            Event::End(TagEnd::HtmlBlock) => Some(Event::End(TagEnd::Paragraph)),
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                id,
                ..
            }) => open(&mut opened, file, link_type, dest_url, id),
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                id,
                ..
            }) => match file
                .and_then(|file| image_path(&dest_url, file))
                .and_then(|path| images.get(&path))
            {
                Some(data_url) => {
                    opened.push(Opened::Image);
                    // The author's title is dropped, as a link's is.
                    Some(Event::Start(Tag::Image {
                        link_type,
                        dest_url: data_url.to_owned().into(),
                        title: CowStr::Borrowed(""),
                        id,
                    }))
                }
                None => open(&mut opened, file, link_type, dest_url, id),
            },
            Event::End(TagEnd::Link | TagEnd::Image) => match opened.pop() {
                Some(Opened::Link) => Some(Event::End(TagEnd::Link)),
                Some(Opened::Image) => Some(Event::End(TagEnd::Image)),
                _ => None,
            },
            event => Some(event),
        };
        events.extend(kept);
    }
    let events = if file.is_some() {
        with_heading_ids(events)
    } else {
        events
    };
    let mut out = String::with_capacity(markdown.len() * 3 / 2);
    html::push_html(&mut out, events.into_iter());
    RenderedHtml(out)
}

/// Pushes a card's text with each address `bare_addresses` finds in it as a link to itself.
fn push_text_with_links<'a>(events: &mut Vec<Event<'a>>, text: CowStr<'a>) {
    let mut written = 0;
    for range in bare_addresses(&text) {
        if written < range.start {
            events.push(Event::Text(text[written..range.start].to_owned().into()));
        }
        written = range.end;
        let address = CowStr::from(text[range].to_owned());
        events.push(Event::Start(Tag::Link {
            link_type: LinkType::Autolink,
            dest_url: address.clone(),
            title: address.clone(),
            id: CowStr::Borrowed(""),
        }));
        events.push(Event::Text(address));
        events.push(Event::End(TagEnd::Link));
    }
    if written == 0 {
        events.push(Event::Text(text));
    } else if written < text.len() {
        events.push(Event::Text(text[written..].to_owned().into()));
    }
}

/// Where each bare `http` or `https` address in `text` lies, in order. As in the GFM spec, one
/// starts only at the start of the text or after whitespace, `*`, `_`, `~` or `(`.
fn bare_addresses(text: &str) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    // Each search starts where the last one ended, so a long text is read once.
    let mut from = 0;
    while let Some(at) = text[from..].find("://") {
        let before = &text[from..from + at];
        let rest = from + at + "://".len();
        let start = match before
            .char_indices()
            .rfind(|(_, c)| c.is_whitespace() || matches!(c, '*' | '_' | '~' | '('))
        {
            Some((index, c)) => Some(from + index + c.len_utf8()),
            None => (from == 0).then_some(0),
        };
        from = rest;
        if let Some(start) = start.filter(|start| is_web_address(&text[*start..rest])) {
            let end = rest + address_len(&text[rest..]);
            if end > rest {
                found.push(start..end);
                from = end;
            }
        }
    }
    found
}

/// How much of `rest`, the text after an address's `://`, belongs to the address: up to whitespace
/// or `<`, less trailing punctuation and any trailing `)` or `]` with no opening bracket
/// of its own.
fn address_len(rest: &str) -> usize {
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '<')
        .unwrap_or(rest.len());
    let mut address = &rest[..end];
    let unmatched = |open: char, close: char| {
        let opening = address.matches(open).count();
        address.matches(close).count().saturating_sub(opening)
    };
    let mut round = unmatched('(', ')');
    let mut square = unmatched('[', ']');
    while let Some(last) = address.chars().next_back() {
        match last {
            '?' | '!' | '.' | ',' | ':' | ';' | '*' | '_' | '~' | '\'' | '"' => {}
            ')' if round > 0 => round -= 1,
            ']' if square > 0 => square -= 1,
            _ => break,
        }
        address = &address[..address.len() - last.len_utf8()];
    }
    address.len()
}

fn open<'a>(
    opened: &mut Vec<Opened>,
    file: Option<&FileAddress<'_>>,
    link_type: LinkType,
    dest_url: CowStr<'a>,
    id: CowStr<'a>,
) -> Option<Event<'a>> {
    // A link or image inside a kept link stays its text, since a link cannot hold a link.
    let inside_a_link = opened.iter().any(|link| matches!(link, Opened::Link));
    match kept_destination(dest_url, file)
        .filter(|_| !inside_a_link && link_type != LinkType::Email)
    {
        Some(dest_url) => {
            opened.push(Opened::Link);
            // The title is the kept address, never the author's own, so the hover cannot show another.
            Some(Event::Start(Tag::Link {
                link_type,
                title: dest_url.clone(),
                dest_url,
                id,
            }))
        }
        None => {
            opened.push(Opened::Dropped);
            None
        }
    }
}

/// The destination a link keeps, or `None` when it is dropped. A card keeps web addresses alone;
/// a file also keeps a `#` destination and turns a relative path into its GitHub address.
fn kept_destination<'a>(dest: CowStr<'a>, file: Option<&FileAddress<'_>>) -> Option<CowStr<'a>> {
    if is_web_address(&dest) {
        return Some(dest);
    }
    let file = file?;
    if dest.starts_with('#') {
        return Some(dest);
    }
    if dest.is_empty() || dest.starts_with("//") || has_scheme(&dest) {
        return None;
    }
    resolve(&dest, file).map(CowStr::from)
}

fn is_web_address(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    url.starts_with("https://") || url.starts_with("http://")
}

/// Whether the destination starts with a URL scheme, such as `javascript:` or `ftp:`.
fn has_scheme(dest: &str) -> bool {
    let Some((scheme, _)) = dest.split_once(':') else {
        return false;
    };
    let mut chars = scheme.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

/// The GitHub address of the path a relative destination names from the file's folder, or from
/// the repository root when it starts with `/`. `None` when it climbs above the root or a segment
/// does not decode to a plain name. Each segment is decoded before `..` is applied, so `%2e%2e`
/// climbs no further than `..`.
fn resolve(dest: &str, file: &FileAddress<'_>) -> Option<String> {
    let Resolved {
        path,
        folder,
        fragment,
    } = resolve_path(dest, file.path)?;
    let mut url = Url::parse("https://github.com").expect("GitHub's address parses");
    url.path_segments_mut()
        .expect("GitHub's address has a path")
        .clear()
        .extend([file.owner, file.repo, if folder { "tree" } else { "blob" }])
        .extend(file.branch.split('/'))
        .extend(&path);
    url.set_fragment(fragment);
    Some(url.into())
}

/// A relative destination resolved against a file: the repository path it names, as decoded
/// segments, whether that is a folder, and its fragment.
struct Resolved<'d> {
    path: Vec<String>,
    folder: bool,
    fragment: Option<&'d str>,
}

/// Resolves a relative destination as `resolve` describes, from the file at `file_path`.
fn resolve_path<'d>(dest: &'d str, file_path: &str) -> Option<Resolved<'d>> {
    let (rest, fragment) = match dest.split_once('#') {
        Some((rest, fragment)) => (rest, Some(fragment)),
        None => (dest, None),
    };
    let rest = rest.split_once('?').map_or(rest, |(path, _)| path);
    let mut path: Vec<String> = file_path.split('/').map(str::to_owned).collect();
    let mut folder = false;
    if !rest.is_empty() {
        // The file's own name goes; an empty path names the file itself.
        path.pop();
        if rest.starts_with('/') {
            path.clear();
        }
        let mut last = "";
        for segment in rest.split('/') {
            let decoded = percent_decode_str(segment).decode_utf8().ok()?;
            if decoded.contains(['/', '\\']) {
                return None;
            }
            match decoded.as_ref() {
                "" | "." => {}
                ".." => {
                    path.pop()?;
                }
                name => path.push(name.to_owned()),
            }
            last = segment;
        }
        let last = percent_decode_str(last).decode_utf8().ok()?;
        folder = rest.ends_with('/') || matches!(last.as_ref(), "." | "..");
    }
    folder |= path.is_empty();
    Some(Resolved {
        path,
        folder,
        fragment,
    })
}

/// Gives every heading an id from its text, as GitHub does for a file: `user-content-` and the
/// slug, with `-1`, `-2` and on for a slug already used in the file.
fn with_heading_ids(mut events: Vec<Event<'_>>) -> Vec<Event<'_>> {
    let mut used = HashSet::new();
    for start in 0..events.len() {
        if !matches!(events[start], Event::Start(Tag::Heading { id: None, .. })) {
            continue;
        }
        let mut text = String::new();
        for event in &events[start + 1..] {
            match event {
                Event::End(TagEnd::Heading(_)) => break,
                Event::Text(part) | Event::Code(part) => text.push_str(part),
                _ => {}
            }
        }
        let slug = slug(&text);
        let mut unique = slug.clone();
        let mut number = 0;
        while used.contains(&unique) {
            number += 1;
            unique = format!("{slug}-{number}");
        }
        used.insert(unique.clone());
        if let Event::Start(Tag::Heading { id, .. }) = &mut events[start] {
            *id = Some(format!("user-content-{unique}").into());
        }
    }
    events
}

/// Lowercase letters, digits, `-` and `_` kept, a space made `-`, every other character dropped.
fn slug(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}
