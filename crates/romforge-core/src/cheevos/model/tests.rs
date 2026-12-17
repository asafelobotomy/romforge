use serde_json::json;

use super::*;

/// The shapes in RetroAchievements' API docs (2026), with the quirks the
/// readers take: numbers as strings, a map of none given as `[]`.
#[test]
fn reads_the_api_shapes() {
    let summary = json!({
        "User": "xelnia", "UserPic": "/UserPic/xelnia.png", "MemberSince": "2021-12-20 03:13:20",
        "RichPresenceMsg": "L=08-1", "LastGameID": 15758, "TotalPoints": "8317",
        "TotalSoftcorePoints": 0, "TotalTruePoints": 26760, "Motto": "", "Rank": 4616,
        "TotalRanked": 45654, "Status": "Offline",
        "RecentAchievements": {"15758": {
            "293505": {"ID": 293505, "GameID": 15758, "GameTitle": "Crazy Kong", "Title": "Prodigy",
                "Description": "Score 200,000 points", "Points": 25, "BadgeName": "325551",
                "DateAwarded": "2023-03-09 08:20:34", "HardcoreAchieved": 1},
            "293526": {"ID": 293526, "GameID": 15758, "Title": "Smasher", "Points": 10,
                "DateAwarded": "2023-03-09 08:19:37", "HardcoreAchieved": 0}}}
    });
    let p = Profile::from_summary(&summary);
    assert_eq!((p.points, p.rank, p.ranked), (8317, Some(4616), Some(45654)));
    assert_eq!(p.last_game_id, Some(15758));
    let u = unlocks_from_summary(&summary);
    assert_eq!(u.len(), 2);
    assert_eq!((u[0].id, u[0].hardcore), (293505, true), "newest first");
    assert!(!u[1].hardcore);

    let info = json!({
        "ID": 1, "Title": "Sonic the Hedgehog", "ConsoleName": "Mega Drive", "ImageIcon": "/Images/067895.png",
        "NumDistinctPlayers": 27080, "NumAwardedToUser": 1, "NumAwardedToUserHardcore": 1,
        "UserTotalPlaytime": 60, "HighestAwardKind": null,
        "Achievements": {
            "10": {"ID": 10, "Title": "B", "Points": 5, "DisplayOrder": 2, "BadgeName": "2", "type": null},
            "9": {"ID": 9, "Title": "A", "Points": 3, "DisplayOrder": 1, "BadgeName": "250336",
                "type": "progression", "DateEarned": "2016-03-12 17:47:29",
                "DateEarnedHardcore": "2016-03-12 17:47:29", "NumAwarded": 24273}}
    });
    let g = GameDetail::from_info(&info);
    assert_eq!((g.game_id, g.playtime, g.award.clone()), (1, 60, None));
    assert_eq!(g.achievements.iter().map(|a| a.id).collect::<Vec<_>>(), [9, 10]);
    assert_eq!(g.achievements[0].kind, "progression");
    assert!(g.achievements[1].earned_at.is_none());
    let none = GameDetail::from_info(&json!({"ID": 2, "Achievements": []}));
    assert!(none.achievements.is_empty());

    let c = GameProgress::from_completion(&json!({
        "GameID": 20246, "Title": "Knuckles", "ConsoleID": 1, "ConsoleName": "Mega Drive / Genesis",
        "MaxPossible": 40, "NumAwarded": 12, "NumAwardedHardcore": 10,
        "HighestAwardKind": "beaten-hardcore", "HighestAwardDate": "2023-10-27T02:52:34+00:00"
    }));
    assert_eq!((c.total, c.earned, c.earned_hardcore), (40, 12, 10));
    assert_eq!(c.award.as_deref(), Some("beaten-hardcore"));

    let a = awards_from(&json!({"VisibleUserAwards": [
        {"AwardedAt": "2016-01-02T05:53:52+00:00", "AwardType": "Game Beaten", "AwardData": 1448,
         "AwardDataExtra": 1, "Title": "Mega Man", "ConsoleName": "NES", "ImageIcon": "/Images/024519.png"}]}));
    assert_eq!((a[0].game_id, a[0].hardcore), (1448, true));

    let b = boards_from(&json!({"Results": [{"ID": 19062, "Title": "New Zealand One",
        "UserEntry": {"Score": 12620, "FormattedScore": "2:06.20", "Rank": 2,
        "DateUpdated": "2024-12-12T16:40:59+00:00"}}]}));
    assert_eq!((b[0].rank, b[0].score.as_str()), (2, "2:06.20"));
}
