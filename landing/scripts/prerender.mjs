import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");
const distDir = path.join(rootDir, "dist");
const ssrDir = path.join(rootDir, "dist-ssr");
const htmlPath = path.join(distDir, "index.html");
const serverEntryPath = path.join(ssrDir, "entry-server.js");

const template = fs.readFileSync(htmlPath, "utf-8");
if (!template.includes("<!--ssr-outlet-->")) {
  throw new Error("Missing <!--ssr-outlet--> marker in dist/index.html");
}

const { render } = await import(pathToFileURL(serverEntryPath).href);
const renderedHtml = render();

if (!renderedHtml.includes("<h1")) {
  throw new Error("Prerendered HTML did not include expected <h1> heading");
}

const finalHtml = template.replace("<!--ssr-outlet-->", renderedHtml);
fs.writeFileSync(htmlPath, finalHtml, "utf-8");
fs.rmSync(ssrDir, { recursive: true, force: true });

console.log(
  `[prerender] Injected ${Buffer.byteLength(renderedHtml, "utf-8")} bytes of static HTML into dist/index.html`
);
