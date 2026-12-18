ALTER TABLE identity_badges DROP CONSTRAINT identity_badges_end_reason_check;

ALTER TABLE identity_badges
    ADD CONSTRAINT identity_badges_end_reason_check
    CHECK (end_reason IN ('revoked', 'superseded', 'retired'));

UPDATE identity_badges
SET badge = 'summit'
WHERE badge = 'supporter';

UPDATE identity_badges
SET ended_at = now(), end_reason = 'retired', featured = false
WHERE ended_at IS NULL
  AND badge IN (
      'founder',
      'developer',
      'early_contributor',
      'founding_developer',
      'alpha_tester',
      'beta_tester',
      'researcher',
      'patron'
  );
