// Live updates via TerminusDB 12's native commit stream, verified against a
// real server (TerminusDBServer pattern: per-process server, parallel-safe).
//
// Note: the older `change_listener` SSE API targets the deprecated
// `changeset-sse` plugin endpoint (`/api/changesets/stream` returns 404 on
// TerminusDB 12 — see docker/changeset-sse/README.md). The native live-update
// path is the commit stream: get_latest_commit_id + commit-log diff queries.

#![recursion_limit = "512"]

use terminusdb_bin::TerminusDBServer;
use terminusdb_client::{BranchSpec, DocumentInsertArgs, TerminusDBHttpClient};
use terminusdb_schema::*;
use terminusdb_schema_derive::{FromTDBInstance, TerminusDBModel};

#[derive(Clone, Debug, PartialEq, TerminusDBModel, FromTDBInstance)]
#[tdb(id_field = "id", key = "random")]
struct LiveProbe {
    id: EntityIDFor<Self>,
    name: String,
}

#[tokio::test]
async fn commit_stream_reports_insert_as_new_commit_with_added_entities() -> anyhow::Result<()> {
    let server = TerminusDBServer::test_instance().await?;

    server
        .with_db_schema::<(LiveProbe,), _, _, _>("live_updates", |client, spec| async move {
            // Baseline: capture commit before the insert
            let before = client.get_latest_commit_id(&spec).await?;

            let probe = LiveProbe {
                id: EntityIDFor::random(),
                name: "probe-a".to_string(),
            };
            client
                .insert(&probe, DocumentInsertArgs::from(spec.clone()))
                .await?;

            // The insert must advance the branch's latest commit
            let after = client.get_latest_commit_id(&spec).await?;
            assert_ne!(after, before, "insert did not create a commit");

            // The newest commit must reference the inserted entity (diff)
            let log = client
                .log(&spec, terminusdb_client::LogOpts::default())
                .await?;
            let newest = log.first().expect("expected at least one commit entry");
            let added = client
                .commit_added_entities_ids::<LiveProbe>(&spec, newest, Some(10))
                .await?;
            assert!(
                added.iter().any(|id| id == probe.id.id()),
                "added entities {added:?} should contain {}",
                probe.id.id()
            );

            Ok(())
        })
        .await
}
