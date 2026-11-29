//! Linux system appearance from the XDG Desktop Portal.

use std::{sync::mpsc, thread, time::Duration};

use eframe::egui;
use zbus::{
    blocking::{Proxy, connection::Builder},
    zvariant::{OwnedValue, Value},
};

const APPEARANCE: &str = "org.freedesktop.appearance";
const COLOR_SCHEME: &str = "color-scheme";

pub fn watch(ctx: egui::Context) -> mpsc::Receiver<Option<bool>> {
    let (tx, rx) = mpsc::channel();
    // The desktop service can be unavailable or take time to start.
    let _ = thread::Builder::new()
        .name("desktop-theme".into())
        .spawn(move || {
            let _ = watch_portal(|dark| {
                if tx.send(dark).is_err() {
                    return false;
                }
                ctx.request_repaint();
                true
            });
        });
    rx
}

fn watch_portal(mut publish: impl FnMut(Option<bool>) -> bool) -> zbus::Result<()> {
    let connection = Builder::session()?
        .method_timeout(Duration::from_secs(1))
        .build()?;
    let proxy = Proxy::new(
        &connection,
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Settings",
    )?;
    let signal = proxy
        .receive_signal_with_args("SettingChanged", &[(0, APPEARANCE), (1, COLOR_SCHEME)])
        .ok();
    let key = (APPEARANCE, COLOR_SCHEME);
    let initial = proxy
        .call::<_, _, OwnedValue>("ReadOne", &key)
        .or_else(|_| proxy.call("Read", &key));
    if let Ok(initial) = initial
        && !publish(dark_preference(&initial))
    {
        return Ok(());
    }
    for message in signal.into_iter().flatten() {
        if let Ok((namespace, key, value)) =
            message.body().deserialize::<(&str, &str, OwnedValue)>()
            && namespace == APPEARANCE
            && key == COLOR_SCHEME
            && !publish(dark_preference(&value))
        {
            break;
        }
    }
    Ok(())
}

fn dark_preference(value: &Value<'_>) -> Option<bool> {
    match value {
        Value::U32(1) => Some(true),
        Value::U32(2) => Some(false),
        Value::Value(inner) => dark_preference(inner),
        _ => None,
    }
}

#[cfg(test)]
#[test]
fn portal_color_scheme_handles_current_and_legacy_replies() {
    assert_eq!(dark_preference(&Value::U32(0)), None);
    assert_eq!(dark_preference(&Value::U32(1)), Some(true));
    assert_eq!(dark_preference(&Value::U32(2)), Some(false));
    assert_eq!(dark_preference(&Value::U32(3)), None);
    assert_eq!(
        dark_preference(&Value::Value(Box::new(Value::U32(1)))),
        Some(true)
    );
}
