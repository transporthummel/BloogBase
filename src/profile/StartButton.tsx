import type { ButtonHTMLAttributes } from "react";
import { useTranslation } from "react-i18next";
import { Button } from "../ui/Button";
import { PlayButton } from "../ui/PlayButton";

/** Play in a dialog before the start, or "Continue" while another dialog (`more`) follows. */
export function StartButton({
  more,
  ...props
}: ButtonHTMLAttributes<HTMLButtonElement> & { more: boolean }) {
  const { t } = useTranslation();
  return more ? (
    <Button {...props}>{t("library.next")}</Button>
  ) : (
    <PlayButton {...props}>{t("library.play")}</PlayButton>
  );
}
