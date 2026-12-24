// Serves the built interface to the end to end tests.
const folder = new URL("../dist/", import.meta.url);

Bun.serve({
  port: Number(process.env.PORT ?? 4173),
  async fetch(request) {
    const { pathname } = new URL(request.url);
    const file = Bun.file(new URL(`.${pathname === "/" ? "/index.html" : pathname}`, folder));
    return (await file.exists()) ? new Response(file) : new Response("not found", { status: 404 });
  },
});
