//! A feed's items, RSS 2.0 or Atom: title, link, date, summary and
//! picture. Links and pictures off the feed's domain are dropped.

use quick_xml::XmlVersion;
use quick_xml::events::{BytesStart, Event};

use super::{Feed, Item, date, text};
use crate::Error;

/// What one `<item>` or `<entry>` gave, before it is checked.
#[derive(Default)]
struct Raw {
    title: String,
    link: Option<String>,
    guid: Option<String>,
    date: Option<i64>,
    updated: Option<i64>,
    summary: String,
    content: String,
    image: Option<String>,
}

fn xml_err(feed: &Feed, e: impl std::fmt::Display) -> Error {
    Error::Http(format!("{}: not a feed it can read ({e})", feed.name))
}

fn attr(e: &BytesStart, name: &str) -> Option<String> {
    e.attributes()
        .flatten()
        .find(|a| a.key.local_name().as_ref() == name)
        .and_then(|a| {
            a.normalized_value(XmlVersion::Implicit1_0)
                .ok()
                .map(|v| v.trim().to_owned())
        })
}

fn is_image(e: &BytesStart) -> bool {
    attr(e, "medium").is_some_and(|m| m == "image")
        || attr(e, "type").is_some_and(|t| t.starts_with("image/"))
}

/// `link` read against the feed's site, as https, kept only when it is on
/// the feed's domain (or, for a picture, WordPress's picture service).
fn checked(feed: &Feed, link: &str, picture: bool) -> Option<String> {
    let link = link.trim();
    // The browser opens only https links: an http one is asked for as https.
    let full = if link.starts_with("https://") {
        link.to_owned()
    } else if let Some(rest) = link.strip_prefix("http://") {
        format!("https://{rest}")
    } else if let Some(rest) = link.strip_prefix("//") {
        format!("https://{rest}")
    } else if link.starts_with('/') {
        format!("{}{}", feed.site.trim_end_matches('/'), link)
    } else {
        return None;
    };
    if crate::fetch::has_userinfo(&full) {
        return None;
    }
    let host = crate::fetch::host_name(&full).to_ascii_lowercase();
    let ok =
        crate::fetch::on_domain(&host, feed.domain) || (picture && crate::fetch::on_domain(&host, "wp.com"));
    ok.then_some(full)
}

fn item(feed: &Feed, raw: Raw) -> Option<Item> {
    let title = text::plain(&raw.title);
    let link = raw.link.or(raw.guid)?;
    let link = checked(feed, &link, false)?;
    if title.is_empty() {
        return None;
    }
    let body = if raw.summary.trim().is_empty() {
        &raw.content
    } else {
        &raw.summary
    };
    let image = raw
        .image
        .or_else(|| text::first_img(&raw.summary))
        .or_else(|| text::first_img(&raw.content))
        .and_then(|i| checked(feed, &i, true));
    Some(Item {
        feed: feed.id.to_owned(),
        title,
        link,
        published: raw.date.or(raw.updated).unwrap_or(0),
        summary: text::summary(&text::plain(body)),
        image_url: image,
        image: None,
    })
}

/// The items of `feed`'s answer `bytes`, as the feed lists them.
pub fn parse(feed: &Feed, bytes: &[u8]) -> Result<Vec<Item>, Error> {
    let mut reader = quick_xml::Reader::from_reader(bytes);
    let mut buf = Vec::new();
    let mut out = Vec::new();
    // The open elements below the item: [0] is the field being read.
    let mut path: Vec<String> = Vec::new();
    let mut raw: Option<Raw> = None;
    let mut text = String::new();
    let mut saw_feed = false;
    loop {
        let event = reader.read_event_into(&mut buf).map_err(|e| xml_err(feed, e))?;
        match &event {
            Event::Start(e) | Event::Empty(e) => {
                let tag = e.local_name().as_ref().to_owned();
                let empty = matches!(event, Event::Empty(_));
                match (&mut raw, tag.as_str()) {
                    (None, "rss" | "feed" | "RDF") => saw_feed = true,
                    (None, "item" | "entry") if !empty => {
                        raw = Some(Raw::default());
                        path.clear();
                    }
                    (Some(r), _) => {
                        match tag.as_str() {
                            // Atom: the page is the "alternate" link.
                            "link" if attr(e, "href").is_some() => match attr(e, "rel").as_deref() {
                                None | Some("alternate") => {
                                    r.link = r.link.take().or_else(|| attr(e, "href"))
                                }
                                Some("enclosure") if is_image(e) => {
                                    r.image = r.image.take().or_else(|| attr(e, "href"));
                                }
                                _ => {}
                            },
                            "thumbnail" => r.image = r.image.take().or_else(|| attr(e, "url")),
                            "content" | "enclosure" if is_image(e) => {
                                r.image = r.image.take().or_else(|| attr(e, "url"));
                            }
                            _ => {}
                        }
                        if path.is_empty() {
                            text.clear();
                        }
                        if !empty {
                            path.push(tag);
                        }
                    }
                    _ => {}
                }
            }
            Event::Text(t) if raw.is_some() => text.push_str(&t.xml_content(XmlVersion::Implicit1_0)),
            Event::CData(t) if raw.is_some() => text.push_str(t.as_ref()),
            Event::GeneralRef(r) if raw.is_some() => {
                if let Ok(Some(c)) = r.resolve_char_ref() {
                    text.push(c);
                } else if let Some(s) = quick_xml::escape::resolve_predefined_entity(r) {
                    text.push_str(s);
                }
            }
            Event::End(_) => match path.pop() {
                Some(field) if path.is_empty() => {
                    let value = std::mem::take(&mut text);
                    if let Some(r) = raw.as_mut() {
                        match field.as_str() {
                            "title" => r.title = value,
                            "link" if !value.trim().is_empty() => r.link = Some(value.trim().to_owned()),
                            "guid" | "id" => r.guid = Some(value.trim().to_owned()),
                            "pubDate" | "published" | "date" => {
                                r.date = r.date.or_else(|| date::parse(&value))
                            }
                            "updated" => r.updated = date::parse(&value),
                            "description" | "summary" => r.summary = value,
                            "encoded" | "content" => r.content = value,
                            _ => {}
                        }
                    }
                }
                Some(_) => {}
                None => {
                    if let Some(r) = raw.take() {
                        out.extend(item(feed, r));
                    }
                }
            },
            Event::Eof => break,
            _ => {}
        }
        buf.clear();
    }
    if !saw_feed {
        return Err(xml_err(feed, "no <rss> or <feed>"));
    }
    Ok(out)
}
