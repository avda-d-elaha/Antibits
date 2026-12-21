import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "node:path";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  resolve: {
    alias: {
      "@": path.resolve(__dirname, "./src"),
    },
  },
  server: {
    port: 1420,
    strictPort: true,
    host: host || "127.0.0.1",
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  build: {
    target: "es2022",
    sourcemap: false,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes("node_modules")) {
            if (id.includes("react-dom") || id.includes("react\\") || id.includes("/react/")) {
              return "vendor-react";
            }
            if (id.includes("lucide-react")) {
              return "vendor-icons";
            }
            if (id.includes("react-resizable-panels") || id.includes("zustand")) {
              return "vendor-ui";
            }
            return "vendor-misc";
          }
          if (id.includes("/src/features/tool-manager/") || id.includes("\\src\\features\\tool-manager\\")) {
            return "feature-tools";
          }
          if (id.includes("/src/features/engine/") || id.includes("\\src\\features\\engine\\") || id.includes("/src/features/jobs/") || id.includes("\\src\\features\\jobs\\")) {
            return "feature-engine-jobs";
          }
          if (id.includes("/src/features/onboarding/") || id.includes("\\src\\features\\onboarding\\") || id.includes("/src/features/settings/") || id.includes("\\src\\features\\settings\\")) {
            return "feature-setup-settings";
          }
          return undefined;
        },
      },
    },
  },
});
