use super::*;

/// Hasheous's answer for Super Mario Bros. (2026-12-17), cut down.
const SMB: &str = r#"{
 "id": 264, "name": "Super Mario Bros.",
 "platform": {"name": "Nintendo Entertainment System", "metadata": []},
 "publisher": {"name": "Nintendo", "metadata": []},
 "signature": {"game": {"id": "288533", "name": "Super Mario Bros.", "year": "1985-09-13",
   "publisher": "Nintendo", "metadataSource": 1}},
 "metadata": [
  {"objectType": "Game", "id": "358", "status": "Mapped", "matchMethod": "Automatic", "source": "IGDB"},
  {"objectType": "Game", "id": "", "status": "NotMapped", "source": "Steam"},
  {"objectType": "Game", "id": "https://en.wikipedia.org/wiki/Super_Mario_Bros.", "status": "Mapped",
   "source": "Wikipedia"}
 ],
 "attributes": [
  {"id": 862521, "attributeType": "LongString", "attributeName": "AIDescription", "value": "Written by a model."},
  {"id": 110915, "attributeType": "ShortString", "attributeName": "VIMMManualId", "value": "905"},
  {"id": 110915, "attributeType": "ShortString", "attributeName": "VIMMManualId", "value": "905"},
  {"attributeType": "ImageAttribution", "attributeName": "LogoAttribution", "value": "IGDB"}
 ]
}"#;

#[test]
fn an_answer_gives_publisher_date_and_wikipedia_never_the_ai_text() {
    let f = fields(SMB.as_bytes());
    assert!(f.contains(&("publisher", "Nintendo".into())), "{f:?}");
    assert!(f.contains(&("releaseyear", "1985".into())));
    assert!(f.contains(&("releaseday", "13".into())));
    assert!(f.contains(&("wikipedia", "Super Mario Bros.".into())));
    assert!(!f.iter().any(|(k, _)| *k == "description"), "{f:?}");
    let with = SMB.replace(
        r#""attributeName": "AIDescription""#,
        r#""attributeName": "Description""#,
    );
    assert!(fields(with.as_bytes()).contains(&("description", "Written by a model.".into())));
    // Its 404 is plain text.
    assert!(fields(b"The provided hash was not found in any signature database.").is_empty());
}
