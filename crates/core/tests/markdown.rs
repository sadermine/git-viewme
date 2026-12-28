use git_viewme_core::{FileAddress, render_markdown, render_markdown_file};

fn html(markdown: &str) -> String {
    render_markdown(markdown).as_str().to_owned()
}

/// Renders as the file `docs/guide/intro.md` of `o/r` on `main`.
fn file_html(markdown: &str) -> String {
    let file = FileAddress {
        owner: "o",
        repo: "r",
        branch: "main",
        path: "docs/guide/intro.md",
    };
    render_markdown_file(markdown, &file).as_str().to_owned()
}

#[test]
fn render_markdown_drops_a_raw_script_element_and_event_handler_attributes() {
    let out = html(
        "Hi <script>alert(1)</script>\n\n<img src=x onerror=alert(1)>\n\n<div onclick=\"alert(1)\">x</div>",
    );
    assert!(!out.contains("<script"), "{out}");
    assert!(!out.contains("<img"), "{out}");
    assert!(!out.contains("<div"), "{out}");
    assert!(out.contains("&lt;script&gt;"), "{out}");
    assert!(out.contains("&lt;img src=x onerror=alert(1)&gt;"), "{out}");
}

#[test]
fn render_markdown_link_with_a_javascript_destination_keeps_its_text_and_no_link() {
    let out =
        html("[click me](javascript:alert(1)) and [mail](mailto:a@b.c) and <javascript:alert(2)>");
    assert!(!out.contains("<a"), "{out}");
    assert!(!out.contains("javascript:alert(1)"), "{out}");
    assert!(out.contains("click me"), "{out}");
    assert!(out.contains("mail"), "{out}");
}

#[test]
fn render_markdown_link_with_a_non_web_destination_keeps_its_text_and_no_link() {
    assert_eq!(html("[x](file:///C:/Windows)"), "<p>x</p>\n");
}

#[test]
fn render_markdown_keeps_a_web_link() {
    assert_eq!(
        html("[the card](https://github.com/o/r/issues/6)"),
        "<p><a href=\"https://github.com/o/r/issues/6\" title=\"https://github.com/o/r/issues/6\">the card</a></p>\n"
    );
}

#[test]
fn render_markdown_link_title_is_its_address_not_the_authors_title() {
    assert_eq!(
        html("[docs](https://docs.rs/serde \"https://github.com/\")"),
        "<p><a href=\"https://docs.rs/serde\" title=\"https://docs.rs/serde\">docs</a></p>\n"
    );
}

#[test]
fn render_markdown_image_becomes_a_link_to_its_source() {
    assert_eq!(
        html("![a chart](https://example.com/chart.png)"),
        "<p><a href=\"https://example.com/chart.png\" title=\"https://example.com/chart.png\">a chart</a></p>\n"
    );
    let inside_a_link = html("[![badge](https://example.com/b.svg)](https://github.com/o/r)");
    assert_eq!(
        inside_a_link,
        "<p><a href=\"https://github.com/o/r\" title=\"https://github.com/o/r\">badge</a></p>\n"
    );
    let link_in_alt_text = html("![[x](https://a.com)](https://b.com)");
    assert_eq!(
        link_in_alt_text,
        "<p><a href=\"https://b.com\" title=\"https://b.com\">x</a></p>\n"
    );
    let not_a_web_address = html("![x](data:image/png;base64,AAAA)");
    assert_eq!(not_a_web_address, "<p>x</p>\n");
}

#[test]
fn render_markdown_renders_a_heading_a_list_and_a_code_block() {
    let out = html(
        "# Title\n\n- one\n- ~~two~~\n\n```\nlet x = 1 < 2;\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n",
    );
    assert!(out.contains("<h1>Title</h1>"), "{out}");
    assert!(out.contains("<li>one</li>"), "{out}");
    assert!(out.contains("<del>two</del>"), "{out}");
    assert!(
        out.contains("<pre><code>let x = 1 &lt; 2;\n</code></pre>"),
        "{out}"
    );
    assert!(out.contains("<table>"), "{out}");
}

