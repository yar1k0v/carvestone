import { createFileRoute } from "@tanstack/react-router";
import { DocPage } from "@/components/markdown/DocPage";

export const Route = createFileRoute("/plans/$")({
  component: PlanRoute,
});

/** A plan opens on the same reading page as a document. */
function PlanRoute() {
  const { _splat } = Route.useParams();
  return <DocPage docId={`plans/${_splat ?? ""}`} />;
}
