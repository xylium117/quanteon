import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "path";

const rootDir = import.meta.dirname;

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      "@/utils": path.resolve(rootDir, "../ui/src/utils"),
      "@/components": path.resolve(rootDir, "../ui/src/components"),
      "@/api": path.resolve(rootDir, "../ui/src/api"),
      "@/store": path.resolve(rootDir, "../ui/src/store"),
      "@": path.resolve(rootDir, "./src"),
      "@quanteon/core": path.resolve(rootDir, "../core/src"),
      "@quanteon/backtest": path.resolve(rootDir, "../backtest/src"),
      "@quanteon/data": path.resolve(rootDir, "../data/src"),
      "@quanteon/gpu": path.resolve(rootDir, "../gpu/src"),
      "@quanteon/ui": path.resolve(rootDir, "../ui/src"),
    },
    dedupe: ["react", "react-dom"],
  },
  build: {
    outDir: "dist",
    sourcemap: true,
  },
  server: {
    port: 3000,
    open: true,
  },
});
