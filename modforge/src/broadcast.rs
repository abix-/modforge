//! What is on the air (topside-town "Everything works": "phones, radios,
//! TVs, mailboxes and the post office"; Project Zomboid's radio and TV
//! channels, each playing its programme at its hours): a channel is a
//! list of programmes, each from one hour of the day to another; what a
//! radio, a TV or a phone says when turned on is the programme on at
//! that hour, or nothing. Engine-free; the game holds the channels.

use serde::{Deserialize, Serialize};

/// One programme: from `from` to `to`, hours of the day (0 to 24; `to`
/// below `from` runs past midnight), and its words.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Programme {
    pub from: f32,
    pub to: f32,
    pub words: &'static str,
}

/// The programme on `channel` at `hour`, if any.
pub fn on_air(channel: &[Programme], hour: f32) -> Option<&'static str> {
    let hour = hour.rem_euclid(24.0);
    channel
        .iter()
        .find(|p| {
            if p.from <= p.to {
                (p.from..p.to).contains(&hour)
            } else {
                hour >= p.from || hour < p.to
            }
        })
        .map(|p| p.words)
}

/// LOTJ Depth 5: Procedural live news bulletin generated from real world events
/// (heists, gang turf wars, org mergers, bounties, trials, storms) for TVs & radios.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewsBulletin {
    pub id: u64,
    pub tick: u64,
    pub category: String,
    pub headline: String,
    pub body: String,
}

/// Living town / holonet news wire fed by real simulation events.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProceduralNewsFeed {
    pub next_id: u64,
    pub bulletins: Vec<NewsBulletin>,
}

impl ProceduralNewsFeed {
    pub fn publish(
        &mut self,
        tick: u64,
        category: &str,
        headline: impl Into<String>,
        body: impl Into<String>,
    ) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.bulletins.push(NewsBulletin {
            id,
            tick,
            category: category.to_string(),
            headline: headline.into(),
            body: body.into(),
        });
        if self.bulletins.len() > 32 {
            self.bulletins.remove(0);
        }
        id
    }

    pub fn latest(&self) -> Option<&NewsBulletin> {
        self.bulletins.last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHANNEL: [Programme; 2] = [
        Programme {
            from: 6.0,
            to: 12.0,
            words: "the news",
        },
        Programme {
            from: 22.0,
            to: 2.0,
            words: "static",
        },
    ];

    #[test]
    fn the_programme_on_at_the_hour_plays() {
        assert_eq!(on_air(&CHANNEL, 7.0), Some("the news"));
        assert_eq!(on_air(&CHANNEL, 23.0), Some("static"));
        assert_eq!(on_air(&CHANNEL, 1.0), Some("static"));
        assert_eq!(on_air(&CHANNEL, 15.0), None);
    }
}
