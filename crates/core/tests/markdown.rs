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
