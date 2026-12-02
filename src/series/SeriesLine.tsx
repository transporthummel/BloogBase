import { Link } from "@tanstack/react-router";
import { useTranslation } from "react-i18next";
import { type SeriesPlace, seriesName } from "./series";

/**
 * The series above a part's title: "THE UNIVERSE IS TOAST! · 2", or "· BONUS";
 * with the count, "· 2/3".
 */
export function SeriesLine({
  place,
  link = false,
  count = false,
  oneLine = false,
  numberOnly = false,
  spelled = false,
  className = "",
}: {
  place: SeriesPlace;
  /** Leads to the series' page; off where the whole card is a link already. */
  link?: boolean;
  /** Says how many episodes there are too, on a details page. */
  count?: boolean;
  /**
   * On a card: one line, the name cut short rather than the number, so the
   * titles of a row of cards stand level.
   */
  oneLine?: boolean;
  /** Below a heading naming the series already: "PART 2" or "BONUS" alone. */
  numberOnly?: boolean;
  /** "· PART 2", where a bare number would read as another, e.g. the game's beside it. */
  spelled?: boolean;
  className?: string;
}) {
  const { t, i18n } = useTranslation();
  const name = seriesName(place.series, i18n.language);
  const bonus = place.number === "bonus";
  const episodes = place.series.episodes.length;
  const number = bonus ? t("series.bonus") : place.number;
  const shown =
    count && !bonus
      ? `${number}/${episodes}`
      : spelled && !bonus
        ? t("series.part", { number })
        : number;
  const spoken = bonus
    ? number
    : count
      ? t("series.partOf", { number, count: episodes })
      : t("series.part", { number });
  const style = `text-xs font-semibold tracking-wide text-muted uppercase ${className}`;
  if (numberOnly) return <p className={style}>{spoken}</p>;
  const text = oneLine ? (
    <>
      <span className="truncate">{name}</span>
      <span className="shrink-0 whitespace-pre" aria-hidden>
        {" · "}
        {shown}
      </span>
      <span className="sr-only">, {spoken}</span>
    </>
  ) : (
    <>
      {name}
      {/* No-break spaces: the number wraps with the name's last word. */}
      <span aria-hidden>&nbsp;·&nbsp;{shown}</span>
      <span className="sr-only">, {spoken}</span>
    </>
  );
  const line = oneLine ? "flex min-w-0" : "";
  return (
    <p className={`${style} ${line}`} title={oneLine && !link ? name : undefined}>
      {link ? (
        <Link
          to="/series/$seriesId"
          params={{ seriesId: place.series.id }}
          title={oneLine ? name : undefined}
          // The focus ring close, so it doesn't cover the title below.
          className={`${line} underline-offset-2 hover:text-accent hover:underline focus-visible:outline-offset-0! pad-focus:outline-offset-0!`}
        >
          {text}
        </Link>
      ) : (
        text
      )}
    </p>
  );
}
