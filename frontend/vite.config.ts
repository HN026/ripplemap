import { readFileSync } from "node:fs";
import { defineConfig } from "vite";

export default defineConfig({
  build: {
    sourcemap: false,
    rolldownOptions: {
      output: {
        postBanner:
          "/*!\n" +
          readFileSync(
            new URL("./THIRD_PARTY_NOTICES.txt", import.meta.url),
            "utf8",
          ) +
          "\n*/",
        entryFileNames: "assets/app.js",
        assetFileNames: "assets/app.[ext]",
      },
    },
  },
});
