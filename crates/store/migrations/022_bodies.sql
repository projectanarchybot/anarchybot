-- Bots got bodies: each of the four shapes of before becomes the one closest to it.
UPDATE agents SET shape = CASE shape
    WHEN 'domes' THEN 'arch'
    WHEN 'pinwheel' THEN 'clover'
    WHEN 'ring' THEN 'shield'
    ELSE shape
END;