#[test]
fn render_markdown_file_link_to_a_sibling_file_is_its_github_address() {
    assert_eq!(
        file_html("[a](setup.md)"),
        "<p><a href=\"https://github.com/o/r/blob/main/docs/guide/setup.md\" title=\"https://github.com/o/r/blob/main/docs/guide/setup.md\">a</a></p>
"
    );
}

#[test]
fn render_markdown_file_link_up_a_folder_and_from_the_root_resolve() {
    assert_eq!(
        file_html("[a](../api.md)"),
        "<p><a href=\"https://github.com/o/r/blob/main/docs/api.md\" title=\"https://github.com/o/r/blob/main/docs/api.md\">a</a></p>
"
    );
    assert_eq!(
        file_html("[a](/README.md)"),
        "<p><a href=\"https://github.com/o/r/blob/main/README.md\" title=\"https://github.com/o/r/blob/main/README.md\">a</a></p>
"
    );
}

#[test]
fn render_markdown_file_link_above_the_root_keeps_its_text_and_no_link() {
    assert_eq!(
        file_html("[a](../../../x.md)"),
        "<p>a</p>
"
    );
    assert_eq!(
        file_html("[a](%2e%2e/%2e%2e/%2e%2e/x.md)"),
        "<p>a</p>
"
    );
}

#[test]
fn render_markdown_file_heading_link_keeps_its_fragment_and_the_heading_gets_an_id() {
    assert_eq!(
        file_html("[a](#install)"),
        "<p><a href=\"#install\" title=\"#install\">a</a></p>
"
    );
    assert_eq!(
        file_html("## Install"),
        "<h2 id=\"user-content-install\">Install</h2>
"
    );
}

#[test]
fn render_markdown_file_repeated_heading_gets_a_numbered_id() {
    let out = file_html(
        "## Install

## Install
",
    );
    assert!(
        out.contains("<h2 id=\"user-content-install\">Install</h2>"),
        "{out}"
    );
    assert!(
        out.contains("<h2 id=\"user-content-install-1\">Install</h2>"),
        "{out}"
    );
}

#[test]
fn render_markdown_file_link_with_another_scheme_keeps_its_text_and_no_link() {
    for markdown in [
        "[a](javascript:alert(1))",
        "[a](ftp://x/y)",
        "[a](//x/y)",
        "<a@b.com>",
    ] {
        let out = file_html(markdown);
        assert!(!out.contains("<a"), "{markdown}: {out}");
        assert!(out.contains('a'), "{markdown}: {out}");
    }
}

#[test]
fn render_markdown_file_link_to_a_folder_is_a_tree_address() {
    assert_eq!(
        file_html("[a](../)"),
        "<p><a href=\"https://github.com/o/r/tree/main/docs\" title=\"https://github.com/o/r/tree/main/docs\">a</a></p>
"
    );
}

#[test]
fn render_markdown_file_link_encodes_each_segment() {
    assert_eq!(
        file_html("[a](my%20file.md)"),
        "<p><a href=\"https://github.com/o/r/blob/main/docs/guide/my%20file.md\" title=\"https://github.com/o/r/blob/main/docs/guide/my%20file.md\">a</a></p>
"
    );
}

#[test]
fn render_markdown_a_card_keeps_no_relative_link_and_no_heading_id() {
    assert_eq!(
        html("[a](setup.md)"),
        "<p>a</p>
"
    );
    assert_eq!(
        html("[a](#install)"),
        "<p>a</p>
"
    );
    assert_eq!(
        html("## Install"),
        "<h2>Install</h2>
"
    );
}

#[test]
fn render_markdown_bare_web_address_is_the_same_link_as_a_written_one() {
    let bare = html("see https://github.com/o/r/pull/1 now");
    assert_eq!(
        bare,
        html("see [https://github.com/o/r/pull/1](https://github.com/o/r/pull/1) now")
    );
    assert_eq!(
        bare,
        "<p>see <a href=\"https://github.com/o/r/pull/1\" title=\"https://github.com/o/r/pull/1\">https://github.com/o/r/pull/1</a> now</p>\n"
    );
}

#[test]
fn render_markdown_each_bare_address_in_a_text_is_a_link() {
    assert_eq!(
        html("HTTP://a.com, https://b.com"),
        "<p><a href=\"HTTP://a.com\" title=\"HTTP://a.com\">HTTP://a.com</a>, <a href=\"https://b.com\" title=\"https://b.com\">https://b.com</a></p>\n"
    );
}

