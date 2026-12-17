use super::*;

const LIST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE softwarelist SYSTEM "softwarelist.dtd">
<softwarelist name="gba" description="Nintendo Game Boy Advance cartridges">
	<software name="007eonj" cloneof="007eon">
		<description>007 - Everything or Nothing (Japan)</description>
		<year>2003</year>
		<publisher>Electronic Arts</publisher>
		<info name="serial" value="AGB-BJBJ-JPN, AGB-BJBJ-JPN-1"/>
		<info name="release" value="20040211"/>
		<info name="alt_title" value="007 エブリシング オア ナッシング"/>
		<part name="cart" interface="gba_cart">
			<dataarea name="rom" size="8388608">
				<rom name="007.bin" size="8388608" crc="caf2e99f" sha1="6E4E9BE9A07580EF267BE9C2EA1BD0730B3BE44A"/>
			</dataarea>
		</part>
	</software>
	<software name="split">
		<description>Two ROMs</description>
		<year>199?</year>
		<part name="cart" interface="x">
			<dataarea name="rom" size="0x20">
				<rom name="a" size="0x10" crc="00000000" sha1="1111111111111111111111111111111111111111"/>
				<rom name="b" size="0x10" crc="00000000" sha1="2222222222222222222222222222222222222222"/>
			</dataarea>
		</part>
	</software>
	<software name="ym">
		<description>Year &amp; Month</description>
		<year>1990</year>
		<publisher>&lt;unknown&gt;</publisher>
		<info name="release" value="1990xxxx"/>
		<part name="cart" interface="x">
			<dataarea name="rom" size="16">
				<rom name="c" size="16" crc="00000000" sha1="3333333333333333333333333333333333333333"/>
				<rom size="16" offset="0" loadflag="reload"/>
			</dataarea>
		</part>
	</software>
</softwarelist>"#;

#[test]
fn only_single_rom_software_is_kept() {
    let e = parse(LIST.as_bytes()).unwrap();
    assert_eq!(e.len(), 2);
    assert_eq!(e[0].sha1, "6e4e9be9a07580ef267be9c2ea1bd0730b3be44a");
    assert_eq!(e[0].size, 8_388_608);
    assert_eq!(e[0].serial.as_deref(), Some("AGB-BJBJ-JPN"));
    assert_eq!(e[1].publisher.as_deref(), Some("<unknown>"));
}

#[test]
fn fields_from_an_entry() {
    let e = parse(LIST.as_bytes()).unwrap();
    let f = fields(&e[0], "007 - Everything or Nothing (Japan)");
    let get = |k: &str| f.iter().find(|(f, _)| *f == k).map(|(_, v)| v.as_str());
    assert_eq!(get("publisher"), Some("Electronic Arts"));
    assert_eq!(get("releaseyear"), Some("2004"));
    assert_eq!(get("releasemonth"), Some("2"));
    assert_eq!(get("releaseday"), Some("11"));
    assert_eq!(get("serial"), Some("AGB-BJBJ-JPN"));
    assert_eq!(get("original_title"), Some("007 エブリシング オア ナッシング"));
    // `<unknown>` is no publisher; `1990xxxx` is a year only.
    let f = fields(&e[1], "Year & Month");
    assert!(f.iter().all(|(k, _)| *k != "publisher"));
    assert_eq!(f.iter().filter(|(k, _)| k.starts_with("release")).count(), 1);
}

#[test]
fn looked_up_by_sha1_and_size_in_the_systems_lists() {
    let dir = tempfile::tempdir().unwrap();
    let index = open_index(dir.path()).unwrap();
    for e in parse(LIST.as_bytes()).unwrap() {
        index
            .execute(
                "INSERT INTO entries (list, sha1, size, publisher, year, release, serial, alt_title)
                 VALUES ('gba', ?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    e.sha1,
                    e.size as i64,
                    e.publisher,
                    e.year,
                    e.release,
                    e.serial,
                    e.alt_title
                ],
            )
            .unwrap();
    }
    let rom = |s: &str, n: u64| vec![(s.to_owned(), n)];
    let sha = "6E4E9BE9A07580EF267BE9C2EA1BD0730B3BE44A";
    assert!(lookup(&index, &["gba"], &rom(sha, 8_388_608)).unwrap().is_some());
    assert!(lookup(&index, &["nes"], &rom(sha, 8_388_608)).unwrap().is_none());
    assert!(lookup(&index, &["gba"], &rom(sha, 1)).unwrap().is_none());
    // A game of two ROMs is no one software's.
    let two = [rom(sha, 8_388_608), rom(sha, 8_388_608)].concat();
    assert!(lookup(&index, &["gba"], &two).unwrap().is_none());
}
