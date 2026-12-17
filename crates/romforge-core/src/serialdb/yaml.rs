//! As much YAML as PCSX2's GameIndex and DuckStation's gamedb use: a map
//! of serials, each a block of `key: value` lines, nested maps by indent
//! and `- item` lists. Anchors, flow collections and multi-line strings
//! aren't in them, and nothing here reads them.

/// One `key:` with its value, list items and nested keys.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Node {
    pub key: String,
    pub value: Option<String>,
    pub items: Vec<String>,
    pub children: Vec<Node>,
}

impl Node {
    pub fn get(&self, key: &str) -> Option<&Node> {
        self.children.iter().find(|n| n.key == key)
    }

    /// The value of `path` (`metadata.publisher`), if any.
    pub fn value(&self, path: &str) -> Option<&str> {
        let mut node = self;
        for part in path.split('.') {
            node = node.get(part)?;
        }
        node.value.as_deref()
    }
}

/// A scalar: a quoted string (with `\"` and `\\`), or plain text up to a
/// ` #` comment.
fn scalar(s: &str) -> Option<String> {
    let s = s.trim();
    if let Some(rest) = s.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => return Some(out),
                '\\' => out.extend(chars.next()),
                c => out.push(c),
            }
        }
        return Some(out);
    }
    if let Some(rest) = s.strip_prefix('\'') {
        return Some(rest.split('\'').next().unwrap_or("").to_owned());
    }
    let s = match s.find(" #") {
        Some(i) => &s[..i],
        None => s,
    };
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

/// The top-level nodes of a document.
pub fn parse(text: &str) -> Vec<Node> {
    // The open nodes, each with its indent; the root's is -1.
    let mut stack: Vec<(i64, Node)> = vec![(-1, Node::default())];
    let close = |stack: &mut Vec<(i64, Node)>, indent: i64| {
        while stack.len() > 1 && stack.last().is_some_and(|(i, _)| *i >= indent) {
            let (_, node) = stack.pop().unwrap_or_default();
            if let Some((_, parent)) = stack.last_mut() {
                parent.children.push(node);
            }
        }
    };
    for line in text.lines() {
        let body = line.trim_start();
        if body.is_empty() || body.starts_with('#') {
            continue;
        }
        let indent = (line.len() - body.len()) as i64;
        if let Some(item) = body.strip_prefix("- ").or((body == "-").then_some("")) {
            // An item belongs to the last key above it.
            close(&mut stack, indent + 1);
            if let Some((_, node)) = stack.last_mut()
                && let Some(v) = scalar(item)
            {
                node.items.push(v);
            }
            continue;
        }
        let Some((key, rest)) = body.split_once(':') else {
            continue;
        };
        close(&mut stack, indent);
        let key = scalar(key).unwrap_or_default();
        stack.push((
            indent,
            Node {
                key,
                value: scalar(rest),
                ..Node::default()
            },
        ));
    }
    close(&mut stack, 0);
    stack.pop().map(|(_, root)| root.children).unwrap_or_default()
}
