use std::{env, process::Command};

use tokio::net::TcpListener;
use tokio_tungstenite::accept_async;
use wm_common::{ClientResponseData, ContainerDto, TilingLayout, WmEvent};

use super::*;

#[test]
fn resolves_ipc_port() -> anyhow::Result<()> {
  // Set the environment only on child processes so parallel tests never
  // see temporary ports and the caller's settings are left alone.
  const EXPECTED: &str = "GLAZEFORK_TEST_EXPECTED_PORT";
  if let Ok(expected) = env::var(EXPECTED) {
    assert_eq!(ipc_port(), expected.parse::<u32>()?);
    return Ok(());
  }

  for (current, legacy, expected) in [
    (None, None, "6123"),
    (None, Some("7100"), "7100"),
    (Some("7200"), Some("7100"), "7200"),
    (Some("0"), Some("7100"), "6123"),
  ] {
    let mut child = Command::new(env::current_exe()?);
    child
      .args(["--exact", "tests::resolves_ipc_port"])
      .env(EXPECTED, expected);
    for (key, value) in [
      ("GLAZEFORK_IPC_PORT", current),
      ("GLAZEWM_IPC_PORT", legacy),
    ] {
      child.env_remove(key);
      if let Some(value) = value {
        child.env(key, value);
      }
    }
    let output = child.output()?;
    assert!(
      output.status.success(),
      "{current:?}, {legacy:?}: {}",
      String::from_utf8_lossy(&output.stdout)
    );
  }
  Ok(())
}

// Use a local WebSocket pair to exercise the client's actual read loop.
// The listener gets an ephemeral port and doesn't need a running WM.
async fn client_with(messages: &[&str]) -> anyhow::Result<IpcClient> {
  let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
  let url = format!("ws://{}", listener.local_addr()?);
  let ((stream, _), mut server) =
    tokio::try_join!(connect_async(url), async {
      let (socket, _) = listener.accept().await?;
      accept_async(socket).await
    })?;
  for &message in messages {
    server.send(Message::Text(message.into())).await?;
  }
  server.close(None).await?;
  Ok(IpcClient { stream })
}

const METADATA: &str = r#"{
  "messageType": "client_response",
  "clientMessage": "query app-metadata",
  "success": true,
  "data": { "version": "1.2.3" }
}"#;

#[tokio::test]
async fn matches_the_requested_client_response() -> anyhow::Result<()> {
  let unrelated = r#"{
    "messageType": "client_response", "clientMessage": "query monitors",
    "success": false, "error": "unavailable"
  }"#;
  let mut client = client_with(&[unrelated, METADATA]).await?;
  let reply = client
    .client_response("query app-metadata")
    .await
    .context("missing metadata reply")?;
  assert!(reply.success);
  let Some(ClientResponseData::AppMetadata(data)) = reply.data else {
    panic!("expected app metadata");
  };
  assert_eq!(data.version, "1.2.3");
  Ok(())
}

#[tokio::test]
async fn reads_urgency_and_layout_events() -> anyhow::Result<()> {
  let urgency = r#"{
    "messageType": "event_subscription", "success": true,
    "subscriptionId": "00000000-0000-0000-0000-000000000001",
    "data": {
      "eventType": "window_urgency_changed", "workspaceName": "work",
      "updatedWindow": {
        "type": "window", "id": "00000000-0000-0000-0000-000000000002",
        "hasFocus": false, "width": 800, "height": 600, "x": 0, "y": 0,
        "state": {"type": "tiling"}, "displayState": "shown",
        "borderDelta": {
          "left": "0px", "top": "0px", "right": "0px", "bottom": "0px"
        },
        "floatingPlacement": {"left": 0, "top": 0, "right": 800, "bottom": 600},
        "handle": 42, "title": "Editor", "className": "TestWindow",
        "processName": "editor", "isUrgent": true
      }
    }
  }"#;
  let layout = r#"{
    "messageType": "event_subscription", "success": true,
    "subscriptionId": "00000000-0000-0000-0000-000000000001",
    "data": {
      "eventType": "tiling_layout_changed",
      "newTilingLayout": "accordion",
      "directionContainer": {
        "type": "split", "id": "00000000-0000-0000-0000-000000000003",
        "children": [], "childFocusOrder": [], "hasFocus": true,
        "tilingSize": 1.0, "width": 800, "height": 600, "x": 0, "y": 0,
        "tilingDirection": "horizontal", "tilingLayout": "accordion"
      }
    }
  }"#;
  let unrelated = r#"{
    "messageType": "event_subscription", "success": false,
    "subscriptionId": "00000000-0000-0000-0000-000000000004",
    "error": "subscription ended"
  }"#;
  let mut client =
    client_with(&[METADATA, unrelated, urgency, layout]).await?;
  let id = Uuid::from_u128(1);
  let first = client
    .event_subscription(&id)
    .await
    .context("missing urgency event")?;
  let Some(WmEvent::WindowUrgencyChanged {
    updated_window: ContainerDto::Window(window),
    workspace_name,
  }) = first.data
  else {
    panic!("expected a window urgency event");
  };
  assert!(window.is_urgent);
  assert_eq!(workspace_name.as_deref(), Some("work"));

  let second = client
    .event_subscription(&id)
    .await
    .context("missing layout event")?;
  assert!(matches!(
    second.data,
    Some(WmEvent::TilingLayoutChanged {
      direction_container: ContainerDto::Split(_),
      new_tiling_layout: TilingLayout::Accordion,
    })
  ));
  Ok(())
}

#[tokio::test]
async fn reads_next_frame_after_invalid_json() -> anyhow::Result<()> {
  let mut client = client_with(&["{", METADATA]).await?;
  let error = client.next_message().await.unwrap_err();
  assert!(error.is::<serde_json::Error>());
  assert!(matches!(
    client.next_message().await?,
    ServerMessage::ClientResponse(_)
  ));
  Ok(())
}
