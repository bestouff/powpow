use pulldown_cmark::{Event, Options, Parser, Tag, html};

pub const IMAGE_PROMPT_BYTES: usize = 512 * 1024;
/// Inline images must be strictly smaller than this limit.
pub const MAX_IMAGE_BYTES: usize = 1024 * 1024;

/// Render CMS and editor Markdown with the same formatting and sanitization.
/// Stored image paths are independent of the reverse proxy's mount point.
pub fn render(body: &str, prefix: &str) -> String {
    let parser = Parser::new_ext(body, Options::all()).map(|event| match event {
        Event::Start(Tag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) if dest_url.starts_with("/content-images/") => Event::Start(Tag::Image {
            link_type,
            dest_url: format!("{prefix}{dest_url}").into(),
            title,
            id,
        }),
        other => other,
    });
    let mut output = String::new();
    html::push_html(&mut output, parser);
    ammonia::Builder::default()
        .add_tag_attributes("a", &["target"])
        .set_tag_attribute_value("a", "target", "_blank")
        .link_rel(Some("noopener noreferrer"))
        .clean(&output)
        .to_string()
}
