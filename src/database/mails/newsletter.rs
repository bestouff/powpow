use anyhow::Result;
use sqlx::PgPool;

use crate::mails::newsletter::Audience;

#[derive(sqlx::FromRow)]
pub struct Contact {
    pub email: String,
    pub first_name: String,
    pub last_name: String,
}

pub async fn contacts(pool: &PgPool, audience: Audience) -> Result<Vec<Contact>> {
    if audience == Audience::Everyone {
        return Ok(sqlx::query_as(
            "SELECT email, first_name, last_name FROM staff
             UNION SELECT email, first_name, last_name FROM users
             UNION SELECT COALESCE(NULLIF(TRIM(email), ''), payer_email, ''),
                          COALESCE(beneficiary_first_name, ''), COALESCE(beneficiary_last_name, '') FROM memberships
             UNION SELECT COALESCE(email, ''), first_name, last_name FROM cash
             UNION SELECT recipient_email, recipient_first_name, recipient_last_name FROM season_passes
             UNION SELECT payer_email, payer_first_name, payer_last_name FROM season_passes
             ORDER BY last_name, first_name, email",
        ).fetch_all(pool).await?);
    }
    // Linked payments are the site's membership authority. For sources awaiting
    // import, include only confirmed membership payments, never pass purchases.
    // Linked sources use the person's current profile address instead of stale
    // purchase details. Planning requires an actual link to a volunteer profile.
    Ok(sqlx::query_as(
        "SELECT s.email, s.first_name, s.last_name FROM staff s
         WHERE EXISTS (SELECT 1 FROM payments p WHERE p.staff = s.id AND (NOT $2 OR p.season >= $1))
           AND (NOT $3 OR EXISTS (
               SELECT 1 FROM presence pr JOIN needs n ON n.id = pr.needs
               WHERE pr.staff = s.id AND (pr.first_half OR pr.second_half)
                 AND n.day >= make_date($1::int - 1, 6, 1)
                 AND n.day < make_date($1::int, 6, 1)))
         UNION
         SELECT COALESCE(NULLIF(TRIM(m.email), ''), m.payer_email, ''),
                COALESCE(m.beneficiary_first_name, ''), COALESCE(m.beneficiary_last_name, '')
         FROM memberships m
         WHERE NOT $3 AND (m.item_type = 'Membership' OR m.item_type IS NULL) AND m.amount > 0
           AND (m.source_state IS NULL OR m.source_state = 'Processed')
           AND NOT EXISTS (SELECT 1 FROM payments p WHERE p.helloasso_item_id = m.helloasso_item_id)
           AND (NOT $2 OR m.order_date >= make_date($1::int - 1, 6, 1)::timestamp AT TIME ZONE 'UTC')
         UNION
         SELECT COALESCE(c.email, ''), c.first_name, c.last_name FROM cash c
         WHERE NOT $3 AND c.payment_type = 'membership' AND c.amount > 0
           AND NOT EXISTS (SELECT 1 FROM payments p WHERE p.cash_id = c.id)
           AND (NOT $2 OR c.date >= make_date($1::int - 1, 6, 1))
         ORDER BY last_name, first_name, email",
    )
    .bind(i32::from(crate::get_current_season()))
    .bind(audience != Audience::Members)
    .bind(audience == Audience::PlannedMembers)
    .fetch_all(pool).await?)
}
