//! HTML escaping for values that the template engine does not escape, such as
//! the urls and labels inside `link_to()` and the fallback 404 page.

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::escape;

    #[test]
    fn escapes_attribute_and_text_characters() {
        assert_eq!(escape("a&b<c>\"d\""), "a&amp;b&lt;c&gt;&quot;d&quot;");
        assert_eq!(escape("/assets/style.css"), "/assets/style.css");
    }
}
