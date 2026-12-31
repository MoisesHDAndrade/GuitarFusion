import tailwindcss from "@tailwindcss/vite";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

const versionPath = fileURLToPath(new URL("./VERSION", import.meta.url));
const watchVersionFile = () => ({
  name: "watch-version-file",
  configureServer(server) {
    server.watcher.add(versionPath);
    server.watcher.on("change", (file) => {
      if (file === versionPath) server.restart();
    });
  },
});

export default defineConfig({
  define: {
    __APP_VERSION__: JSON.stringify(readFileSync(versionPath, "utf8").trim()),
  },
  clearScreen: false,
  plugins: [tailwindcss(), watchVersionFile()],
  server: {
    host: "127.0.0.1",
    port: 1420,
    strictPort: true,
  },
});