use super::*;

const MAIN: &str = r#"<html><head><script>{"wgPageName":"A_Game","x":1}</script></head><body><div class="mw-parser-output">icon</div><div id="mw-content-text"><div class="mw-content-ltr mw-parser-output" lang="en"><style data-x="1">.a>b{}</style>
<table class="wikitable navbox"><tr><td><table><tr><td><a href="/wiki/A_Game/Menu">menu</a></td></tr></table></td></tr></table>
<div class="mw-heading mw-heading2"><h2 id="Parts">Parts</h2><span class="mw-editsection"><span>[</span><a href="/w/index.php?title=A_Game&amp;action=edit">edit</a><span>]</span></span></div>
<p>See the <a href="/wiki/A_Game/The_Caf%C3%A9/Roof">roof</a>.</p>
<ul><li><a href="/wiki/A_Game/The_Caf%C3%A9" title="x">Café</a></li><li><a href="/wiki/A_Game/The_Caf%C3%A9/Roof">Roof</a></li><li><a href="/w/index.php?title=A_Game/New&amp;action=edit&amp;redlink=1" class="new">New</a></li>
<li><a href="/wiki/A_Game/End#Boss">End</a></li><li><a href="/wiki/A_Game/Printable_version">Print</a></li><li><a href="/wiki/A_Game_2/Start">Another</a></li></ul>
<a href="/wiki/File:Map.png" class="mw-file-description"><img alt="Map" src="//upload.wikimedia.org/wikipedia/commons/a/a1/Map.png?utm_source=x&amp;y=z" srcset="x 2x"></a>
<figure typeof="mw:Error mw:File"><a href="//x" class="new"><span class="mw-broken-media">File:Lost.png</span></a><figcaption>Push the pot left.</figcaption></figure>
<table class="messagebox metadata"><tr><td>First written on <a href="https://strategywiki.org/wiki/X">StrategyWiki</a>.</td></tr></table>
<h3><a href="/wiki/A_Game/Gameplay">Gameplay</a></h3>
<p>A <i><a href="/wiki/A_Game/Printable_version">printable version</a></i> of it.</p>
<div class="ambox"><div>This page or section is an undeveloped draft or outline.</div></div>
<figure><a href="/wiki/File:S.png"><img alt="Sahwit" src="//upload.wikimedia.org/wikibooks/en/s.png"></a><figcaption>Sahwit</figcaption></figure>
<img alt="Cover" src="//upload.wikimedia.org/wikibooks/en/b/b2/Cover.png">
<!-- 
NewPP limit report
--></div><div class="printfooter">x</div></body></html>"#;

fn page(body: &str) -> String {
    format!(
        "<div id=\"mw-content-text\"><div class=\"mw-parser-output\">{body}<!-- \nNewPP limit report\n--></div>"
    )
}

#[test]
fn a_book_becomes_one_file() {
    let mut get = |p: &str| {
        Ok(match p {
            "A Game" => Some(MAIN.to_owned()),
            "A Game/The Café" => Some(page(
                r##"<table class="toccolours"><tr><td><a class="mw-selflink selflink">A Game</a> <a href="/wiki/A_Game/End">Next one</a></td></tr></table><p id="top">Go <a href="#top">up</a>, <a href="#Lost">lost</a>, <a href="/wiki/A_Game/The_Caf%C3%A9/Roof">roof</a>, <a href="/wiki/A_Game/Attic">attic</a>, <a href="/wiki/A_Game">start</a></p>"##,
            )),
            "A Game/The Café/Roof" => Some(page("<p>Jump.</p>")),
            "A Game/Gameplay" => Some(page("<p>Run.</p>")),
            // A redirect to the roof.
            "A Game/Attic" => Some(format!(
                r#"{{"wgPageName":"A_Game/The_Caf\u00e9/Roof","x":1}}{}"#,
                page("<p>Jump.</p>")
            )),
            "A Game/End" => Some(page(
                "<div>It might have been copied from outside Wikibooks.</div>",
            )),
            // Linked, but gone.
            _ => None,
        })
    };
    let pages = chapters("A Game", &mut get, &Cancel::default(), &mut |_| {}).unwrap();
    let names: Vec<_> = pages.list.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(
        names,
        [
            "A Game",
            "A Game/The Café",
            "A Game/The Café/Roof",
            "A Game/Gameplay"
        ]
    );

    let map = "https://upload.wikimedia.org/wikipedia/commons/a/a1/Map.png";
    assert_eq!(page::pictures(&pages.list[0].1), [map], "only Commons'");
    let pictures = BTreeMap::from([(map.to_owned(), "data:image/png;base64,AA".to_owned())]);
    let html = bind("A Game", &pages, &pictures);
    for has in [
        "creativecommons.org/licenses/by-sa/4.0/",
        "title=A_Game&amp;action=history",
        r##"<a href="#c1" title="x">Café</a>"##,
        r#"<h1 id="c1">The Café</h1>"#,
        r##"<p id="c1-top">Go <a href="#c1-top">up</a>, <a href="#c1">lost</a>, <a href="#c2">roof</a>, <a href="#c2">attic</a>, <a href="#">start</a></p>"##,
        r#"<a href="https://en.wikibooks.org/wiki/A_Game/End#Boss">"#,
        r#"<a href="https://en.wikibooks.org/wiki/File:Map.png" class="mw-file-description"><img src="data:image/png;base64,AA" alt="Map"></a>"#,
        "[Cover]",
        ">StrategyWiki</a>.</td>",
        "Push the pot left.",
        ">Sahwit</figcaption>",
        "<h2 id=\"c0-Parts\">Parts</h2></div>",
    ] {
        assert!(html.contains(has), "{has}\n{html}");
    }
    for gone in [
        ">menu<",
        ">edit<",
        "<style",
        "srcset",
        "NewPP",
        "printfooter",
        "Lost.png",
        ">icon<",
        ">printable version<",
        "redlink=1",
        "UploadWizard",
        "Next one",
        "undeveloped",
        "[Sahwit]",
    ] {
        assert!(!html.contains(gone), "{gone}\n{html}");
    }

    assert!(chapters("No", &mut get, &Cancel::default(), &mut |_| {}).is_err());
}

