use pulldown_cmark::{CowStr, Event, LinkType, Options, Parser, Tag, TagEnd, html};
use serde::{Serialize, Serializer};

/// HTML made from GitHub text by `render_markdown`, the only way to build one, so text anyone can
/// write on an issue reaches the interface as HTML only through it.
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

/// Renders GitHub Markdown to HTML that runs nothing when shown. Raw HTML is shown as text, a link
/// keeps its destination only when it is `http` or `https`, and an image becomes a link to its
/// source showing its alt text, because the app loads no remote image.
pub fn render_markdown(markdown: &str) -> RenderedHtml {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut opened = Vec::new();
    let events = Parser::new_ext(markdown, options).filter_map(|event| match event {
        Event::Html(text) | Event::InlineHtml(text) => Some(Event::Text(text)),
        Event::Start(Tag::HtmlBlock) => Some(Event::Start(Tag::Paragraph)),
        Event::End(TagEnd::HtmlBlock) => Some(Event::End(TagEnd::Paragraph)),
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => open(&mut opened, link_type, dest_url, title, id),
        // An image inside a kept link stays its alt text, since a link cannot hold a link.
        Event::Start(Tag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) => {
            if opened.iter().any(|link| matches!(link, Opened::Link)) {
                opened.push(Opened::Dropped);
                None
            } else {
                open(&mut opened, link_type, dest_url, title, id)
            }
        }
        Event::End(TagEnd::Link | TagEnd::Image) => match opened.pop() {
            Some(Opened::Link) => Some(Event::End(TagEnd::Link)),
            _ => None,
        },
        event => Some(event),
    });
    let mut out = String::with_capacity(markdown.len() * 3 / 2);
    html::push_html(&mut out, events);
    RenderedHtml(out)
}

fn open<'a>(
    opened: &mut Vec<Opened>,
    link_type: LinkType,
    dest_url: CowStr<'a>,
    title: CowStr<'a>,
    id: CowStr<'a>,
) -> Option<Event<'a>> {
    if is_web_address(&dest_url) {
        opened.push(Opened::Link);
        Some(Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }))
    } else {
        opened.push(Opened::Dropped);
        None
    }
}

fn is_web_address(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    url.starts_with("https://") || url.starts_with("http://")
}
