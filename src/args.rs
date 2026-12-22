use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ToSpan as _};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChatRef {
    Me,
    Id(i64),
    Username(String),
    Title(String),
}

impl ChatRef {
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("specify a chat: id, @username, me or title".into());
        }
        if text.eq_ignore_ascii_case("me") {
            return Ok(Self::Me);
        }
        if let Ok(id) = text.parse() {
            return Ok(Self::Id(id));
        }
        let link = ["https://t.me/", "http://t.me/", "t.me/"]
            .iter()
            .find_map(|prefix| text.strip_prefix(prefix));
        if let Some(name) = link.or_else(|| text.strip_prefix('@')) {
            let name = name.trim_end_matches('/');
            let valid =
                !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            return if valid {
                Ok(Self::Username(name.into()))
            } else {
                Err(format!(
                    "\"{text}\" does not look like a @username; use the chat's id or title from list_chats"
                ))
            };
        }
        Ok(Self::Title(text.into()))
    }
}

/// Which end of the day a bare date means: `since` starts the day, `until` includes all of it.
#[derive(Clone, Copy, Debug)]
pub enum Edge {
    Start,
    End,
}

pub fn parse_time(text: &str, tz: &TimeZone, edge: Edge) -> Result<Timestamp, String> {
    let text = text.trim();
    let bad = || {
        format!("cannot parse date \"{text}\": expected 2026-12-22 or 2026-12-22T14:30:00+02:00")
    };
    if let Ok(time) = text.parse::<Timestamp>() {
        return Ok(time);
    }
    let zoned = |at: DateTime| at.to_zoned(tz.clone()).map(|z| z.timestamp()).map_err(|_| bad());
    if text.len() == 10 {
        let date: Date = text.parse().map_err(|_| bad())?;
        return match edge {
            Edge::Start => zoned(date.at(0, 0, 0, 0)),
            Edge::End => {
                let next = date.tomorrow().map_err(|_| bad())?;
                Ok(zoned(next.at(0, 0, 0, 0))? - 1.second())
            }
        };
    }
    zoned(text.parse().map_err(|_| bad())?)
}

pub fn clamp_limit(limit: Option<u32>, default: usize, max: usize) -> usize {
    limit.map_or(default, |n| (n as usize).clamp(1, max))
}

/// An exact title beats partial matches; anything ambiguous is reported, never guessed.
pub fn pick_by_title(chats: &[(i64, String)], wanted: &str) -> Result<i64, String> {
    let wanted = wanted.trim().to_lowercase();
    let find = |test: &dyn Fn(&str) -> bool| -> Vec<&(i64, String)> {
        chats.iter().filter(|(_, title)| test(&title.to_lowercase())).collect()
    };
    let mut found = find(&|title| title.trim() == wanted);
    if found.is_empty() {
        found = find(&|title| title.contains(&wanted));
    }
    match found.as_slice() {
        [] => Err(format!("chat \"{wanted}\" not found; look up the exact title in list_chats")),
        [(id, _)] => Ok(*id),
        many => {
            let mut list: Vec<String> = many
                .iter()
                .take(20)
                .map(|(id, title)| format!("{id}: {}", crate::format::one_line(title)))
                .collect();
            if many.len() > list.len() {
                list.push(format!("…and {} more", many.len() - list.len()));
            }
            let list = crate::format::wrap(&(list.join("\n") + "\n"), &crate::format::random_tag());
            Err(format!("several chats match this title, specify the id. {list}"))
        }
    }
}

#[cfg(test)]
#[path = "args_tests.rs"]
mod tests;
