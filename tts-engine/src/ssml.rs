//! Cuts Foliate's SSML at its `<mark>` elements. With sentence granularity,
//! each mark starts one sentence.

#[derive(Debug, PartialEq)]
pub struct Segment {
    /// Mark to report when this segment starts to play. `None` for text
    /// before the first mark.
    pub mark: Option<String>,
    pub text: String,
}

pub fn segments(ssml: &str) -> Result<Vec<Segment>, roxmltree::Error> {
    let doc = roxmltree::Document::parse(ssml)?;
    let mut out = Vec::new();
    let mut mark = None;
    let mut text = String::new();
    let mut flush = |mark: Option<String>, text: &mut String| {
        // Newlines from the book's markup must not become pauses.
        let clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
        text.clear();
        if mark.is_some() || !clean.is_empty() {
            out.push(Segment { mark, text: clean });
        }
    };
    for node in doc.descendants() {
        if node.is_element() {
            match node.tag_name().name() {
                "mark" => {
                    flush(mark.take(), &mut text);
                    mark = node.attribute("name").map(str::to_owned);
                }
                "break" => text.push(' '),
                _ => {}
            }
        } else if node.is_text() {
            text.push_str(node.text().unwrap_or_default());
        }
    }
    flush(mark, &mut text);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seg(mark: Option<&str>, text: &str) -> Segment {
        Segment {
            mark: mark.map(str::to_owned),
            text: text.to_owned(),
        }
    }

    #[test]
    fn splits_at_marks_and_keeps_nested_text() {
        let ssml = r#"<speak xmlns="http://www.w3.org/2001/10/synthesis" xml:lang="en"><mark name="0"/>One
            <emphasis>big</emphasis> dog. <mark name="1"/>Two &amp; three.</speak>"#;
        assert_eq!(
            segments(ssml).unwrap(),
            [
                seg(Some("0"), "One big dog."),
                seg(Some("1"), "Two & three.")
            ]
        );
    }

    #[test]
    fn keeps_text_before_the_first_mark() {
        let ssml = r#"<speak>tail. <mark name="3"/>Next.</speak>"#;
        assert_eq!(
            segments(ssml).unwrap(),
            [seg(None, "tail."), seg(Some("3"), "Next.")]
        );
    }

    #[test]
    fn empty_document_has_no_segments() {
        assert!(segments("<speak>  </speak>").unwrap().is_empty());
    }
}
