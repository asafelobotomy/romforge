use super::*;

const MAIN: &str = r#"<html><body><div id="mw-content-text"><div class="mw-content-ltr mw-parser-output" lang="en"><style data-x="1">.a>b{}</style>
<table class="wikitable navbox"><tr><td><table><tr><td><a href="/wiki/A_Game/Menu">menu</a></td></tr></table></td></tr></table>
<div class="mw-heading mw-heading2"><h2 id="Parts">Parts</h2><span class="mw-editsection"><span>[</span><a href="/w/index.php?title=A_Game&amp;action=edit">edit</a><span>]</span></span></div>
<ul><li><a href="/wiki/A_Game/The_Caf%C3%A9" title="x">Café</a></li><li><a href="/w/index.php?title=A_Game/New&amp;action=edit&amp;redlink=1" class="new">New</a></li>
<li><a href="/wiki/A_Game/End#Boss">End</a></li><li><a href="/wiki/A_Game/Printable_version">Print</a></li><li><a href="/wiki/A_Game_2/Start">Another</a></li></ul>
<a href="/wiki/File:Map.png" class="mw-file-description"><img alt="Map" src="//upload.wikimedia.org/wikipedia/commons/a/a1/Map.png" srcset="x 2x"></a>
<img alt="Cover" src="//upload.wikimedia.org/wikibooks/en/b/b2/Cover.png">
<!-- 
NewPP limit report
--></div><div class="printfooter">x</div></body></html>"#;

fn page(body: &str) -> String {
    format!("<div class=\"mw-parser-output\">{body}<!-- \nNewPP limit report\n--></div>")
}

#[test]
fn a_book_becomes_one_file() {
    let mut get = |p: &str| {
        Ok(match p {
            "A Game" => Some(MAIN.to_owned()),
            "A Game/The Café" => Some(page(
                r##"<p id="top">Go <a href="#top">up</a>, <a href="/wiki/A_Game/The_Caf%C3%A9/Roof">roof</a>, <a href="/wiki/A_Game">start</a></p>"##,
            )),
            "A Game/The Café/Roof" => Some(page("<p>Jump.</p>")),
            // Linked, but gone.
            _ => None,
        })
    };
    let pages = chapters("A Game", &mut get, &Cancel::default(), &mut |_| {}).unwrap();
    let names: Vec<_> = pages.iter().map(|p| p.0.as_str()).collect();
    assert_eq!(names, ["A Game", "A Game/The Café", "A Game/The Café/Roof"]);

    let map = "https://upload.wikimedia.org/wikipedia/commons/a/a1/Map.png";
    assert_eq!(page::pictures(&pages[0].1), [map], "only Commons'");
    let pictures = BTreeMap::from([(map.to_owned(), "data:image/png;base64,AA".to_owned())]);
    let html = bind("A Game", &pages, &pictures);
    for has in [
        "creativecommons.org/licenses/by-sa/4.0/",
        "title=A_Game&amp;action=history",
        r##"<a href="#c1" title="x">Café</a>"##,
        r#"<h1 id="c1">The Café</h1>"#,
        r##"<p id="c1-top">Go <a href="#c1-top">up</a>, <a href="#c2">roof</a>, <a href="#">start</a></p>"##,
        r#"<a href="https://en.wikibooks.org/wiki/A_Game/End#Boss">"#,
        r#"<a href="https://en.wikibooks.org/wiki/File:Map.png" class="mw-file-description"><img src="data:image/png;base64,AA" alt="Map"></a>"#,
        "[Cover]",
        "<h2 id=\"c0-Parts\">Parts</h2></div>",
    ] {
        assert!(html.contains(has), "{has}\n{html}");
    }
    for gone in [">menu<", ">edit<", "<style", "srcset", "NewPP", "printfooter"] {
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
