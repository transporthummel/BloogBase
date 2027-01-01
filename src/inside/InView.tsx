import { type ReactNode, useEffect, useRef } from "react";

/** Scrolls to what just appeared, should it be out of sight. */
export function InView({ children }: { children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => box.current?.scrollIntoView?.({ block: "nearest" }), []);
  return <div ref={box}>{children}</div>;
}
