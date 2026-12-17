use tracing::info;

use crate::{AppState, database, mails};

/// Run after a complete `HelloAsso` order/batch or a cash membership is stored.
/// Only newly ambiguous sources produce an email; the existing daily digest
/// keeps reminding admins about unresolved records.
pub async fn import_pending(state: &AppState) -> anyhow::Result<()> {
    let summary = database::auto_import::auto_import_pending(&state.db).await?;
    if summary.imported > 0 {
        info!("Auto-import: {} memberships imported", summary.imported);
        super::mailchimp::spawn_newsletter_sync(state);
    }
    if !summary.reviews.is_empty() {
        info!(
            "Auto-import: {} memberships require review",
            summary.reviews.len()
        );
        let state = state.clone();
        tokio::spawn(async move {
            let emails = database::get_admin_emails_for_import(&state.db)
                .await
                .unwrap_or_default();
            let values = mails::summaries::reviews(&state, &summary.reviews);
            mails::notify(&state, "import_review", &emails, &values).await;
        });
    }
    Ok(())
}
