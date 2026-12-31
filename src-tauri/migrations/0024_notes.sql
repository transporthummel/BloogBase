-- The player's notes on a game or mod, one text each: `subject` is
-- `game:<game id>`, for all versions of the game, or `mod:<mod id>`, for all
-- variants and worlds of the mod. No foreign key: notes outlive a removed
-- game or mod and are there again when it's added again.
CREATE TABLE notes (
    subject     TEXT PRIMARY KEY,
    text        TEXT NOT NULL,
    updated_at  INTEGER NOT NULL
) STRICT;
