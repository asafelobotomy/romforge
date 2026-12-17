//! A feed item's date as seconds since 1970: RSS's RFC 822 dates
//! ("Wed, 16 Dec 2026 17:00:00 GMT", "-0800") and Atom's RFC 3339 ones
//! ("2026-12-16T17:00:00Z", "+01:00", fractions of a second).

/// Seconds since 1970 of `s`, either kind; `None` when it is neither.
pub(super) fn parse(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.as_bytes().get(4) == Some(&b'-') {
        rfc3339(s)
    } else {
        rfc822(s)
    }
}

/// Days from 1970-01-01 to `y`-`m`-`d` (proleptic Gregorian).
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn stamp(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64, offset: i64) -> Option<i64> {
    let ok = (1..=12).contains(&mo) && (1..=31).contains(&d) && h < 24 && mi < 60 && s <= 60;
    ok.then(|| days(y, mo, d) * 86_400 + h * 3600 + mi * 60 + s - offset)
}

/// "+0100", "-08:00", "Z", "GMT", "UT", or a US zone: seconds east of UTC.
fn offset(z: &str) -> Option<i64> {
    let named = match z.to_ascii_uppercase().as_str() {
        "Z" | "GMT" | "UT" | "UTC" => Some(0),
        "EDT" => Some(-4),
        "EST" | "CDT" => Some(-5),
        "CST" | "MDT" => Some(-6),
        "MST" | "PDT" => Some(-7),
        "PST" => Some(-8),
        _ => None,
    };
    if let Some(h) = named {
        return Some(h * 3600);
    }
    let sign = match z.as_bytes().first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let digits: String = z[1..].chars().filter(|c| *c != ':').collect();
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let h: i64 = digits[..2].parse().ok()?;
    let m: i64 = digits[2..].parse().ok()?;
    Some(sign * (h * 3600 + m * 60))
}

fn month(m: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let m = m.get(..3)?.to_ascii_lowercase();
    MONTHS.iter().position(|x| *x == m).map(|i| i as i64 + 1)
}

/// "[Wed,] 16 Dec 2026 17:00[:00] GMT".
fn rfc822(s: &str) -> Option<i64> {
    let s = s.split_once(',').map_or(s, |(_, r)| r);
    let mut w = s.split_whitespace();
    let d: i64 = w.next()?.parse().ok()?;
    let mo = month(w.next()?)?;
    let y: i64 = match w.next()?.parse::<i64>().ok()? {
        y if y < 100 => 2000 + y,
        y => y,
    };
    let mut hms = w.next()?.split(':').map(|p| p.parse::<i64>().ok());
    let (h, mi) = (hms.next()??, hms.next()??);
    let sec = hms.next().flatten().unwrap_or(0);
    let off = w.next().map_or(Some(0), offset)?;
    stamp(y, mo, d, h, mi, sec, off)
}

/// "2026-12-16T17:00:00[.123][Z|+01:00]".
fn rfc3339(s: &str) -> Option<i64> {
    let num = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, mo, d) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    if s.len() == 10 {
        return stamp(y, mo, d, 0, 0, 0, 0);
    }
    let (h, mi, sec) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let rest = s.get(19..)?;
    let rest = rest
        .strip_prefix('.')
        .map_or(rest, |f| f.trim_start_matches(|c: char| c.is_ascii_digit()));
    let off = if rest.is_empty() { 0 } else { offset(rest)? };
    stamp(y, mo, d, h, mi, sec, off)
}
