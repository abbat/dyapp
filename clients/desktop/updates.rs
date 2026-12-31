//! Installation-wide update controls over the shared checker, snapshot and notice contracts.

use dyapp_client::updates::availability::{self, Availability, Offer};
#[cfg(feature = "ui-smoke")]
use dyapp_client::updates::coordinator::Checkpoint;
use dyapp_client::updates::feed::{Method, Platform};
use dyapp_client::updates::snapshot::Snapshot;
#[cfg(feature = "ui-smoke")]
use dyapp_client::updates::transport::Cache;
#[cfg(feature = "ui-smoke")]
use dyapp_client::updates::CheckState;
use dyapp_client::updates::{self, Interval, Trigger, Version};

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct UpdateOffer {
    version: String,
    method: String,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct UpdateState {
    interval: String,
    availability: String,
    offer: Option<UpdateOffer>,
    notice: bool,
    failed: bool,
}

#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
#[expect(unreachable_pub, reason = "Retained module API visibility")]
pub struct UpdateCheck {
    kind: String,
    state: UpdateState,
}

fn installed() -> Result<Version, String> {
    Version::parse(env!("CARGO_PKG_VERSION")).ok_or_else(|| "invalidClientVersion".into())
}

fn offer_view(offer: &Offer) -> UpdateOffer {
    UpdateOffer {
        version: offer.version().to_string(),
        method: match offer.method() {
            Method::Package => "package",
            Method::Store => "store",
            Method::BuildFromSource => "build-from-source",
        }
        .into(),
    }
}

fn project(snapshot: &Snapshot, failed: bool) -> Result<UpdateState, String> {
    let installed = installed()?;
    let (availability, offer) =
        match availability::project(snapshot, Platform::LinuxX86_64, installed) {
            Availability::NeverChecked => ("neverChecked", None),
            Availability::NotPublished => ("notPublished", None),
            Availability::Current => ("current", None),
            Availability::DestinationUnavailable => ("destinationUnavailable", None),
            Availability::Available(offer) => ("available", Some(offer_view(&offer))),
            Availability::Required(offer) => ("required", Some(offer_view(&offer))),
        };
    let interval = match snapshot.checkpoint().interval {
        Interval::SixHours => "6h",
        Interval::TwelveHours => "12h",
        Interval::Day => "day",
        Interval::Week => "week",
    };
    Ok(UpdateState {
        interval: interval.into(),
        availability: availability.into(),
        offer,
        notice: snapshot.notice(Platform::LinuxX86_64, installed).is_some(),
        failed,
    })
}

fn read(root: &std::path::Path) -> Result<UpdateState, String> {
    project(
        &updates::checker::read_state(root).map_err(|e| e.to_string())?,
        false,
    )
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command request values by value"
)]
pub(crate) fn update_state(app: tauri::AppHandle) -> Result<UpdateState, String> {
    read(&crate::config_dir(&app)?)
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command request values by value"
)]
pub(crate) fn update_set_interval(
    app: tauri::AppHandle,
    interval: String,
) -> Result<UpdateState, String> {
    let interval = match interval.as_str() {
        "6h" => Interval::SixHours,
        "12h" => Interval::TwelveHours,
        "day" => Interval::Day,
        "week" => Interval::Week,
        _ => return Err("interval".into()),
    };
    let root = crate::config_dir(&app)?;
    project(
        &updates::checker::set_interval(&root, interval).map_err(|e| e.to_string())?,
        false,
    )
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command request values by value"
)]
pub(crate) fn update_check(app: tauri::AppHandle, trigger: String) -> Result<UpdateCheck, String> {
    let trigger = match trigger.as_str() {
        "manual" => Trigger::Manual,
        "launchOrResume" => Trigger::LaunchOrResume,
        "timer" => Trigger::Timer,
        "networkRestored" => Trigger::NetworkRestored,
        _ => return Err("trigger".into()),
    };
    let root = crate::config_dir(&app)?;
    let (kind, snapshot, failed) =
        match updates::checker::check(&root, trigger).map_err(|e| e.to_string())? {
            updates::checker::Outcome::Busy => {
                return Ok(UpdateCheck {
                    kind: "busy".into(),
                    state: read(&root)?,
                });
            }
            updates::checker::Outcome::NotDue(snapshot) => ("notDue", snapshot, false),
            updates::checker::Outcome::Validated(snapshot) => ("validated", snapshot, false),
            updates::checker::Outcome::Failed { snapshot, .. } => ("failed", snapshot, true),
        };
    Ok(UpdateCheck {
        kind: kind.into(),
        state: project(&snapshot, failed)?,
    })
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command request values by value"
)]
pub(crate) fn update_dismiss(
    app: tauri::AppHandle,
    version: String,
) -> Result<UpdateCheck, String> {
    let expected = Version::parse(&version).ok_or("version")?;
    let root = crate::config_dir(&app)?;
    let (snapshot, applied) =
        updates::notices::dismiss(&root, Platform::LinuxX86_64, installed()?, expected)
            .map_err(|e| e.to_string())?;
    Ok(UpdateCheck {
        kind: if applied { "dismissed" } else { "ignored" }.into(),
        state: project(&snapshot, false)?,
    })
}

