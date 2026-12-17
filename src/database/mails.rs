use crate::mails::Template;
use anyhow::Result;
use sqlx::PgPool;

pub mod newsletter;
pub mod resends;

pub async fn get(pool: &PgPool, hook: &str) -> Result<Template> {
    Ok(
        sqlx::query_as("SELECT hook, subject, body FROM mail_templates WHERE hook = $1")
            .bind(hook)
            .fetch_one(pool)
            .await?,
    )
}

pub async fn save(pool: &PgPool, template: &Template, staff: &crate::models::Staff) -> Result<()> {
    let mut tx = pool.begin().await?;
    save_in(&mut tx, template, staff).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn save_in(
    connection: &mut sqlx::PgConnection,
    template: &Template,
    staff: &crate::models::Staff,
) -> Result<()> {
    sqlx::query(
        "UPDATE mail_templates SET subject = $2, body = $3, updated_at = now() WHERE hook = $1",
    )
    .bind(&template.hook)
    .bind(&template.subject)
    .bind(&template.body)
    .execute(&mut *connection)
    .await?;
    sqlx::query("INSERT INTO audit (staff_id, staff_name, operation, detail) VALUES ($1, $2, 'Modification modèle email', $3)")
        .bind(staff.id).bind(format!("{} {}", staff.first_name, staff.last_name)).bind(&template.hook).execute(connection).await?;
    Ok(())
}
