import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const service = process.env.DROPQUEUE_URL ?? "http://127.0.0.1:8080";
const operatorKey = process.env.OPERATOR_API_KEY ?? "";

export default defineConfig({
  plugins: [react()],
  server: {
    port: 5173,
    proxy: {
      "/v1": { target: service },
      "/api": {
        target: service,
        changeOrigin: true,
        rewrite: (path) => path.replace(/^\/api/, ""),
        headers: operatorKey ? { Authorization: `Bearer ${operatorKey}` } : {},
      },
    },
  },
});
