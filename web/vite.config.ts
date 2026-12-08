import { defineConfig } from 'vite'

// 开发时与正式构建都通过同源路径访问 Rust API。
export default defineConfig({
  server: { proxy: { '/api': 'http://127.0.0.1:8787' } },
})
