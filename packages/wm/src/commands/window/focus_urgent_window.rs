use tracing::info;

use crate::{
  commands::{
    container::focus_container_by_id, workspace::focus_workspace,
  },
  models::WorkspaceTarget,
  traits::{CommonGetters, WindowGetters},
  user_config::UserConfig,
  wm_state::WmState,
};

/// Focuses the window that most recently requested attention, switching to
/// its workspace first if it isn't displayed.
pub fn focus_urgent_window(
  state: &mut WmState,
  config: &UserConfig,
) -> anyhow::Result<()> {
  let urgent_window = state
    .windows()
    .into_iter()
    .filter_map(|window| {
      window.urgency_alert_at().map(|alert_at| (alert_at, window))
    })
    .max_by_key(|(alert_at, _)| *alert_at)
    .map(|(_, window)| window);

  let Some(window) = urgent_window else {
    return Ok(());
  };

  info!("Focusing urgent window: {window}");

  if let Some(workspace) = window.workspace() {
    if !workspace.is_displayed() {
      focus_workspace(
        WorkspaceTarget::Name(workspace.config().name),
        state,
        config,
      )?;
    }
  }

  focus_container_by_id(&window.id(), state)
}

#[cfg(test)]
mod tests {
  use std::time::{Duration, Instant};

  use tokio::sync::mpsc;
  use wm_common::TilingDirection;
  use wm_platform::Dispatcher;

  use super::focus_urgent_window;
  use crate::{
    commands::container::{attach_container, set_focused_descendant},
    models::{Monitor, TilingWindow, WindowContainer, Workspace},
    traits::{CommonGetters, WindowGetters},
    user_config::UserConfig,
    wm_state::WmState,
  };

  #[test]
  fn no_op_when_no_window_is_urgent() {
    let (event_tx, _event_rx) = mpsc::unbounded_channel();
    let (exit_tx, _exit_rx) = mpsc::unbounded_channel();
    let mut state = WmState::new(Dispatcher::mock(), event_tx, exit_tx);
    state.mark_initialized_for_test();

    let win = TilingWindow::mock().call();
    let ws = Workspace::mock()
      .name("1".to_string())
      .tiling_direction(TilingDirection::Horizontal)
      .tiling_containers(vec![win.clone().into()])
      .call();
    let monitor = Monitor::mock().workspaces(vec![ws]).call();
    attach_container(
      &monitor.into(),
      &state.root_container.clone().into(),
      None,
    )
    .expect("attach monitor");
    set_focused_descendant(&win.clone().into(), None);

    let config =
      UserConfig::from_parsed_for_test(wm_common::ParsedConfig::default());
    focus_urgent_window(&mut state, &config).expect("no urgent window");
    assert_eq!(state.focused_container().map(|c| c.id()), Some(win.id()));
  }

  #[test]
  fn focuses_most_recently_urgent_window_and_clears_workspace_urgency() {
    let (event_tx, _event_rx) = mpsc::unbounded_channel();
    let (exit_tx, _exit_rx) = mpsc::unbounded_channel();
    let mut state = WmState::new(Dispatcher::mock(), event_tx, exit_tx);
    state.mark_initialized_for_test();

    let active_win = TilingWindow::mock().call();
    let ws1 = Workspace::mock()
      .name("1".to_string())
      .tiling_direction(TilingDirection::Horizontal)
      .tiling_containers(vec![active_win.clone().into()])
      .call();

    let older_urgent = TilingWindow::mock().call();
    let newer_urgent = TilingWindow::mock().call();
    let ws2 = Workspace::mock()
      .name("2".to_string())
      .tiling_direction(TilingDirection::Horizontal)
      .tiling_containers(vec![
        older_urgent.clone().into(),
        newer_urgent.clone().into(),
      ])
      .call();

    let monitor =
      Monitor::mock().workspaces(vec![ws1, ws2.clone()]).call();
    attach_container(
      &monitor.into(),
      &state.root_container.clone().into(),
      None,
    )
    .expect("attach monitor");
    // Focus ws2 first so ws1 ends up displayed when active_win is focused.
    set_focused_descendant(&ws2.into(), None);
    set_focused_descendant(&active_win.into(), None);

    let now = Instant::now();
    let older: WindowContainer = older_urgent.into();
    let newer: WindowContainer = newer_urgent.into();
    older.set_urgency_alert_at(Some(
      now
        .checked_sub(Duration::from_secs(5))
        .expect("subtract 5s from Instant::now"),
    ));
    newer.set_urgency_alert_at(Some(now));

    let config =
      UserConfig::from_parsed_for_test(wm_common::ParsedConfig::default());
    focus_urgent_window(&mut state, &config).expect("focus urgent");

    assert_eq!(
      state.focused_container().map(|c| c.id()),
      Some(newer.id())
    );
    assert!(!older.is_urgent());
    assert!(!newer.is_urgent());
  }
}
