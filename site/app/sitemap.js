import { docs, guides, home, origin } from "./seo";

export const dynamic = "force-static";

export default function sitemap() {
  return [home, docs, ...guides].map(({ path }) => ({ url: origin + path }));
}
