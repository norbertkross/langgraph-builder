import { brand, guides, JsonLd, origin } from "./seo";

export default function Guide({ page, heading, children }) {
  return (
    <main className="wrap guide">
      <JsonLd
        data={{
          "@type": "BreadcrumbList",
          itemListElement: [
            {
              "@type": "ListItem",
              position: 1,
              name: brand,
              item: origin + "/",
            },
            {
              "@type": "ListItem",
              position: 2,
              name: page.title,
              item: origin + page.path,
            },
          ],
        }}
      />
      <div className="crumb">
        <a href="/">{brand}</a> / {page.title}
      </div>
      <article>
        <h1>{heading}</h1>
        {children}
      </article>
      <div className="related">
        <h2>Keep exploring</h2>
        {guides
          .filter((guide) => guide !== page)
          .map(({ path, title }) => (
            <a href={path} key={path}>
              {title}
            </a>
          ))}
        <a href="/docs/">Setup and documentation</a>
      </div>
    </main>
  );
}

export function Screenshot({ src, alt, children }) {
  return (
    <figure>
      <a href={src}>
        <img src={src} width="1440" height="919" loading="lazy" alt={alt} />
      </a>
      <figcaption>{children}</figcaption>
    </figure>
  );
}