#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command request values by value"
)]
pub(crate) fn update_open_release(app: tauri::AppHandle) -> Result<(), String> {
    let root = crate::config_dir(&app)?;
    let snapshot = updates::checker::read_state(&root).map_err(|e| e.to_string())?;
    let (Availability::Available(offer) | Availability::Required(offer)) =
        availability::project(&snapshot, Platform::LinuxX86_64, installed()?)
    else {
        return Err("updateUnavailable".into());
    };
    open::that(offer.release_page()).map_err(|e| e.to_string())
}

#[cfg(feature = "ui-smoke")]
#[tauri::command]
#[expect(
    clippy::needless_pass_by_value,
    reason = "Tauri extracts command request values by value"
)]
pub(crate) fn ui_test_update_offer(
    app: tauri::AppHandle,
    version: String,
) -> Result<UpdateState, String> {
    let root = crate::config_dir(&app)?;
    let body = format!(
        "{{\"schema\":1,\"channel\":\"stable\",\"targets\":{{\"linux-x86_64\":{{\"version\":\"{version}\",\"tag\":\"v{version}\",\"method\":\"package\"}}}}}}"
    );
    let checkpoint = Checkpoint {
        interval: Interval::Day,
        state: CheckState {
            last_success: Some(1),
            ..CheckState::default()
        },
        in_flight: false,
    };
    updates::storage::admit_for_ui_smoke(
        &root,
        Cache::restore(body.as_bytes().to_vec(), None).map_err(|e| e.to_string())?,
        checkpoint,
    )
    .map_err(|e| e.to_string())?;
    read(&root)
}

#[cfg(test)]
#[cfg(feature = "ui-smoke")]
mod tests {
    use super::*;

    #[test]
    fn offer_interval_and_exact_dismissal_follow_the_snapshot() {
        let dir = dyapp_test_support::test_dir().unwrap();
        let root = dir.path();
        let body = b"{\"schema\":1,\"channel\":\"stable\",\"targets\":{\"linux-x86_64\":{\"version\":\"9.9.9\",\"tag\":\"v9.9.9\",\"method\":\"package\"}}}";
        let checkpoint = Checkpoint {
            interval: Interval::Week,
            state: CheckState {
                last_success: Some(1),
                ..CheckState::default()
            },
            in_flight: false,
        };
        updates::storage::admit_for_ui_smoke(
            root,
            Cache::restore(body.to_vec(), None).unwrap(),
            checkpoint,
        )
        .unwrap();
        let state = project(&updates::checker::read_state(root).unwrap(), false).unwrap();
        assert_eq!(state.interval, "week");
        assert_eq!(state.availability, "available");
        assert!(state.notice);
        assert_eq!(state.offer.unwrap().version, "9.9.9");
        let (snapshot, applied) = updates::notices::dismiss(
            root,
            Platform::LinuxX86_64,
            Version::parse("0.0.2").unwrap(),
            Version::parse("9.9.9").unwrap(),
        )
        .unwrap();
        assert!(applied);
        assert!(!project(&snapshot, false).unwrap().notice);
        let (_, rejected) = updates::notices::dismiss(
            root,
            Platform::LinuxX86_64,
            Version::parse("0.0.2").unwrap(),
            Version::parse("9.9.9").unwrap(),
        )
        .unwrap();
        assert!(!rejected);
    }
}
