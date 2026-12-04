-- What an installed mod changes against the layers below it, by category
-- (`insight::Contents` as JSON, with `levelPack`), and the version of the
-- rules that found it; NULL until classified. Mods classified by older
-- rules are classified again after a start.
ALTER TABLE mods ADD COLUMN contents_json TEXT;
ALTER TABLE mods ADD COLUMN contents_version INTEGER;
