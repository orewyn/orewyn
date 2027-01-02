use super::*;

fn effects(all: &[(Effect, u8, i32)]) -> Effects {
    let all = all.iter();
    Effects(all.map(|&(e, a, d)| EffectInstance::new(e, a, d)).collect())
}

fn shows(effects: &Effects) -> Vec<EffectCommand> {
    effects.iter().cloned().map(EffectCommand::Show).collect()
}

#[test]
fn only_what_the_client_does_not_know_is_told() {
    let mut shown = Shown::default();
    let both = effects(&[(Effect::Speed, 0, 100), (Effect::Haste, 0, 100)]);
    let levels = Effect::Speed.bit() | Effect::Haste.bit();
    assert_eq!(shown.tell(&both), (shows(&both), levels));

    // The client counts down itself, for as many ticks as this lasts.
    for duration in [99, 98, 97] {
        let ran = effects(&[(Effect::Speed, 0, duration), (Effect::Haste, 0, duration)]);
        assert_eq!(shown.tell(&ran), (Vec::new(), 0));
    }

    // Given anew for longer: shown again, and no level is new.
    let longer = effects(&[(Effect::Speed, 0, 200), (Effect::Haste, 0, 96)]);
    let speed = effects(&[(Effect::Speed, 0, 200)]);
    assert_eq!(shown.tell(&longer), (shows(&speed), 0));

    let stronger = effects(&[(Effect::Speed, 1, 199)]);
    let mut news = vec![EffectCommand::Hide(Effect::Haste)];
    news.extend(shows(&stronger));
    assert_eq!(shown.tell(&stronger), (news, levels));
}

#[test]
fn a_running_effect_is_sent_again_when_it_is_due() {
    let mut shown = Shown::default();
    shown.tell(&effects(&[(Effect::Speed, 0, RESEND + 1)]));
    let due = effects(&[(Effect::Speed, 0, RESEND)]);
    assert_eq!(shown.tell(&due), (shows(&due), 0));
    assert_eq!(shown.tell(&due), (Vec::new(), 0));
}

#[test]
fn yellow_hearts_are_told_once() {
    let mut shown = Shown::default();
    assert_eq!(shown.absorption(0.0), None);
    assert_eq!(shown.absorption(4.0), Some(EffectCommand::Absorption(4.0)));
    assert_eq!(shown.absorption(4.0), None);
}
