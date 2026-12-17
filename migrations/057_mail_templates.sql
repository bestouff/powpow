CREATE TABLE mail_templates (
    hook text PRIMARY KEY,
    subject text NOT NULL,
    body text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    updated_at timestamptz NOT NULL DEFAULT now()
);

INSERT INTO mail_templates (hook, subject, body) VALUES
('login', '{{entity}} — Connexion PowPow', $mail$Bonjour {{first_name}},

Cliquez sur le lien ci-dessous pour vous connecter à PowPow :

[Se connecter]({{login_url}})

Ou copiez ce lien : {{login_url}}

Sur la page suivante, cliquez sur « Se connecter » pour confirmer votre connexion.

*Ce lien est à usage unique et valable 24 heures.*$mail$),
('email_change', '{{entity}} — Confirmez votre nouvelle adresse email', $mail$Bonjour {{name}},

Vous avez demandé à remplacer votre adresse email par **{{new_email}}**.

[Confirmer mon adresse email]({{confirmation_url}})

Sur la page suivante, cliquez sur « Confirmer mon adresse email ».

*Ce lien est valable 24 heures et ne peut être utilisé qu’une fois. Votre adresse actuelle reste active jusqu’à la confirmation.*

Si vous n’êtes pas à l’origine de cette demande, ignorez ce message.$mail$),
('contact', '[Contact {{entity}}] {{contact_subject}}', $mail$### Message via le formulaire de contact

**De :** {{sender_name}} ({{sender_email}})

**Objet :** {{contact_subject}}

---

{{message}}

---$mail$),
('admin_granted', '{{entity}} — Vous avez maintenant les droits administrateur', $mail$Bonjour {{name}},

Vous avez maintenant les **droits administrateur** sur PowPow.

Vous pouvez gérer les adhésions, le staff et les paiements espèces.$mail$),
('admin_removed', '{{entity}} — Vos droits administrateur ont été retirés', $mail$Bonjour {{name}},

Vos **droits administrateur** sur PowPow ont été retirés.$mail$),
('god_granted', '{{entity}} — Vous avez maintenant les droits God', $mail$Bonjour {{name}},

Vous avez maintenant les **droits God** sur PowPow.$mail$),
('god_removed', '{{entity}} — Vos droits God ont été retirés', $mail$Bonjour {{name}},

Vos **droits God** sur PowPow ont été retirés.$mail$),
('pole_request', '{{entity}} — {{staff_name}} demande à rejoindre {{pole}}', $mail$Bonjour {{name}},

**{{staff_name}}** souhaite rejoindre le pôle **{{pole}}** et attend votre validation.

[Connectez-vous à PowPow]({{site_url}}) pour valider ou refuser cette demande.$mail$),
('pole_validated', '{{entity}} — Votre rôle dans {{pole}} a été validé', $mail$Bonjour {{name}},

Votre demande pour rejoindre le pôle **{{pole}}** a été validée. Vous pouvez dès maintenant vous inscrire aux créneaux sur le calendrier.$mail$),
('chief_granted', '{{entity}} — Vous êtes maintenant chef de {{pole}}', $mail$Bonjour {{name}},

Vous avez été nommé(e) **chef** du pôle **{{pole}}**.

Vous recevrez désormais les notifications liées à ce pôle.$mail$),
('chief_removed', '{{entity}} — Vous n’êtes plus chef de {{pole}}', $mail$Bonjour {{name}},

Vous n’êtes plus chef du pôle **{{pole}}**.$mail$),
('import_review', '{{entity}} — {{count}} adhésion(s) à vérifier', $mail$Bonjour {{name}},

L’import automatique a laissé ces adhésions en attente. Connectez-vous à PowPow pour les résoudre :

{{reviews}}$mail$),
('weekly_digest', '{{entity}} — Récapitulatif du lundi matin', $mail$Bonjour {{name}},

Voici le récapitulatif du lundi matin :

### Adhésions à importer

{{pending_imports}}

### Semaine à venir

{{upcoming_needs}}$mail$),
('membership_paid', '{{entity}} — Merci pour votre adhésion !', $mail$Bonjour {{name}},

Merci ! Votre paiement de **{{amount}}** par **{{payment_method}}**, enregistré le {{payment_date}}, confirme votre adhésion pour la saison **{{season}}**.

[Retrouvez votre fiche et vos plannings sur PowPow]({{profile_url}}).

À bientôt à la station !$mail$);

UPDATE mail_templates SET body = body || E'\n\n*— PowPow v{{version}} pour {{entity}} — le gestionnaire de station qui ne dort jamais*';

-- Source keys survive unimport/reimport. Pending deliveries are retried by the worker.
CREATE TABLE membership_mail_deliveries (
    source text PRIMARY KEY,
    payment_id uuid NOT NULL,
    suppressed boolean NOT NULL DEFAULT false,
    sent_at timestamptz,
    attempts integer NOT NULL DEFAULT 0,
    next_attempt_at timestamptz NOT NULL DEFAULT now()
);

-- Installing the feature must not email members whose payment was already attached.
INSERT INTO membership_mail_deliveries (source, payment_id, suppressed)
SELECT CASE WHEN p.helloasso_item_id IS NOT NULL THEN 'online:' || p.helloasso_item_id::text
            ELSE 'cash:' || p.cash_id::text END, p.id, true FROM payments p
LEFT JOIN memberships m ON m.helloasso_item_id = p.helloasso_item_id
LEFT JOIN cash c ON c.id = p.cash_id
WHERE (m.amount > 0 AND (m.source_state IS NULL OR m.source_state = 'Processed'))
   OR (c.is_membership AND c.amount > 0);

-- An older unpaid order can become paid after activation. Keep that transition
-- time without treating routine synchronizations of old paid orders as payments.
ALTER TABLE memberships ADD COLUMN payment_confirmed_at timestamptz;
CREATE FUNCTION record_membership_payment_confirmation() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.source_state IS NOT NULL AND OLD.source_state <> 'Processed' AND NEW.source_state = 'Processed' THEN
        NEW.payment_confirmed_at = now();
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER membership_payment_confirmation BEFORE UPDATE OF source_state ON memberships
FOR EACH ROW EXECUTE FUNCTION record_membership_payment_confirmation();
