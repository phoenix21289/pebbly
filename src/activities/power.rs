//! Battery display policy. Thresholds control notifications only.
use super::games::played_text;
use crate::{
    i18n::{percent, tr, trf},
    platform::power::Power,
    settings::Settings,
};
use serde::{Deserialize, Serialize};

pub const POWER_MOMENT_MS: u64 = 4000;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerMoment {
    Charging,
    Plugged,
    Discharging,
    Target,
    Full,
    Low,
    Critical,
}

impl PowerMoment {
    pub fn state(p: Power, s: &Settings) -> Self {
        use PowerMoment::*;
        if p.plugged {
            if p.pct == 100 {
                Full
            } else if p.pct >= s.power_full_pct {
                Target
            } else if p.charging {
                Charging
            } else {
                Plugged
            }
        } else if p.pct <= s.power_critical_pct {
            Critical
        } else if p.pct <= s.power_low_pct {
            Low
        } else {
            Discharging
        }
    }
    pub fn caption(self) -> &'static str {
        use PowerMoment::*;
        match self {
            Charging => tr("Şarj oluyor"),
            Plugged => tr("Prize takılı"),
            Discharging => tr("Pilde çalışıyor"),
            Target => tr("Hedefe ulaşıldı"),
            Full => tr("Tam dolu"),
            Low => tr("Pil azaldı"),
            Critical => tr("Kritik düzey"),
        }
    }
    pub fn accent(self) -> (u8, u8, u8) {
        match self {
            Self::Discharging => (56, 148, 255),
            Self::Critical => (255, 69, 58),
            Self::Low => (255, 159, 10),
            _ => (52, 199, 89),
        }
    }
    pub fn glyph(self, pct: u8) -> char {
        let first = if self == Self::Charging {
            0xEBAB
        } else {
            0xEBA0
        };
        char::from_u32(first + u32::from(pct.min(100)) / 10).unwrap_or(' ')
    }
    pub fn warning(self) -> bool {
        matches!(self, Self::Low | Self::Critical)
    }
}

pub fn power_moment(
    before: Option<Power>,
    now: Option<Power>,
    s: &Settings,
) -> Option<PowerMoment> {
    let (b, n) = (before?, now?);
    if !s.power_moment || !s.enabled {
        return None;
    }
    let state = PowerMoment::state(n, s);
    if n.plugged {
        if n.pct >= s.power_full_pct && (b.pct < s.power_full_pct || !b.plugged) && s.power_target {
            return Some(state);
        }
        if !b.plugged && s.power_plug {
            return Some(state);
        }
    } else {
        if s.power_alerts
            && state.warning()
            && (b.plugged
                || b.pct
                    > if state == PowerMoment::Critical {
                        s.power_critical_pct
                    } else {
                        s.power_low_pct
                    })
        {
            return Some(state);
        }
        if b.plugged && s.power_unplug {
            return Some(state);
        }
    }
    None
}

