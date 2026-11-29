import { createFileRoute, redirect } from "@tanstack/react-router";
import { hrefFor } from "@/components/markdown/links";

/** The feature page is gone; an old address opens that feature document's reading page. */
export const Route = createFileRoute("/features/$")({
  beforeLoad: ({ params }) => {
    const target = (params._splat ?? "").replace(/^\/+|\/+$/g, "");
    if (target === "") throw redirect({ to: "/docs", replace: true });
    // Feature ids are item ids (`docs/feature-docs`); a bare name is taken as a document under docs/.
    const id = target.startsWith("docs/") ? target : `docs/${target}`;
    throw redirect({ href: hrefFor(id), replace: true });
  },
});
