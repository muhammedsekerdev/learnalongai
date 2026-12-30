//! The roadmap as a skill tree: every branch under the ones it builds on,
//! every topic with a ring of its eight right answers (the first, then the
//! seven repeats), and the ranks across the top.

use dojo_engine::progress::{GREEN, TopicProgress};

use crate::{
    bindings::kuana::extension::types::{ItemMap, MapGroup, MapItem, MapMeter, Tone},
    cards::{in_days, in_points, number},
    store::{self, App},
};

const RANKS: [&str; 3] = ["junior", "middle", "senior"];

/// Grey until its first right answer, red until its second repeat is known,
/// yellow until all seven are, then green.
fn tone(step: u8) -> Tone {
    match step {
        GREEN.. => Tone::Success,
        3.. => Tone::Warning,
        1.. => Tone::Error,
        0 => Tone::Normal,
    }
}

/// When the topic comes back, in a word or two.
fn when(app: &App, p: &TopicProgress) -> Option<String> {
    let days = p.due()? - store::today();
    Some(match days {
        ..=0 => app.t("tekrar zamanı", "due"),
        _ => app.t(&format!("{days} gün"), &in_days(days)),
    })
}

/// The roadmaps that are on, to go from one's tree to another's, and a way to
/// add one.
fn roadmaps(app: &App, shown: &str) -> MapGroup {
    let mut items: Vec<MapItem> = app
        .kept
        .tracks
        .iter()
        .filter_map(|chosen| {
            let topics = app.topics_of(chosen);
            let done: u32 = topics.iter().map(|id| u32::from(app.kept.progress.of(id).step.min(GREEN))).sum();
            let total = (topics.len() as u32 * u32::from(GREEN)).max(1);
            let here = chosen.track == shown;
            let rank = app.rank_title(&chosen.rank);
            Some(MapItem {
                id: format!("track:{}", chosen.track),
                label: app.title_of(chosen)?,
                detail: Some(if here { app.t(&format!("{rank} · bu ağaç"), &format!("{rank} · this tree")) } else { app.t(&format!("{rank} · göster"), &format!("{rank} · show")) }),
                tone: if done == total { Tone::Success } else if done > 0 { Tone::Warning } else { Tone::Normal },
                // In eight parts, as a topic's ring.
                done: done * u32::from(GREEN) / total,
                total: GREEN.into(),
                command: Some("show-track".into()),
            })
        })
        .collect();
    let on = items.len();
    items.push(MapItem { id: "add-track".into(), label: app.t("Roadmap ekle ya da düzenle", "Add or change roadmaps"), detail: None, tone: Tone::Normal, done: 0, total: 1, command: Some("choose-track".into()) });
    MapGroup {
        id: "tracks".into(),
        label: app.t("Roadmap'lerin", "Your roadmaps"),
        detail: Some(app.t(&format!("{on} açık"), &format!("{on} on"))),
        tone: Tone::Normal,
        needs: vec![],
        items,
    }
}

