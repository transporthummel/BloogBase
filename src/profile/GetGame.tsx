import { useQueryClient } from "@tanstack/react-query";
import { Link, useNavigate } from "@tanstack/react-router";
import { Download, PackagePlus } from "lucide-react";
import { useState } from "react";
import { createPortal } from "react-dom";
import { useTranslation } from "react-i18next";
import type { Game, Profile } from "../bindings";
import { SOLD_GAMES } from "../catalog";
import { useFreeGames } from "../discover/queries";
import { FindOwnedDialog } from "../library/FindOwnedDialog";
import { profilesKey } from "../library/queries";
import { AddModDialog } from "../mods/AddModDialog";
import { Button } from "../ui/Button";
import { buttonClass, type Variant } from "../ui/buttonClass";

/**
 * Where to get the game a mod waits for: free shareware from Discover, else
 * the add dialog. On its page and on its library card.
 */
export function GetGame({
  profile,
  game,
  variant = "secondary",
  className,
  short = false,
  "aria-label": ariaLabel,
}: {
  profile: Profile;
  game?: Game;
  variant?: Variant;
  className?: string;
  /** "Add game" for the shareware too, where a card has no room for more. */
  short?: boolean;
  "aria-label"?: string;
}) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const navigate = useNavigate();
  const free = useFreeGames();
  const [adding, setAdding] = useState(false);
  const [finding, setFinding] = useState(false);
  // A full shareware episode, not a demo or beta.
  const shareware = (free.data ?? []).some(
    (f) =>
      f.gameId === profile.gameId &&
      (game?.versions.find((v) => v.id === f.versionId)?.kind ?? "release") === "release",
  );
  return (
    <>
      {shareware ? (
        <Link
          to="/discover"
          search={{ tab: "games" }}
          // The long label on the page: without an icon and with less padding,
          // "Options" still fits beside it in German.
          className={buttonClass(variant, short ? className : `${className ?? ""} px-3.5!`)}
          aria-label={ariaLabel}
        >
          {short && <Download className="size-4" aria-hidden />}
          {short
            ? t("mods.addGame")
            : t("mods.getFreeGame", { game: game?.shortTitle ?? profile.missingGame })}
        </Link>
      ) : (
        <Button
          variant={variant}
          className={className}
          onClick={() => setAdding(true)}
          aria-label={ariaLabel}
        >
          <PackagePlus className="size-4" aria-hidden />
          {t("mods.addGame")}
        </Button>
      )}
      {/* Out of a library card, whose containment would clip a fixed dialog. */}
      {adding &&
        createPortal(
          <AddModDialog
            forGame={profile.missingGame ?? undefined}
            onClose={() => setAdding(false)}
            onInstalled={(mod, games) => {
              setAdding(false);
              queryClient.invalidateQueries({ queryKey: profilesKey });
              // Added with its game, like several at once: the library shows both.
              if (games.length > 0) navigate({ to: "/" });
              else navigate({ to: "/profiles/$profileId", params: { profileId: mod.profileId } });
            }}
            // The mod's profile takes the game as soon as the list is fetched again.
            onGamesImported={() => setAdding(false)}
            // Nothing to find there for Keen 6.
            onFindOwned={
              SOLD_GAMES.includes(profile.gameId)
                ? () => {
                    setAdding(false);
                    setFinding(true);
                  }
                : undefined
            }
          />,
          document.body,
        )}
      {finding &&
        createPortal(
          <FindOwnedDialog
            onClose={() => setFinding(false)}
            onImported={() => setFinding(false)}
          />,
          document.body,
        )}
    </>
  );
}