#[test]
fn the_books_are_whole_and_found_by_title() {
    let lines: Vec<_> = BOOKS.lines().filter(|l| !l.starts_with('#')).collect();
    assert!(!lines.is_empty());
    for l in lines {
        let f: Vec<_> = l.split('\t').collect();
        assert_eq!(f.len(), 4, "{l}");
        for s in f[2].split('|') {
            assert!(crate::systems::by_key(s).is_some(), "{s}: {l}");
            for t in f[3].split('|') {
                assert!(
                    offers(s, &format!("{t} (USA)")).iter().any(|o| o.book == f[0]),
                    "{l}"
                );
            }
        }
    }
    assert_eq!(offers("SNES", "No Such Game (USA)"), []);
}

#[test]
fn a_book_is_kept_as_a_guide() {
    let t = tempfile::tempdir().unwrap();
    let conn = crate::db::open_in_memory().unwrap();
    let (media, staging) = (t.path().join("Media"), t.path().join("staging"));
    let to = To {
        media: &media,
        staging: &staging,
        scan: false,
    };
    let g = keep(&conn, &to, ("SNES", "G (USA)"), "A Game/Part", "<p>x</p>").unwrap();
    assert_eq!(g.name, name("A Game/Part"));
    assert_eq!(std::fs::read_dir(&staging).unwrap().count(), 0);
}

/// Every book, joined from saved pages: `ROMFORGE_WIKIBOOKS` is a folder
/// of `<page, percent-encoded>.html`. Prints what came of each.
#[test]
#[ignore = "needs saved Wikibooks pages"]
fn saved_books_join() {
    let dir = std::path::PathBuf::from(std::env::var("ROMFORGE_WIKIBOOKS").unwrap());
    let saved: BTreeMap<String, std::path::PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter_map(|p| Some((named(p.file_stem()?.to_str()?), p.clone())))
        .collect();
    let books: BTreeSet<&str> = BOOKS
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split('\t').next())
        .collect();
    let out = dir.join("joined");
    std::fs::create_dir_all(&out).unwrap();
    for book in books {
        let mut missing = Vec::new();
        let mut get = |p: &str| {
            let html = saved.get(p).map(|f| std::fs::read_to_string(f).unwrap());
            if html.is_none() {
                missing.push(p.to_owned());
            }
            Ok(html)
        };
        let pages = chapters(book, &mut get, &Cancel::default(), &mut |_| {}).unwrap();
        let pictures: BTreeSet<_> = pages.list.iter().flat_map(|p| page::pictures(&p.1)).collect();
        let html = bind(book, &pages, &BTreeMap::new());
        println!(
            "{book}: {} pages, {} KB, {} pictures, not saved: {missing:?}",
            pages.list.len(),
            html.len() / 1024,
            pictures.len()
        );
        std::fs::write(
            out.join(format!("{}.html", crate::organize::sanitize(book))),
            html,
        )
        .unwrap();
    }
}

#[test]
#[ignore = "hits en.wikibooks.org"]
fn a_live_book_downloads() {
    let t = tempfile::tempdir().unwrap();
    let conn = crate::db::open_in_memory().unwrap();
    let (media, staging) = (t.path().join("Media"), t.path().join("staging"));
    let to = To {
        media: &media,
        staging: &staging,
        scan: false,
    };
    let game = ("SNES", "Chrono Trigger (USA)");
    let g = download(
        &conn,
        &to,
        game,
        "Chrono Trigger",
        &Cancel::default(),
        &mut |_| {},
    )
    .unwrap();
    let html = std::fs::read_to_string(&g.path).unwrap();
    println!(
        "{} KB, {} pictures",
        html.len() / 1024,
        html.matches("data:image/").count()
    );
    assert!(html.contains("The Millennial Fair") && html.contains("data:image/"));
}
