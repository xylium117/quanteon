import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import path from "path";

export default defineConfig({
  plugins: [react()],
  resolve: {
    alias: {
      "@/utils": path.resolve(__dirname, "../ui/src/utils"),
      "@/components": path.resolve(__dirname, "../ui/src/components"),
      "@/api": path.resolve(__dirname, "../ui/src/api"),
      "@/store": path.resolve(__dirname, "../ui/src/store"),
      "@": path.resolve(__dirname, "./src"),
      "@quanteon/core": path.resolve(__dirname, "../core/src"),
      "@quanteon/gpu": path.resolve(__dirname, "../gpu/src"),
      "@quanteon/ui": path.resolve(__dirname, "../ui/src"),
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
