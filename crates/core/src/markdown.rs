use std::collections::HashSet;

use percent_encoding::percent_decode_str;
use pulldown_cmark::{CowStr, Event, LinkType, Options, Parser, Tag, TagEnd, html};
use reqwest::Url;
use serde::{Serialize, Serializer};

/// HTML made from GitHub text by `render_markdown` or `render_markdown_file`, the only ways to
/// build one, so text anyone can write on an issue or in a file reaches the interface as HTML only
/// through them.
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
    Dropped,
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
/// because the app loads no remote image.
pub fn render_markdown(markdown: &str) -> RenderedHtml {
    render(markdown, None)
}

/// Renders a Markdown file as `render_markdown` does, except that a `#` link is kept as written, a
/// relative link becomes the GitHub address of the path it resolves to, never one above the
/// repository root, and each heading gets a `user-content-` id a `#` link can find.
pub fn render_markdown_file(markdown: &str, file: &FileAddress<'_>) -> RenderedHtml {
    render(markdown, Some(file))
}

fn render(markdown: &str, file: Option<&FileAddress<'_>>) -> RenderedHtml {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut opened = Vec::new();
    let events: Vec<Event<'_>> = Parser::new_ext(markdown, options)
        .filter_map(|event| match event {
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
            }) => open(&mut opened, file, link_type, dest_url, id),
            Event::End(TagEnd::Link | TagEnd::Image) => match opened.pop() {
                Some(Opened::Link) => Some(Event::End(TagEnd::Link)),
                _ => None,
            },
            event => Some(event),
        })
        .collect();
    let events = if file.is_some() {
        with_heading_ids(events)
    } else {
        events
    };
    let mut out = String::with_capacity(markdown.len() * 3 / 2);
    html::push_html(&mut out, events.into_iter());
    RenderedHtml(out)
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
    let (rest, fragment) = match dest.split_once('#') {
        Some((rest, fragment)) => (rest, Some(fragment)),
        None => (dest, None),
    };
    let rest = rest.split_once('?').map_or(rest, |(path, _)| path);
    let mut path: Vec<String> = file.path.split('/').map(str::to_owned).collect();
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
