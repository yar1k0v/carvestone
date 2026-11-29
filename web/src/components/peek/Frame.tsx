import type { ReactNode } from "react";
import { AppLink } from "@/components/markdown/AppLink";
import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";

// The board is drawn at 14px; the dialog sits in a portal, so it sets its own size instead of inheriting the page's 16px.
const BOX =
  "top-0 left-0 h-dvh max-h-none w-screen max-w-none translate-x-0 overflow-y-auto rounded-none border-0 text-sm leading-[1.5] " +
  "md:top-10 md:left-1/2 md:h-auto md:max-h-[calc(100dvh-5rem)] md:w-[calc(100vw-2rem)] md:max-w-[1040px] md:-translate-x-1/2 md:rounded-xl";

// The board sets one line height and no paragraph margins; the section's own gap spaces the text.
export const TEXT = "max-w-[62ch] [&>div]:leading-[1.5] [&_p]:my-0 [&_p+p]:mt-2";
export const LINK = "font-medium text-primary hover:text-foreground";
const HEADING = "m-0 text-[15px] font-semibold";

export function Section({ title, aside, children }: { title: string; aside?: ReactNode; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1.5">
      <h2 className={`${HEADING} flex justify-between`}>
        {title}
        {aside}
      </h2>
      {children}
    </section>
  );
}

export function Fact({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div>
      <dt className="text-xs leading-[1.5] text-muted-foreground">{label}</dt>
      <dd className="m-0 font-medium">{children}</dd>
    </div>
  );
}

/** The right column of an item dialog: its fields, then whatever follows them (activity). */
export function Facts({ children, after }: { children: ReactNode; after?: ReactNode }) {
  return (
    <aside aria-label="Facts" className="grid flex-[1_1_260px] content-start gap-5 bg-background px-6 py-5 md:rounded-br-xl">
      <dl className="m-0 grid gap-3.5">{children}</dl>
      {after}
    </aside>
  );
}

/** One item over the page it was opened from: a header with the way to its full page, text on the left, facts on the right. */
export function PeekFrame({
  meta,
  title,
  href,
  actions,
  facts,
  children,
  onClose,
}: {
  meta: string;
  title: string;
  href: string;
  actions?: ReactNode;
  facts: ReactNode;
  children: ReactNode;
  onClose: () => void;
}) {
  return (
    <Dialog open onOpenChange={(open) => (open ? undefined : onClose())}>
      <DialogContent className={BOX}>
        <header className="flex flex-wrap items-center gap-x-3.5 gap-y-2.5 border-b px-6 py-[18px]">
          <div className="min-w-0 flex-[1_1_400px]">
            <p className="m-0 mb-0.5 font-mono text-xs leading-[1.5] text-muted-foreground">{meta}</p>
            <DialogTitle className="m-0 text-[21px] leading-[1.25] font-[650] tracking-[-0.015em]">{title}</DialogTitle>
          </div>
          {actions}
          <AppLink href={href} className={`px-2.5 py-2 ${LINK}`}>
            Open full page
          </AppLink>
          <button type="button" onClick={onClose} className="rounded-md px-2.5 py-2 text-muted-foreground hover:text-foreground">
            Close
          </button>
        </header>
        <div className="flex flex-wrap">
          <div className="flex min-w-0 flex-[999_1_460px] flex-col gap-5 px-6 pt-5 pb-6">{children}</div>
          {facts}
        </div>
      </DialogContent>
    </Dialog>
  );
}
