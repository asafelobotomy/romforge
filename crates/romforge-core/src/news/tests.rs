use super::*;

fn feed(id: &str) -> &'static Feed {
    by_id(id).unwrap()
}

const RSS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/" xmlns:content="http://purl.org/rss/1.0/modules/content/">
<channel><title>Time Extension | Latest Updates</title><link>https://www.timeextension.com/</link>
<image><url>https://www.timeextension.com/logo.png</url><title>logo</title></image>
<item>
  <title>Review: Polymega Remix &amp; More</title>
  <link>https://www.timeextension.com/reviews/polymega-remix</link>
  <pubDate>Wed, 16 Dec 2026 17:00:00 GMT</pubDate>
  <description><![CDATA[<p>Modular <b>emulation</b> goes&nbsp;PC &#8211; portable.</p>]]></description>
  <media:thumbnail url="https://images.timeextension.com/small.jpg" width="150" height="84"/>
  <media:content url="https://images.timeextension.com/large.jpg" medium="image"/>
</item>
<item>
  <title>Off-site link</title>
  <link>https://evil.example/timeextension.com</link>
  <pubDate>Wed, 16 Dec 2026 16:00:00 GMT</pubDate>
</item>
<item>
  <title>Picture in the text</title>
  <link>/news/2026/12/picture</link>
  <pubDate>Tue, 15 Dec 2026 17:00:00 -0800</pubDate>
  <content:encoded><![CDATA[<img class="x" src='https://images.timeextension.com/p.jpg?a=1&amp;b=2'> Words]]></content:encoded>
</item>
</channel></rss>"#;

#[test]
fn reads_rss_items_and_drops_links_off_the_domain() {
    let items = parse(feed("time-extension"), RSS.as_bytes()).unwrap();
    assert_eq!(items.len(), 2, "{items:?}");
    let a = &items[0];
    assert_eq!(a.title, "Review: Polymega Remix & More");
    assert_eq!(a.link, "https://www.timeextension.com/reviews/polymega-remix");
    assert_eq!(a.published, 1_797_440_400);
    assert_eq!(a.summary, "Modular emulation goes PC – portable.");
    assert_eq!(
        a.image_url.as_deref(),
        Some("https://images.timeextension.com/small.jpg")
    );
    let b = &items[1];
    assert_eq!(
        b.link, "https://www.timeextension.com/news/2026/12/picture",
        "relative: read against the site"
    );
    assert_eq!(b.published, 1_797_440_400 - 86_400 + 8 * 3600);
    assert_eq!(
        b.image_url.as_deref(),
        Some("https://images.timeextension.com/p.jpg?a=1&b=2")
    );
    assert_eq!(b.summary, "Words");
}

const ATOM: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom"><title>VGHF</title>
<entry>
  <title type="html">Nintendo &amp;amp; the Lottery</title>
  <link rel="replies" href="https://gamehistory.org/lotto/#comments"/>
  <link rel="alternate" type="text/html" href="https://gamehistory.org/lotto/"/>
  <id>tag:gamehistory.org,2026:lotto</id>
  <updated>2026-12-04T10:00:00Z</updated>
  <published>2026-12-03T20:25:00.000+01:00</published>
  <summary>A story.</summary>
  <link rel="enclosure" type="image/jpeg" href="https://i0.wp.com/gamehistory.org/x.jpg"/>
</entry>
</feed>"#;

#[test]
fn reads_atom_entries() {
    let items = parse(feed("vghf"), ATOM.as_bytes()).unwrap();
    assert_eq!(items.len(), 1);
    let a = &items[0];
    assert_eq!(a.title, "Nintendo & the Lottery");
    assert_eq!(a.link, "https://gamehistory.org/lotto/");
    assert_eq!(
        a.published,
        date::parse("2026-12-03T19:25:00Z").unwrap(),
        "published before updated"
    );
    assert_eq!(a.summary, "A story.");
}

#[test]
fn not_a_feed_is_an_error() {
    assert!(parse(feed("vghf"), b"<html><body>hi</body></html>").is_err());
    assert!(parse(feed("vghf"), b"").is_err());
}

#[test]
fn dates_both_kinds() {
    assert_eq!(date::parse("Thu, 01 Jan 1970 00:00:00 GMT"), Some(0));
    assert_eq!(date::parse("1 Jan 1970 01:00 +0100"), Some(0));
    assert_eq!(
        date::parse("Thu, 29 Feb 2024 00:00:00 GMT"),
        date::parse("2024-02-29T00:00:00Z")
    );
    assert_eq!(date::parse("2000-03-01T00:00:00-05:00"), Some(951_886_800));
    assert_eq!(
        date::parse("2026-12-17"),
        date::parse("Thu, 17 Dec 2026 00:00:00 UT")
    );
    assert_eq!(
        date::parse("Wed, 16 Dec 2026 09:00:00 PST"),
        date::parse("2026-12-16T17:00:00Z")
    );
    assert_eq!(date::parse("yesterday"), None);
    assert_eq!(date::parse("Wed, 16 Foo 2026 09:00:00 GMT"), None);
}

#[test]
fn summaries_are_cut_at_a_word() {
    let long = "word ".repeat(100);
    let s = text::summary(long.trim());
    assert!(
        s.ends_with("word…") && s.chars().count() <= text::SUMMARY_MAX + 1,
        "{s}"
    );
    assert_eq!(
        text::plain("a &amp;&lt;b&gt; &bogus; &#x41;<br/>c"),
        "a &<b> &bogus; A c"
    );
    assert_eq!(text::plain("caf&eacute; &"), "café &");
}

#[test]
fn chosen_feeds_and_freshness() {
    let defaults: Vec<&str> = chosen(None).iter().map(|f| f.id).collect();
    assert!(defaults.contains(&"time-extension") && !defaults.contains(&"retro-game-corps"));
    assert!(chosen(Some("")).is_empty());
    let picked: Vec<&str> = chosen(Some("retro-game-corps, nope,retrorgb"))
        .iter()
        .map(|f| f.id)
        .collect();
    assert_eq!(picked, ["retrorgb", "retro-game-corps"], "the table's order");
    let n = News {
        fetched_at: 1000,
        feeds: vec!["retrorgb".into()],
        ..News::default()
    };
    assert!(n.fresh_for(&["retrorgb"], 1000 + FRESH_SECS - 1));
    assert!(!n.fresh_for(&["retrorgb"], 1000 + FRESH_SECS));
    assert!(!n.fresh_for(&["vghf"], 1001));
    let mut ids = std::collections::HashSet::new();
    assert!(
        FEEDS
            .iter()
            .all(|f| ids.insert(f.id) && f.url.starts_with("https://") && f.site.ends_with('/'))
    );
}

#[test]
fn merge_keeps_the_newest_of_each_feed() {
    let it = |feed: &str, n: i64| Item {
        feed: feed.into(),
        title: format!("{feed} {n}"),
        link: format!("https://x/{feed}/{n}"),
        published: n,
        summary: String::new(),
        image_url: None,
        image: None,
    };
    let busy: Vec<Item> = (0..40).map(|n| it("a", 100 + n)).collect();
    let quiet = vec![it("b", 1), it("b", 1)];
    let all = merge(vec![busy, quiet]);
    assert_eq!(all.iter().filter(|i| i.feed == "a").count(), PER_FEED);
    assert_eq!(
        all.iter().filter(|i| i.feed == "b").count(),
        1,
        "the same link once"
    );
    assert_eq!(all[0].published, 139);
}

#[test]
fn gather_keeps_an_hour_and_a_failed_feed_keeps_its_last_headlines() {
    let d = tempfile::tempdir().unwrap();
    let te = feed("time-extension");
    let vghf = feed("vghf");
    let png = {
        let mut b = Vec::new();
        image::DynamicImage::new_rgb8(1, 1)
            .write_to(&mut std::io::Cursor::new(&mut b), image::ImageFormat::Png)
            .unwrap();
        b
    };
    let calls = std::cell::Cell::new(0);
    let ok = |url: &str| {
        calls.set(calls.get() + 1);
        Ok(if url == te.url {
            RSS.as_bytes().to_vec()
        } else {
            ATOM.as_bytes().to_vec()
        })
    };
    let pic = |_: &str| Ok(Some(png.clone()));
    let first = cache::gather_with(d.path(), &[te, vghf], false, 10_000, &ok, &pic);
    assert_eq!(first.items.len(), 3);
    assert!(first.failed.is_empty());
    let with_picture = first.items.iter().filter(|i| i.image.is_some()).count();
    assert_eq!(with_picture, 3, "{:?}", first.items);
    assert_eq!(calls.get(), 2);

    let again = cache::gather_with(d.path(), &[te, vghf], false, 10_500, &ok, &pic);
    assert_eq!(again, first, "fresh: kept");
    assert_eq!(calls.get(), 2, "not read again");

    let down = |url: &str| {
        if url == vghf.url {
            Err(crate::Error::Http("down".into()))
        } else {
            Ok(RSS.as_bytes().to_vec())
        }
    };
    let later = cache::gather_with(d.path(), &[te, vghf], true, 10_600, &down, &pic);
    assert_eq!(later.items.len(), 3, "VGHF's last headline stays");
    assert_eq!(later.failed.len(), 1);
    assert_eq!(later.failed[0].0, vghf.name);

    let fewer = cache::gather_with(d.path(), &[te], true, 10_700, &ok, &pic);
    assert_eq!(fewer.items.len(), 2);
    let pictures = std::fs::read_dir(d.path())
        .unwrap()
        .filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "img"))
        .count();
    assert_eq!(pictures, 2, "VGHF's picture went");
    assert_eq!(
        cache::gather_with(d.path(), &[], false, 10_800, &ok, &pic),
        News::default()
    );
}
