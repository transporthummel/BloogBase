-- BloogBase runs only the DOSBox Staging it installs itself: a player's own
-- executable, chosen in earlier versions, is forgotten (the managed one is
-- installed instead if missing).
DELETE FROM runtimes WHERE managed = 0;
