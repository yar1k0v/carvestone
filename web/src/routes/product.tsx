import { createFileRoute, redirect } from "@tanstack/react-router";

/** The Map page is gone; an old address lands on the Documents page. */
export const Route = createFileRoute("/product")({
  beforeLoad: () => {
    throw redirect({ to: "/docs", replace: true });
  },
});
