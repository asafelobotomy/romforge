//! The Dashboard: the library at a glance, and its retro news card.

use romforge_core::dashboard::Dashboard;
use romforge_core::news::{self, Feed, News};

use crate::db::{Db, Res, blocking, edit, read, read_net};

/// Games, platforms, BIOS, saves, storage and what Convert would shrink.
/// It walks the RomForge folder and checks BIOS files: its own connection.
#[tauri::command]
pub async fn dashboard(db: tauri::State<'_, Db>) -> Res<Dashboard> {
    read_net(&db, move |lib| lib.dashboard()).await
}

#[derive(serde::Serialize)]
pub struct FeedChoice {
    #[serde(flatten)]
    feed: Feed,
    on: bool,
}

/// Every feed the news card can show, and which are on.
#[tauri::command]
pub async fn news_feeds(db: tauri::State<'_, Db>) -> Res<Vec<FeedChoice>> {
    let on = read(&db, move |lib| lib.news_feeds()).await?;
    Ok(choices(&on))
}

fn choices(on: &[&Feed]) -> Vec<FeedChoice> {
    news::FEEDS
        .iter()
        .map(|f| FeedChoice {
            feed: *f,
            on: on.iter().any(|o| o.id == f.id),
        })
        .collect()
}

/// Turn on exactly the feeds `ids`; none turns the news off.
#[tauri::command]
pub async fn set_news_feeds(db: tauri::State<'_, Db>, ids: Vec<String>) -> Res<Vec<FeedChoice>> {
    let on = edit(&db, move |lib| lib.set_news_feeds(&ids)).await?;
    Ok(choices(&on))
}

/// The headlines of the feeds that are on: kept for an hour, read again
/// sooner when `refresh`. The network work holds no connection.
#[tauri::command]
pub async fn news(db: tauri::State<'_, Db>, refresh: bool) -> Res<News> {
    let on = read(&db, move |lib| lib.news_feeds()).await?;
    blocking(move || Ok(news::gather(&news::dir(), &on, refresh))).await
}
