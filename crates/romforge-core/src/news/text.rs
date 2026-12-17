//! Feed text is often HTML: its words as plain text, and its first
//! picture.

/// The longest summary kept, in characters.
pub(super) const SUMMARY_MAX: usize = 220;

/// `html` as plain text: tags dropped, entities read, runs of white space
/// made one space.
pub(super) fn plain(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        out.push(' ');
        rest = rest[i..].find('>').map_or("", |j| &rest[i + j + 1..]);
    }
    out.push_str(rest);
    let text = entities(&out);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// HTML's character references read: the numbered ones and the named ones
/// feeds use. One it doesn't know stays as written.
fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest[1..]
            .char_indices()
            .take(11)
            .find(|(_, c)| *c == ';')
            .map(|(e, _)| e + 1);
        let read = end.and_then(|e| entity(&rest[1..e]).map(|c| (c, e)));
        match read {
            Some((c, e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(n) = name.strip_prefix('#') {
        let code = match n.strip_prefix(['x', 'X']) {
            Some(h) => u32::from_str_radix(h, 16).ok()?,
            None => n.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "hellip" => '…',
        "mdash" => '—',
        "ndash" => '–',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "eacute" => 'é',
        "trade" => '™',
        "copy" => '©',
        "reg" => '®',
        _ => return None,
    })
}

/// `text` cut to at most [`SUMMARY_MAX`] characters at a word, with "…"
/// when cut.
pub(super) fn summary(text: &str) -> String {
    if text.chars().count() <= SUMMARY_MAX {
        return text.to_owned();
    }
    let cut: String = text.chars().take(SUMMARY_MAX).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a);
    format!("{}…", cut.trim_end_matches([',', '.', ';', ':', ' ']))
}

/// The `src` of the first `<img>` in `html`.
pub(super) fn first_img(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let at = lower.find("<img")?;
    let tag_end = lower[at..].find('>').map_or(lower.len(), |e| at + e);
    let tag = &html[at..tag_end];
    let src = tag.to_ascii_lowercase().find(" src=")? + 5;
    let quote = tag[src..].chars().next()?;
    let value = if quote == '"' || quote == '\'' {
        let v = &tag[src + 1..];
        &v[..v.find(quote)?]
    } else {
        tag[src..].split_whitespace().next()?
    };
    Some(entities(value))
}