#[derive(Clone, Debug, PartialEq)]
pub struct BatteryCard {
    pub pct: u8,
    pub state: PowerMoment,
    pub caption: String,
    pub levels: [u8; 3],
    pub hours: [Option<(u8, bool)>; 24],
    pub rows: Vec<(String, String)>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
struct Sample {
    at: i64,
    pct: u8,
    plugged: bool,
}

#[derive(Default)]
pub struct History {
    samples: Vec<Sample>,
    // Current continuous period observed by this instance.
    since: Option<Sample>,
    screen: u64,
    last_screen: Option<(i64, u64)>,
}
impl History {
    fn path() -> Option<std::path::PathBuf> {
        Some(
            std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
                .join(crate::DIR)
                .join("battery.json"),
        )
    }
    pub fn load() -> Self {
        let samples = Self::path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        Self {
            samples,
            ..Self::default()
        }
    }
    pub fn record(&mut self, p: Option<Power>, at: i64, screen: Option<(i64, u64)>) {
        let Some(p) = p else {
            self.since = None;
            self.last_screen = None;
            return;
        };
        let sample = Sample {
            at,
            pct: p.pct,
            plugged: p.plugged,
        };
        if self
            .since
            .is_none_or(|x| x.plugged != p.plugged || at < x.at)
        {
            self.since = Some(sample);
            self.screen = 0;
        } else if let (Some((day, old)), Some((today, total))) = (self.last_screen, screen) {
            self.screen += if day == today {
                total.saturating_sub(old)
            } else {
                total
            };
        }
        self.last_screen = screen;
        self.samples
            .retain(|s| s.pct <= 100 && (at - 86400..=at).contains(&s.at));
        if self
            .samples
            .last()
            .is_some_and(|x| at - x.at < 300 && x.plugged == p.plugged && x.pct == p.pct)
        {
            return;
        }
        self.samples.push(sample);
        if let Some(path) = Self::path() {
            let _ = std::fs::create_dir_all(path.parent().unwrap());
            if let Ok(bytes) = serde_json::to_vec(&self.samples) {
                let tmp = path.with_extension("json.tmp");
                if std::fs::write(&tmp, bytes).is_ok() {
                    let _ = std::fs::rename(tmp, path);
                }
            }
        }
    }
    pub fn card(&self, p: Power, s: &Settings, at: i64) -> BatteryCard {
        let state = PowerMoment::state(p, s);
        let mut hours = [None; 24];
        for x in &self.samples {
            let age = at.saturating_sub(x.at);
            if (0..86400).contains(&age) {
                hours[23 - age as usize / 3600] = Some((x.pct, x.plugged));
            }
        }
        hours[23] = Some((p.pct, p.plugged));
        let mut caption = state.caption().to_owned();
        if let Some(secs) = p.remaining {
            caption.push_str(&format!(
                " · {}",
                trf("{} kaldı", &[&played_text(secs as i64)])
            ));
        } else if state == PowerMoment::Target {
            caption.push_str(&format!(
                " · {}",
                if p.charging {
                    tr("Şarj oluyor")
                } else {
                    tr("Prize takılı")
                }
            ));
        }
        let mut rows = vec![(
            tr("Güç kaynağı").into(),
            if p.plugged {
                tr("Şebeke")
            } else {
                tr("Pil gücü")
            }
            .into(),
        )];
        if let Some(x) = self.since.filter(|x| x.plugged == p.plugged) {
            let elapsed = (at - x.at).max(0);
            rows.push((
                tr("İzlenen süre").into(),
                if elapsed < 60 {
                    trf("{} dk", &[&0])
                } else {
                    played_text(elapsed)
                },
            ));
            if !p.plugged {
                let used = x.pct.saturating_sub(p.pct);
                rows.push((tr("Pil kullanımı").into(), percent(used)));
                if elapsed >= 600 && used > 0 {
                    let per_hour = crate::i18n::decimal1(used as f64 * 3600.0 / elapsed as f64);
                    rows.push((
                        tr("Ortalama tüketim").into(),
                        trf("{} / sa", &[&percent(per_hour)]),
                    ));
                }
                if s.wellbeing_on && self.last_screen.is_some() {
                    rows.push((
                        tr("Ekran süresi").into(),
                        if self.screen < 60 {
                            trf("{} dk", &[&0])
                        } else {
                            played_text(self.screen as i64)
                        },
                    ));
                }
            } else if p.charging && p.pct < s.power_full_pct && p.pct > x.pct && elapsed >= 300 {
                let estimate =
                    elapsed * i64::from(s.power_full_pct - p.pct) / i64::from(p.pct - x.pct);
                rows.push((
                    tr("Hedefe kalan süre").into(),
                    format!("~{}", played_text(estimate)),
                ));
            }
        }
        let (health, cycles) = crate::platform::power::details();
        if let Some(value) = health {
            rows.push((tr("Pil sağlığı").into(), percent(value)));
        }
        if let Some(value) = cycles {
            rows.push((tr("Döngü sayısı").into(), value.to_string()));
        }
        BatteryCard {
            pct: p.pct,
            state,
            caption,
            hours,
            rows,
            levels: [s.power_full_pct, s.power_low_pct, s.power_critical_pct],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(pct: u8, plugged: bool) -> Option<Power> {
        Some(Power {
            pct,
            plugged,
            charging: plugged,
            remaining: None,
        })
    }
    #[test]
    fn switches_and_custom_thresholds() {
        use PowerMoment::*;
        let mut s = Settings {
            power_full_pct: 80,
            power_low_pct: 25,
            power_critical_pct: 9,
            ..Settings::default()
        };
        for (from, to, want) in [
            (None, p(80, true), None),
            (p(40, false), p(40, true), Some(Charging)),
            (p(40, true), p(40, false), Some(Discharging)),
            (p(79, true), p(80, true), Some(Target)),
            (p(80, true), p(81, true), None),
            (p(99, true), p(100, true), None),
            (p(26, false), p(25, false), Some(Low)),
            (p(25, false), p(24, false), None),
            (p(10, false), p(9, false), Some(Critical)),
            (p(29, false), p(3, false), Some(Critical)),
            (p(9, true), p(9, false), Some(Critical)),
            (p(8, false), p(10, false), None),
            (p(1, false), p(0, false), None),
            (p(50, false), None, None),
        ] {
            assert_eq!(power_moment(from, to, &s), want);
        }
        s.power_unplug = false;
        assert_eq!(power_moment(p(60, true), p(60, false), &s), None);
        s.power_target = false;
        assert_eq!(power_moment(p(79, true), p(80, true), &s), None);
        s.power_moment = false;
        assert_eq!(power_moment(p(10, false), p(9, false), &s), None);
    }
    #[test]
    fn dashboard_uses_same_levels_and_keeps_gaps() {
        let s = Settings {
            power_full_pct: 82,
            power_low_pct: 19,
            power_critical_pct: 7,
            ..Settings::default()
        };
        let hist = History {
            samples: vec![
                Sample {
                    at: 1,
                    pct: 80,
                    plugged: true,
                },
                Sample {
                    at: 91000,
                    pct: 30,
                    plugged: false,
                },
            ],
            ..Default::default()
        };
        let c = hist.card(p(7, false).unwrap(), &s, 100000);
        assert_eq!(c.state, PowerMoment::Critical);
        assert_eq!(c.levels, [82, 19, 7]);
        assert_eq!(c.hours.iter().flatten().count(), 2);
        assert_eq!(c.hours[21], Some((30, false)));
    }
}
