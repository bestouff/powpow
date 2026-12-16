use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{
    manual_import::StaffFields,
    models::Staff,
    season_passes::{RecipientAction, RecipientCandidate, RecipientReview, ResolveRecipient},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Forfait actif ou personne introuvable.")]
    NotFound,
    #[error("Le bénéficiaire a changé. Rechargez le forfait avant de le rapprocher.")]
    Stale,
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn get(connection: &mut PgConnection, id: Uuid) -> Result<RecipientReview, Error> {
    sqlx::query_as("SELECT * FROM season_passes WHERE id = $1 AND active")
        .bind(id)
        .fetch_optional(connection)
        .await?
        .ok_or(Error::NotFound)
}

pub async fn candidates(
    pool: &PgPool,
    pass: &RecipientReview,
    query: &str,
) -> Result<Vec<RecipientCandidate>, Error> {
    if query.len() > 200 {
        return Err(Error::Invalid("La recherche est trop longue.".into()));
    }
    let people = super::super::manual_import::search(pool, &pass.search_context(), query)
        .await
        .map_err(anyhow::Error::from)?;
    let previous: Vec<Uuid> = sqlx::query_scalar(
        "SELECT p.staff FROM payments p JOIN memberships m USING (helloasso_item_id)
         WHERE trim($1) <> '' AND lower(trim(m.payer_email)) = lower(trim($1))
         UNION SELECT userid FROM season_passes
         WHERE userid IS NOT NULL AND id <> $2 AND trim($1) <> ''
             AND lower(trim(payer_email)) = lower(trim($1))",
    )
    .bind(&pass.payer_email)
    .bind(pass.id)
    .fetch_all(pool)
    .await?;
    Ok(people
        .into_iter()
        .map(|person| RecipientCandidate {
            previous_payer: previous.contains(&person.id),
            person,
        })
        .collect())
}

async fn create_person(
    connection: &mut PgConnection,
    request: &ResolveRecipient,
) -> Result<Uuid, Error> {
    let mut fields = StaffFields {
        first_name: request.first_name.clone(),
        last_name: request.last_name.clone(),
        email: request.email.clone(),
        ..Default::default()
    };
    fields.validate().map_err(Error::Invalid)?;
    let people = sqlx::query_as("SELECT id, first_name, last_name FROM staff")
        .fetch_all(&mut *connection)
        .await?;
    let first = crate::auto_import::normalize_name(&fields.first_name);
    let last = crate::auto_import::normalize_name(&fields.last_name);
    if people.iter().any(|(_, f, l): &(Uuid, String, String)| {
        crate::auto_import::normalize_name(f) == first
            && crate::auto_import::normalize_name(l) == last
    }) {
        return Err(Error::Invalid(
            "Une personne porte déjà ce prénom et ce nom. Sélectionnez sa fiche dans la recherche."
                .into(),
        ));
    }
    Ok(sqlx::query_scalar("INSERT INTO staff (first_name, last_name, email, comment) VALUES ($1, $2, $3, '') RETURNING id")
        .bind(fields.first_name).bind(fields.last_name).bind(fields.email).fetch_one(connection).await?)
}

pub async fn resolve(
    pool: &PgPool,
    id: Uuid,
    request: ResolveRecipient,
    actor: &Staff,
) -> Result<Uuid, Error> {
    let mut tx = pool.begin().await?;
    super::super::auto_import::lock_import(&mut tx).await?;
    let pass = get(&mut tx, id).await?;
    if pass.recipient_version != request.expected_version {
        return Err(Error::Stale);
    }
    let userid = match request.action {
        RecipientAction::Link => {
            let id = request
                .staff_id
                .ok_or_else(|| Error::Invalid("Sélectionnez une personne.".into()))?;
            sqlx::query_scalar::<_, Uuid>("SELECT id FROM staff WHERE id = $1 FOR KEY SHARE")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or(Error::NotFound)?
        }
        RecipientAction::Create => {
            if request.staff_id.is_some() {
                return Err(Error::Invalid(
                    "Choisissez une personne existante ou une nouvelle fiche.".into(),
                ));
            }
            create_person(&mut tx, &request).await?
        }
    };
    sqlx::query(
        "UPDATE season_passes SET userid = $2, review_reason = NULL,
        recipient_version = recipient_version + 1 WHERE id = $1",
    )
    .bind(id)
    .bind(userid)
    .execute(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO audit (staff_id, staff_name, operation, detail) VALUES ($1, $2, 'Rapprochement forfait', $3)")
        .bind(actor.id).bind(format!("{} {}", actor.first_name, actor.last_name))
        .bind(serde_json::json!({"pass": id, "previous_userid": pass.userid, "userid": userid,
            "created": matches!(request.action, RecipientAction::Create)}).to_string())
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(userid)
}
