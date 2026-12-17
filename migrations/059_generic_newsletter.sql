INSERT INTO mail_templates (hook, subject, body) VALUES (
    'newsletter',
    '[{{entity}}] Nos nouvelles',
    E'Bonjour {{first_name}} {{last_name}},\n\nRetrouvez les nouvelles de {{entity}} ici.\n\nÀ bientôt à la station !\n\n*— PowPow v{{version}} pour {{entity}} —*'
);

ALTER TABLE mail_resends ADD COLUMN audience text;
ALTER TABLE mail_resends ADD CONSTRAINT mail_resends_newsletter_audience CHECK (
    (hook = 'newsletter' AND audience IS NOT NULL AND audience IN (
        'everyone', 'members', 'current_members', 'planned_members'
    )) OR (hook <> 'newsletter' AND audience IS NULL)
);