#[test]
fn render_markdown_bare_address_that_is_not_http_or_https_stays_text() {
    for markdown in [
        "ftp://example.com/x",
        "javascript:alert(1)",
        "ftp://https://c.com",
        "javascript:https://c.com",
        "xhttps://c.com",
        "https://",
        "https://...",
    ] {
        assert_eq!(html(markdown), format!("<p>{markdown}</p>\n"));
    }
}

#[test]
fn render_markdown_bare_address_in_code_stays_text() {
    assert_eq!(
        html("`https://example.com`"),
        "<p><code>https://example.com</code></p>\n"
    );
    for markdown in ["```\nhttps://example.com\n```", "    https://example.com\n"] {
        let out = html(markdown);
        assert!(!out.contains("<a"), "{out}");
        assert!(out.contains("https://example.com"), "{out}");
    }
    let after_a_block = html("```\nx\n```\n\nhttps://example.com");
    assert!(after_a_block.contains("<a "), "{after_a_block}");
}

#[test]
fn render_markdown_bare_address_ends_before_trailing_punctuation() {
    assert_eq!(
        html("(see https://example.com/a)."),
        "<p>(see <a href=\"https://example.com/a\" title=\"https://example.com/a\">https://example.com/a</a>).</p>\n"
    );
    assert_eq!(
        html("(https://en.wikipedia.org/wiki/Rust_(language))"),
        "<p>(<a href=\"https://en.wikipedia.org/wiki/Rust_(language)\" title=\"https://en.wikipedia.org/wiki/Rust_(language)\">https://en.wikipedia.org/wiki/Rust_(language)</a>)</p>\n"
    );
    assert_eq!(
        html("(see https://example.com/a);"),
        "<p>(see <a href=\"https://example.com/a\" title=\"https://example.com/a\">https://example.com/a</a>);</p>\n"
    );
}

#[test]
fn render_markdown_bare_address_ends_before_an_unmatched_square_bracket() {
    assert_eq!(
        html("[see https://example.com/a]"),
        "<p>[see <a href=\"https://example.com/a\" title=\"https://example.com/a\">https://example.com/a</a>]</p>\n"
    );
    assert_eq!(
        html("[(see https://example.com/a?z=[3])]."),
        html("[(see <https://example.com/a?z=[3]>)].")
    );
}

#[test]
fn render_markdown_bare_address_ends_at_a_less_than_sign() {
    assert_eq!(
        html("https://example.com/a<b"),
        "<p><a href=\"https://example.com/a\" title=\"https://example.com/a\">https://example.com/a</a>&lt;b</p>\n"
    );
}

#[test]
fn render_markdown_address_already_in_a_link_is_one_link() {
    assert_eq!(
        html("[text](https://example.com)"),
        "<p><a href=\"https://example.com\" title=\"https://example.com\">text</a></p>\n"
    );
    assert_eq!(
        html("<https://example.com>"),
        "<p><a href=\"https://example.com\" title=\"https://example.com\">https://example.com</a></p>\n"
    );
}

#[test]
fn render_markdown_bare_address_with_a_query_is_one_link() {
    assert_eq!(
        html("https://example.com/a?x=1&y=2&amp;z=[3]"),
        html("<https://example.com/a?x=1&y=2&z=[3]>")
    );
}

#[test]
fn render_markdown_bare_address_in_a_dropped_link_or_raw_html_stays_text() {
    for (markdown, address) in [
        ("[https://a.com](javascript:x)", "https://a.com"),
        ("![https://b.com](data:x)", "https://b.com"),
        ("<a href=\"https://x.com\">y</a>", "https://x.com"),
        ("z <!-- https://c.com --> z", "https://c.com"),
        ("<!-- https://d.com -->", "https://d.com"),
    ] {
        let out = html(markdown);
        assert!(!out.contains("<a"), "{markdown}: {out}");
        assert!(out.contains(address), "{markdown}: {out}");
    }
}

#[test]
fn render_markdown_file_bare_address_stays_text() {
    assert_eq!(
        file_html("see https://example.com"),
        "<p>see https://example.com</p>\n"
    );
}