/// The tree of the roadmap shown. None until one is chosen.
pub fn of(app: &App) -> Option<ItemMap> {
    let turkish = app.turkish();
    let chosen = app.shown()?;
    let (index, track) = app.track_of(chosen)?;
    let title = app.title_of(chosen)?;
    let language = app.language_of(chosen);
    // Each rank's own topics: the ones the rank before doesn't ask for.
    let upto = RANKS.map(|rank| index.topics(&track.id, language, rank));
    let rank_of = |id: &str| upto.iter().position(|topics| topics.contains(&id));
    let step = |id: &str| app.kept.progress.of(id).step.min(GREEN);
    let goal = RANKS.iter().position(|r| *r == chosen.rank).unwrap_or(RANKS.len() - 1);

    let own = |rank: usize| upto[rank].iter().copied().filter(move |id| rank_of(id) == Some(rank));
    let green = |rank: usize| own(rank).filter(|id| step(id) == GREEN).count();
    let at = (0..RANKS.len()).find(|rank| green(*rank) < own(*rank).count());
    let mut meters: Vec<MapMeter> = (0..RANKS.len())
        .map(|rank| {
            let (green, all) = (green(rank), own(rank).count());
            let done: u32 = own(rank).map(|id| u32::from(step(id))).sum();
            let total = all as u32 * u32::from(GREEN);
            // The points it has, of the most it can have.
            let sum = |step: &dyn Fn(&str) -> u8| own(rank).map(|id| app.points(id, step(id))).sum::<u32>();
            let score = format!("{}/{}", number(app, sum(&step)), in_points(app, sum(&|_| GREEN)));
            let mut detail = app.t(&format!("{green}/{all} yeşil · {score}"), &format!("{green}/{all} green · {score}"));
            if at == Some(rank) {
                detail = app.t(&format!("Buradasın · {detail}"), &format!("You are here · {detail}"));
            } else if goal == rank {
                detail = app.t(&format!("Hedefin · {detail}"), &format!("Your goal · {detail}"));
            }
            let tone = if green == all { Tone::Success } else if done > 0 { Tone::Warning } else { Tone::Normal };
            MapMeter { id: RANKS[rank].into(), label: app.rank_title(RANKS[rank]), detail: Some(detail), done, total, tone, selected: goal == rank, command: Some("rank".into()) }
        })
        .collect();
    if let Some(exam) = index.ranks.iter().find(|r| r.exam.is_some()) {
        let detail = app.t("Senior'dan sonra sınavla · puan ×1,5", "By exam, after Senior · points ×1.5");
        meters.push(MapMeter { id: exam.id.clone(), label: exam.title.get(turkish).to_string(), detail: Some(detail), done: 0, total: 1, tone: Tone::Muted, selected: false, command: None });
    }

    let mut groups = vec![roadmaps(app, &chosen.track)];
    // No language chosen yet: the ones there are, to click.
    if !track.languages.is_empty() && language.is_none() {
        let to_choose = |id: String, label: String, detail: String, tone: Tone| MapItem { id, label, detail: Some(detail), tone, done: 0, total: 1, command: Some("language".into()) };
        let ready = track.languages.iter().filter_map(|id| index.track(id));
        let ready = ready.map(|t| to_choose(t.id.clone(), t.language_name().get(turkish).to_string(), app.t("seç", "choose"), Tone::Normal));
        let soon = track.soon.iter().map(|name| to_choose(format!("{}{name}", crate::SOON), name.clone(), app.t("hazırlanıyor", "being written"), Tone::Muted));
        groups.push(MapGroup {
            id: "language".into(),
            label: app.t("Dilini seç", "Choose your language"),
            detail: None,
            tone: Tone::Warning,
            needs: vec![],
            items: ready.chain(soon).collect(),
        });
    }
    // This roadmap's own order: a pack another one shares may have come first.
    let order = index.packs_of(&track.id, language);
    let mut branches: Vec<_> = app.branches().collect();
    branches.sort_by_key(|(pack, _)| order.iter().position(|p| p.id == pack.id).unwrap_or(order.len()));
    for (pack, branch) in branches {
        let mut all_off = true;
        let mut greens = 0;
        let mut begun = false;
        let items: Vec<MapItem> = branch
            .topics
            .iter()
            .filter_map(|topic| {
                // The tree goes as far as the rank chosen.
                rank_of(&topic.id).filter(|rank| *rank <= goal)?;
                let p = app.kept.progress.of(&topic.id);
                // Turned off: there, but dim.
                let off = app.kept.off.contains(&topic.id);
                all_off &= off;
                greens += usize::from(p.green());
                begun |= p.step > 0;
                let detail = if off { Some(app.t("kapalı", "off")) } else { when(app, &p) };
                Some(MapItem {
                    id: format!("topic:{}", topic.id),
                    label: topic.title.get(turkish).to_string(),
                    detail,
                    tone: if p.step == 0 && off { Tone::Muted } else { tone(p.step) },
                    done: p.step.min(GREEN).into(),
                    total: GREEN.into(),
                    command: Some("ask-topic".into()),
                })
            })
            .collect();
        if items.is_empty() {
            continue;
        }
        let tone = match greens {
            n if n == items.len() => Tone::Success,
            _ if begun => Tone::Warning,
            _ if all_off => Tone::Muted,
            _ => Tone::Normal,
        };
        // `dotnet/oop` names a branch of another pack.
        let of_pack = |id: &String| if id.contains('/') { id.clone() } else { format!("{}/{id}", pack.id) };
        groups.push(MapGroup {
            id: of_pack(&branch.id),
            label: branch.title.get(turkish).to_string(),
            detail: Some(format!("{greens}/{}", items.len())),
            tone,
            needs: branch.needs.iter().map(of_pack).collect(),
            items,
        });
    }
    // A branch none of whose topics are on this roadmap isn't drawn: nothing points at it.
    let drawn: Vec<String> = groups.iter().map(|g| g.id.clone()).collect();
    for group in &mut groups {
        group.needs.retain(|id| drawn.contains(id));
    }
    let score = in_points(app, app.score());
    let text = app.t(
        &format!("Developer puanın: {score}. Halkanın 8 dilimi: ilk doğru cevap ve 7 tekrar. Gri: başlanmadı, kırmızı: yeni başladı, sarı: ilerliyor, yeşil: tamam. Soru için konuya, ağacı büyütmek için kademeye tıkla."),
        &format!("Your developer score: {score}. A ring's 8 parts: the first right answer and 7 repeats. Grey: not begun, red: just begun, yellow: on the way, green: done. Click a topic for a question, a rank to grow the tree."),
    );
    Some(ItemMap { id: "skills".into(), title: app.t(&format!("Beceri haritası: {title}"), &format!("Skill map: {title}")), text: Some(text), meters, groups })
}
