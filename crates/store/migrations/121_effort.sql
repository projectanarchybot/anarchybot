-- How hard a bot thinks is kept as the name of a level its model takes, and nothing means the one
-- of the model. What was fast is low, careful is high, and balanced was the model's own.
ALTER TABLE agents ADD COLUMN effort TEXT;
UPDATE agents SET effort = CASE care WHEN 'fast' THEN 'low' WHEN 'careful' THEN 'high' END;
ALTER TABLE agents DROP COLUMN care;

-- A routine with a model of its own has a level of its own, which was the one of its bot.
ALTER TABLE routines ADD COLUMN model_effort TEXT;
UPDATE routines SET model_effort = (SELECT effort FROM agents WHERE agents.id = routines.agent_id)
    WHERE model IS NOT NULL;

-- What was changed by talking, so that it is still read and undone.
UPDATE adjustments SET
    before = CASE before
        WHEN 'fast' THEN 'low' WHEN 'careful' THEN 'high' WHEN 'balanced' THEN 'default'
        ELSE before END,
    after = CASE after
        WHEN 'fast' THEN 'low' WHEN 'careful' THEN 'high' WHEN 'balanced' THEN 'default'
        ELSE after END
WHERE setting = 'bot_effort';
